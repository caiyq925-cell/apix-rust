//! V0.2-002 S1 DataModel and response-map integration tests: strict file round-trip,
//! CRUD with revision locks, cross-collection `$ref` resolution and loader rejection rules.

use std::fs;
use std::path::Path;

use apix_adapters::workspace::v2::{
    parse_datamodel_file_v2, parse_response_map_file_v2, serialize_datamodel_file_v2,
    serialize_response_map_file_v2, V2Workspace,
};
use apix_core::domain::{
    is_safe_datamodel_id, is_safe_revision, BodyKind, DataExample, DataModelDraft, DataModelId,
    DataModelProperty, DataModelV2, EndpointDraft, EndpointResponseEntry, EndpointResponseMapDraft,
    EndpointResponseMapV2, ExecutionV2, HttpExtensionV2, JsonSchema, MetadataV2,
    ProtocolExtensionV2, ProtocolType, RequestContentV2, ScriptsV2,
};
use tempfile::TempDir;

const WS_ID: &str = "ws-0123456789abcdef0123456789abcdef";
const COL_A: &str = "col-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const COL_B: &str = "col-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const REV: &str = "rev-0123456789abcdef0123456789abcdef";
const DM_A: &str = "dm-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const DM_B: &str = "dm-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
const EP_ID: &str = "ep-0123456789abcdef0123456789abcdef";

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
            "formatVersion: 2\nid: {WS_ID}\nname: DataModel Workspace\ncollections:\n  - {COL_A}\n  - {COL_B}\n"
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

fn write_v1_workspace(root: &Path) {
    write_file(
        root,
        "apix.yaml",
        "formatVersion: 1\nid: ws-0123456789abcdef0123456789abcdef\nname: Legacy\ncollections:\n  - col-default\n",
    );
    write_file(
        root,
        "collections/col-default/collection.yaml",
        "formatVersion: 1\nid: col-default\nname: Default\nrequestIds: []\n",
    );
}

fn user_schema() -> JsonSchema {
    JsonSchema::Object_ {
        properties: vec![DataModelProperty {
            key: "id".into(),
            schema: JsonSchema::String_ {
                pattern: Some("^[a-z0-9]+$".into()),
                min_length: Some(1),
                max_length: Some(32),
                enum_: None,
            },
            description: Some("User id".into()),
            example: Some(serde_json::json!("u1")),
            mock_hint: Some("@guid".into()),
            required: true,
        }],
        required: vec!["id".into()],
        additional_properties: false,
    }
}

fn sample_model() -> DataModelV2 {
    DataModelV2 {
        id: DataModelId(DM_A.into()),
        revision: REV.into(),
        name: "User".into(),
        description: Some("Project user".into()),
        schema: user_schema(),
        examples: vec![DataExample {
            label: "sample".into(),
            value: serde_json::json!({"id": "u1"}),
        }],
        metadata: MetadataV2::default(),
    }
}

fn draft(name: &str, schema: JsonSchema) -> DataModelDraft {
    DataModelDraft {
        name: name.into(),
        description: None,
        schema,
        examples: vec![],
        metadata: MetadataV2::default(),
    }
}

fn endpoint_draft() -> EndpointDraft {
    EndpointDraft {
        name: "Get user".into(),
        protocol: ProtocolType::Http,
        path: "/users/{id}".into(),
        params: vec![],
        operation: RequestContentV2 {
            protocol: ProtocolType::Http,
            auth: None,
            variables: vec![],
            scripts: ScriptsV2::default(),
            execution: ExecutionV2::default(),
            extension: ProtocolExtensionV2::Http(HttpExtensionV2 {
                method: "GET".into(),
                url: "/users/{id}".into(),
                query: vec![],
                headers: vec![],
                body_kind: BodyKind::None,
                body: String::new(),
                form_fields: vec![],
                path_params: vec![],
                multipart_fields: vec![],
                body_file_name: None,
                graphql_variables: String::new(),
                graphql_operation_name: None,
            }),
        },
        description: None,
        tags: vec![],
        metadata: Default::default(),
    }
}

fn assert_storage_error(result: Result<impl std::fmt::Debug, apix_core::domain::AppError>) {
    assert_eq!(result.unwrap_err().code, "STORAGE_ERROR");
}

#[test]
fn datamodel_and_response_files_roundtrip_with_json_schema_keys() {
    let model = sample_model();
    let yaml = serialize_datamodel_file_v2(&model).unwrap();
    assert!(yaml.contains("formatVersion: 2"));
    assert!(yaml.contains("type: object"));
    assert!(yaml.contains("additionalProperties: false"));
    assert!(yaml.contains("mockHint:"));
    assert!(!yaml.contains("required: true"));
    let parsed = parse_datamodel_file_v2(&yaml).unwrap();
    assert_eq!(parsed, model);
    assert_eq!(serialize_datamodel_file_v2(&parsed).unwrap(), yaml);

    let map = EndpointResponseMapV2 {
        endpoint_id: apix_core::domain::EndpointId(EP_ID.into()),
        revision: REV.into(),
        responses: vec![EndpointResponseEntry {
            status_code: vec![200, 201],
            headers_schema: JsonSchema::object(vec![], vec![]),
            body_schema: JsonSchema::Ref_ { path: DM_A.into() },
            description: Some("OK".into()),
            examples: vec![],
        }],
    };
    let map_yaml = serialize_response_map_file_v2(&map).unwrap();
    assert!(map_yaml.contains("$ref:"));
    assert!(map_yaml.contains("statusCode:"));
    let parsed_map = parse_response_map_file_v2(&map_yaml).unwrap();
    assert_eq!(parsed_map, map);
    assert_eq!(
        serialize_response_map_file_v2(&parsed_map).unwrap(),
        map_yaml
    );

    assert_storage_error(parse_datamodel_file_v2(&format!("{yaml}extra: true\n")));
    assert_eq!(
        parse_datamodel_file_v2(&yaml.replacen("formatVersion: 2", "formatVersion: 1", 1))
            .unwrap_err()
            .code,
        "UNSUPPORTED_FORMAT"
    );
    let unknown_keyword = yaml.replacen("type: object", "type: object\n  format: uuid", 1);
    assert_storage_error(parse_datamodel_file_v2(&unknown_keyword));
}

#[test]
fn datamodel_crud_loop_keeps_stable_ids_and_increments_revision() {
    let temp = TempDir::new().unwrap();
    write_v2_workspace(temp.path());
    let workspace = V2Workspace::open(temp.path()).unwrap();
    assert!(workspace.list_datamodels(COL_A).unwrap().is_empty());

    let created = workspace
        .create_datamodel(COL_A, draft("User", user_schema()))
        .unwrap();
    assert!(is_safe_datamodel_id(&created.id.0));
    assert!(is_safe_revision(&created.revision));
    assert_eq!(workspace.load_datamodel(&created.id.0).unwrap(), created);
    assert_eq!(
        workspace.list_datamodels(COL_A).unwrap(),
        vec![created.clone()]
    );

    let mut next = created.clone();
    next.name = "Account".into();
    let updated = workspace
        .update_datamodel(&next, &created.revision)
        .unwrap();
    assert_eq!(updated.id, created.id);
    assert_ne!(updated.revision, created.revision);
    assert_eq!(updated.name, "Account");

    let conflict = workspace
        .update_datamodel(&updated, &created.revision)
        .unwrap_err();
    assert_eq!(conflict.code, "SAVE_CONFLICT");

    workspace
        .delete_datamodel(&updated.id.0, &updated.revision)
        .unwrap();
    assert_eq!(
        workspace.load_datamodel(&updated.id.0).unwrap_err().code,
        "DATAMODEL_NOT_FOUND"
    );
}

#[test]
fn cross_collection_refs_resolve_and_cycles_or_unknown_ids_fail_closed() {
    let temp = TempDir::new().unwrap();
    write_v2_workspace(temp.path());
    let workspace = V2Workspace::open(temp.path()).unwrap();
    let target = workspace
        .create_datamodel(COL_B, draft("Address", user_schema()))
        .unwrap();
    let source = workspace
        .create_datamodel(
            COL_A,
            draft(
                "User",
                JsonSchema::Object_ {
                    properties: vec![DataModelProperty {
                        key: "address".into(),
                        schema: JsonSchema::Ref_ {
                            path: target.id.0.clone(),
                        },
                        description: None,
                        example: None,
                        mock_hint: None,
                        required: true,
                    }],
                    required: vec!["address".into()],
                    additional_properties: true,
                },
            ),
        )
        .unwrap();
    let resolved = workspace.resolve_datamodel_schema(&source.id.0).unwrap();
    match resolved {
        JsonSchema::Object_ { properties, .. } => assert!(properties[0].schema.is_object()),
        other => panic!("expected expanded object, got {other:?}"),
    }

    let blocked = workspace
        .delete_datamodel(&target.id.0, &target.revision)
        .unwrap_err();
    assert_eq!(blocked.code, "STORAGE_ERROR");

    write_file(
        temp.path(),
        &format!("collections/{COL_A}/datamodels/{DM_A}.yaml"),
        &format!(
            "formatVersion: 2\nid: {DM_A}\nrevision: {REV}\nname: Broken\nschema:\n  $ref: {DM_B}\n"
        ),
    );
    assert_storage_error(V2Workspace::open(temp.path()));
}

#[test]
fn response_map_binds_to_endpoint_and_rejects_overlapping_status_codes() {
    let temp = TempDir::new().unwrap();
    write_v2_workspace(temp.path());
    let workspace = V2Workspace::open(temp.path()).unwrap();
    let endpoint = workspace
        .create_endpoint(COL_A, None, None, endpoint_draft(), None)
        .unwrap();
    let created = workspace
        .create_response_map(
            COL_A,
            &endpoint.id.0,
            EndpointResponseMapDraft {
                responses: vec![EndpointResponseEntry {
                    status_code: vec![200],
                    headers_schema: JsonSchema::object(vec![], vec![]),
                    body_schema: user_schema(),
                    description: Some("OK".into()),
                    examples: vec![],
                }],
            },
        )
        .unwrap();
    assert_eq!(created.endpoint_id, endpoint.id);
    assert_eq!(
        workspace.load_response_map(COL_A, &endpoint.id.0).unwrap(),
        created
    );

    let overlap = workspace
        .update_response_map(
            COL_A,
            &EndpointResponseMapV2 {
                endpoint_id: endpoint.id.clone(),
                revision: created.revision.clone(),
                responses: vec![
                    EndpointResponseEntry {
                        status_code: vec![200],
                        headers_schema: JsonSchema::Null,
                        body_schema: JsonSchema::Null,
                        description: None,
                        examples: vec![],
                    },
                    EndpointResponseEntry {
                        status_code: vec![200],
                        headers_schema: JsonSchema::Null,
                        body_schema: JsonSchema::Null,
                        description: None,
                        examples: vec![],
                    },
                ],
            },
            &created.revision,
        )
        .unwrap_err();
    assert_eq!(overlap.code, "INVALID_INPUT");

    let tree = workspace.load_endpoint_tree(COL_A).unwrap().unwrap();
    workspace
        .delete_endpoint(COL_A, &endpoint.id.0, &tree.revision)
        .unwrap();
    V2Workspace::open(temp.path()).unwrap();
}

#[test]
fn v1_workspace_does_not_read_or_write_datamodels() {
    let temp = TempDir::new().unwrap();
    write_v1_workspace(temp.path());
    let workspace = V2Workspace::open(temp.path()).unwrap();
    assert!(workspace.is_read_only());
    assert!(workspace.list_datamodels("col-default").unwrap().is_empty());
    let error = workspace
        .create_datamodel("col-default", draft("User", user_schema()))
        .unwrap_err();
    assert_eq!(error.code, "WORKSPACE_READ_ONLY");
    assert!(!temp
        .path()
        .join("collections/col-default/datamodels")
        .exists());
}
