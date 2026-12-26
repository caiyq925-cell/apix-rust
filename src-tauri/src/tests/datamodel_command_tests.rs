use super::*;
use std::fs;
use std::path::Path;

use apix_core::contract::{
    DataModelCreateParams, DataModelDeleteParams, DataModelDraftDto, DataModelListParams,
    DataModelLoadParams, DataModelMetadataDto, DataModelUpdateParams, EndpointResponseEntryDto,
    EndpointResponseMapDraftDto, ResponseMapCreateParams, ResponseMapDeleteParams,
    ResponseMapLoadParams, ResponseMapUpdateParams, ResponseMapValidateParams,
    ResponseValidationTarget as TargetDto,
};
use serde_json::json;
use tempfile::TempDir;

const WS_ID: &str = "ws-0123456789abcdef0123456789abcdef";
const COL_A: &str = "col-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const COL_B: &str = "col-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const REV: &str = "rev-0123456789abcdef0123456789abcdef";

fn write_file(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn write_v2_workspace(root: &Path) {
    write_file(
        root,
        "apix.yaml",
        &format!(
            "formatVersion: 2\nid: {WS_ID}\nname: DataModel Command Workspace\ncollections:\n  - {COL_A}\n  - {COL_B}\n"
        ),
    );
    for (id, name) in [(COL_A, "Alpha"), (COL_B, "Beta")] {
        write_file(
            root,
            &format!("collections/{id}/collection.yaml"),
            &format!("formatVersion: 2\nid: {id}\nname: {name}\nrevision: {REV}\nnodes: []\n"),
        );
    }
}

fn v2_app() -> (TempDir, Application) {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v2_workspace(&root);
    let app = apix_adapters::compose(root).unwrap();
    (temp, app)
}

fn object_schema() -> serde_json::Value {
    json!({
        "type": "object",
        "properties": {
            "id": { "type": "string", "minLength": 1 }
        },
        "required": ["id"]
    })
}

fn draft(name: &str, schema: serde_json::Value) -> DataModelDraftDto {
    DataModelDraftDto {
        name: name.into(),
        description: Some("model".into()),
        schema,
        examples: vec![],
        metadata: DataModelMetadataDto::default(),
    }
}

#[tokio::test]
async fn v1_workspace_lists_empty_datamodels_and_rejects_writes() {
    let (_temp, app) = temp_app();
    let opened = workspace_open_inner(&app).await.unwrap();
    assert_eq!(opened.format_version, 1);

    let list = datamodel_list_inner(
        &app,
        DataModelListParams {
            collection_id: "col-default".into(),
        },
    )
    .unwrap();
    assert!(list.datamodels.is_empty());

    let created = datamodel_create_inner(
        &app,
        DataModelCreateParams {
            collection_id: "col-default".into(),
            draft: draft("User", object_schema()),
        },
    )
    .unwrap_err();
    assert_eq!(created.code, "WORKSPACE_READ_ONLY");
}

#[tokio::test]
async fn v2_datamodel_and_response_map_commands_roundtrip_store_results() {
    let (_temp, app) = v2_app();

    let created = datamodel_create_inner(
        &app,
        DataModelCreateParams {
            collection_id: COL_A.into(),
            draft: draft("User", object_schema()),
        },
    )
    .unwrap();
    assert!(created.id.starts_with("dm-"));
    assert_eq!(created.schema["type"], "object");
    assert_eq!(created.schema["properties"]["id"]["type"], "string");

    let listed = datamodel_list_inner(
        &app,
        DataModelListParams {
            collection_id: COL_A.into(),
        },
    )
    .unwrap();
    assert_eq!(listed.datamodels.len(), 1);
    assert_eq!(listed.datamodels[0].id, created.id);
    assert_eq!(listed.datamodels[0].name, "User");

    let loaded = datamodel_load_inner(
        &app,
        DataModelLoadParams {
            datamodel_id: created.id.clone(),
        },
    )
    .unwrap();
    assert_eq!(loaded.revision, created.revision);

    let referenced = datamodel_create_inner(
        &app,
        DataModelCreateParams {
            collection_id: COL_B.into(),
            draft: draft("UserRef", json!({ "$ref": created.id })),
        },
    )
    .unwrap();
    let loaded_ref = datamodel_load_inner(
        &app,
        DataModelLoadParams {
            datamodel_id: referenced.id.clone(),
        },
    )
    .unwrap();
    assert_eq!(loaded_ref.schema["$ref"], created.id);

    let mut updated_model = loaded.clone();
    updated_model.name = "Account".into();
    let conflict = datamodel_update_inner(
        &app,
        DataModelUpdateParams {
            datamodel: updated_model.clone(),
            base_revision: "rev-ffffffffffffffffffffffffffffffff".into(),
        },
    )
    .unwrap_err();
    assert_eq!(conflict.code, "SAVE_CONFLICT");

    let updated = datamodel_update_inner(
        &app,
        DataModelUpdateParams {
            datamodel: updated_model,
            base_revision: loaded.revision.clone(),
        },
    )
    .unwrap();
    assert_eq!(updated.name, "Account");
    assert_ne!(updated.revision, loaded.revision);

    let endpoint = endpoint_create_inner(
        &app,
        contract::EndpointCreateParams {
            collection_id: COL_A.into(),
            parent_folder_id: None,
            index: None,
            draft: endpoint_draft_for_response(),
            base_tree_revision: None,
        },
    )
    .unwrap();

    let missing_map = response_map_load_inner(
        &app,
        ResponseMapLoadParams {
            collection_id: COL_A.into(),
            endpoint_id: endpoint.id.clone(),
        },
    )
    .unwrap_err();
    assert_eq!(missing_map.code, "RESPONSE_MAP_NOT_FOUND");

    let created_map = response_map_create_inner(
        &app,
        ResponseMapCreateParams {
            collection_id: COL_A.into(),
            endpoint_id: endpoint.id.clone(),
            draft: EndpointResponseMapDraftDto {
                responses: vec![EndpointResponseEntryDto {
                    status_code: vec![200],
                    headers_schema: json!({ "type": "object", "properties": {} }),
                    body_schema: json!({ "$ref": created.id }),
                    description: Some("ok".into()),
                    examples: vec![],
                }],
            },
        },
    )
    .unwrap();
    assert_eq!(created_map.responses[0].status_code, vec![200]);
    assert_eq!(created_map.responses[0].body_schema["$ref"], created.id);

    let loaded_map = response_map_load_inner(
        &app,
        ResponseMapLoadParams {
            collection_id: COL_A.into(),
            endpoint_id: endpoint.id.clone(),
        },
    )
    .unwrap();
    assert_eq!(loaded_map.revision, created_map.revision);

    let mut next_map = loaded_map.clone();
    next_map.responses[0].status_code = vec![200, 201];
    let map_conflict = response_map_update_inner(
        &app,
        ResponseMapUpdateParams {
            collection_id: COL_A.into(),
            response_map: next_map.clone(),
            base_revision: "rev-ffffffffffffffffffffffffffffffff".into(),
        },
    )
    .unwrap_err();
    assert_eq!(map_conflict.code, "SAVE_CONFLICT");

    let updated_map = response_map_update_inner(
        &app,
        ResponseMapUpdateParams {
            collection_id: COL_A.into(),
            response_map: next_map,
            base_revision: loaded_map.revision.clone(),
        },
    )
    .unwrap();
    assert_eq!(updated_map.responses[0].status_code, vec![200, 201]);

    let blocked_delete = datamodel_delete_inner(
        &app,
        DataModelDeleteParams {
            datamodel_id: created.id.clone(),
            base_revision: updated.revision.clone(),
        },
    )
    .unwrap_err();
    assert_eq!(blocked_delete.code, "STORAGE_ERROR");

    response_map_delete_inner(
        &app,
        ResponseMapDeleteParams {
            collection_id: COL_A.into(),
            endpoint_id: endpoint.id.clone(),
            base_revision: updated_map.revision,
        },
    )
    .unwrap();

    datamodel_delete_inner(
        &app,
        DataModelDeleteParams {
            datamodel_id: referenced.id,
            base_revision: referenced.revision,
        },
    )
    .unwrap();
    datamodel_delete_inner(
        &app,
        DataModelDeleteParams {
            datamodel_id: created.id.clone(),
            base_revision: updated.revision,
        },
    )
    .unwrap();

    let missing = datamodel_load_inner(
        &app,
        DataModelLoadParams {
            datamodel_id: created.id,
        },
    )
    .unwrap_err();
    assert_eq!(missing.code, "DATAMODEL_NOT_FOUND");
}

#[tokio::test]
async fn v1_workspace_rejects_response_validation_as_read_only() {
    let (_temp, app) = temp_app();
    workspace_open_inner(&app).await.unwrap();
    let error = response_map_validate_inner(
        &app,
        ResponseMapValidateParams {
            collection_id: "col-default".into(),
            endpoint_id: "ep-0123456789abcdef0123456789abcdef".into(),
            status_code: 200,
            headers_json: "{}".into(),
            body_json: "{}".into(),
        },
    )
    .unwrap_err();
    assert_eq!(error.code, "WORKSPACE_READ_ONLY");
}

#[tokio::test]
async fn v2_response_validation_matches_entry_and_never_writes_yaml() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v2_workspace(&root);
    let app = apix_adapters::compose(root.clone()).unwrap();
    let user = datamodel_create_inner(
        &app,
        DataModelCreateParams {
            collection_id: COL_A.into(),
            draft: draft(
                "User",
                json!({
                    "type": "object",
                    "properties": {
                        "id": { "type": "string", "pattern": "^[a-z0-9]+$" },
                        "role": { "type": "string", "enum": ["admin", "user"] }
                    },
                    "required": ["id", "role"],
                    "additionalProperties": false
                }),
            ),
        },
    )
    .unwrap();
    let endpoint = endpoint_create_inner(
        &app,
        contract::EndpointCreateParams {
            collection_id: COL_A.into(),
            parent_folder_id: None,
            index: None,
            draft: endpoint_draft_for_response(),
            base_tree_revision: None,
        },
    )
    .unwrap();
    response_map_create_inner(
        &app,
        ResponseMapCreateParams {
            collection_id: COL_A.into(),
            endpoint_id: endpoint.id.clone(),
            draft: EndpointResponseMapDraftDto {
                responses: vec![
                    EndpointResponseEntryDto {
                        status_code: vec![200],
                        headers_schema: json!({
                            "type": "object",
                            "properties": {
                                "x-trace-id": { "type": "string", "pattern": "^[a-z0-9-]+$" }
                            },
                            "required": ["x-trace-id"],
                            "additionalProperties": false
                        }),
                        body_schema: json!({ "$ref": user.id }),
                        description: Some("ok".into()),
                        examples: vec![],
                    },
                    EndpointResponseEntryDto {
                        status_code: vec![404],
                        headers_schema: json!({ "type": "null" }),
                        body_schema: json!({
                            "type": "object",
                            "properties": { "error": { "type": "string" } },
                            "required": ["error"],
                            "additionalProperties": false
                        }),
                        description: None,
                        examples: vec![],
                    },
                ],
            },
        },
    )
    .unwrap();

    let response_path = root
        .join("collections")
        .join(COL_A)
        .join("responses")
        .join(format!("{}.yaml", endpoint.id));
    let before_yaml = fs::read_to_string(&response_path).unwrap();

    let pass = response_map_validate_inner(
        &app,
        ResponseMapValidateParams {
            collection_id: COL_A.into(),
            endpoint_id: endpoint.id.clone(),
            status_code: 200,
            headers_json: r#"{"x-trace-id":"trace-1"}"#.into(),
            body_json: r#"{"id":"u1","role":"admin"}"#.into(),
        },
    )
    .unwrap();
    assert!(pass.passed, "issues: {:?}", pass.issues);
    assert_eq!(pass.status_code, 200);
    assert_eq!(pass.matched_entry_index, Some(0));
    assert!(pass.issues.is_empty());

    let fail = response_map_validate_inner(
        &app,
        ResponseMapValidateParams {
            collection_id: COL_A.into(),
            endpoint_id: endpoint.id.clone(),
            status_code: 200,
            headers_json: r#"{"x-trace-id":"BAD","extra":"x"}"#.into(),
            body_json: r#"{"id":"BAD","role":"guest","extra":true}"#.into(),
        },
    )
    .unwrap();
    assert!(!fail.passed);
    assert_eq!(fail.matched_entry_index, Some(0));
    let paths: Vec<&str> = fail
        .issues
        .iter()
        .map(|issue| issue.path.as_str())
        .collect();
    assert!(paths.contains(&"headers.x-trace-id"), "{paths:?}");
    assert!(paths.contains(&"headers.extra"), "{paths:?}");
    assert!(paths.contains(&"body.id"), "{paths:?}");
    assert!(paths.contains(&"body.role"), "{paths:?}");
    assert!(paths.contains(&"body.extra"), "{paths:?}");
    assert!(fail
        .issues
        .iter()
        .any(|issue| issue.path == "body.extra" && issue.message.contains("Additional property")));

    let unmatched = response_map_validate_inner(
        &app,
        ResponseMapValidateParams {
            collection_id: COL_A.into(),
            endpoint_id: endpoint.id.clone(),
            status_code: 418,
            headers_json: "{}".into(),
            body_json: "{}".into(),
        },
    )
    .unwrap();
    assert!(!unmatched.passed);
    assert_eq!(unmatched.matched_entry_index, None);
    assert_eq!(unmatched.issues.len(), 1, "{:?}", unmatched.issues);
    assert_eq!(unmatched.issues[0].target, TargetDto::Status);
    assert_eq!(unmatched.issues[0].path, "statusCode");

    let bad_body = response_map_validate_inner(
        &app,
        ResponseMapValidateParams {
            collection_id: COL_A.into(),
            endpoint_id: endpoint.id.clone(),
            status_code: 200,
            headers_json: r#"{"x-trace-id":"trace-1"}"#.into(),
            body_json: "{".into(),
        },
    )
    .unwrap();
    assert!(!bad_body.passed);
    assert!(bad_body
        .issues
        .iter()
        .any(|issue| issue.target == TargetDto::Body && issue.path == "body"));

    let no_contract = response_map_validate_inner(
        &app,
        ResponseMapValidateParams {
            collection_id: COL_A.into(),
            endpoint_id: endpoint.id.clone(),
            status_code: 404,
            headers_json: r#"{"anything":1}"#.into(),
            body_json: r#"{"error":"missing"}"#.into(),
        },
    )
    .unwrap();
    assert!(no_contract.passed, "issues: {:?}", no_contract.issues);

    let no_contract_invalid = response_map_validate_inner(
        &app,
        ResponseMapValidateParams {
            collection_id: COL_A.into(),
            endpoint_id: endpoint.id.clone(),
            status_code: 404,
            headers_json: "not json".into(),
            body_json: "not json".into(),
        },
    )
    .unwrap();
    assert!(!no_contract_invalid.passed);
    assert!(no_contract_invalid
        .issues
        .iter()
        .any(|issue| issue.target == TargetDto::Headers));
    assert!(no_contract_invalid
        .issues
        .iter()
        .any(|issue| issue.target == TargetDto::Body));

    let after_yaml = fs::read_to_string(&response_path).unwrap();
    assert_eq!(before_yaml, after_yaml, "validation must not mutate YAML");
}

#[tokio::test]
async fn v2_response_validation_reports_unknown_and_cyclic_refs_as_storage_errors() {
    for name in ["unknown", "cyclic"] {
        let temp = TempDir::new().unwrap();
        let root = temp.path().join("workspace");
        write_v2_workspace(&root);
        let app = apix_adapters::compose(root.clone()).unwrap();
        let endpoint = endpoint_create_inner(
            &app,
            contract::EndpointCreateParams {
                collection_id: COL_A.into(),
                parent_folder_id: None,
                index: None,
                draft: endpoint_draft_for_response(),
                base_tree_revision: None,
            },
        )
        .unwrap();
        let created = datamodel_create_inner(
            &app,
            DataModelCreateParams {
                collection_id: COL_A.into(),
                draft: draft("RefModel", json!({ "type": "boolean" })),
            },
        )
        .unwrap();
        let ref_id = if name == "cyclic" {
            created.id.as_str()
        } else {
            "dm-dddddddddddddddddddddddddddddddd"
        };
        write_file(
            &root,
            &format!("collections/{COL_A}/datamodels/{}.yaml", created.id),
            &format!(
                "formatVersion: 2\nid: {}\nrevision: {REV}\nname: RefModel\nschema:\n  $ref: {ref_id}\n",
                created.id
            ),
        );
        let error = response_map_validate_inner(
            &app,
            ResponseMapValidateParams {
                collection_id: COL_A.into(),
                endpoint_id: endpoint.id,
                status_code: 200,
                headers_json: "{}".into(),
                body_json: "true".into(),
            },
        )
        .unwrap_err();
        assert_eq!(error.code, "STORAGE_ERROR", "{name}");
    }
}

fn endpoint_draft_for_response() -> contract::EndpointDraftDto {
    contract::EndpointDraftDto {
        name: "Get user".into(),
        protocol: contract::ProtocolType::Http,
        path: "/users/{id}".into(),
        params: vec![],
        description: None,
        tags: vec![],
        metadata: contract::EndpointMetadataDto::default(),
        operation: contract::EndpointOperationDto {
            protocol: contract::ProtocolType::Http,
            auth: None,
            variables: vec![],
            scripts: contract::EndpointScriptsDto {
                pre_request: None,
                post_response: None,
            },
            execution: contract::EndpointExecutionDto {
                timeout_ms: contract::DecimalU64(30_000),
                network: None,
            },
            extension: contract::EndpointHttpExtensionDto {
                method: "get".into(),
                url: "/users/{id}".into(),
                query: vec![],
                headers: vec![],
                body_kind: contract::BodyKind::None,
                body: String::new(),
                form_fields: vec![],
                path_params: vec![],
                multipart_fields: vec![],
                body_file_name: None,
                graphql_variables: String::new(),
                graphql_operation_name: None,
            },
        },
    }
}
