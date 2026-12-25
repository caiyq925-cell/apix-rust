use super::*;
use std::fs;
use std::path::Path;

use apix_core::contract::{
    BodyKind, DecimalU64, EffectiveEndpointAuthSource, EndpointAuthEnvelopeDto, EndpointDraftDto,
    EndpointExecutionDto, EndpointFolderDeleteParams, EndpointFolderDto, EndpointFolderLoadParams,
    EndpointHttpExtensionDto, EndpointMetadataDto, EndpointNetworkOverride, EndpointNodeDto,
    EndpointOperationDto, EndpointScriptSlotOverride, EndpointScriptsDto, EndpointScriptsOverride,
    EndpointScriptsOverrideDto, EndpointTimeoutOverride, EndpointTreeNodeSummary,
    EndpointVariablesOverride, KeyValue, ProtocolType,
};
use tempfile::TempDir;

const WS_ID: &str = "ws-0123456789abcdef0123456789abcdef";
const COL_ID: &str = "col-0123456789abcdef0123456789abcdef";
const REV: &str = "rev-0123456789abcdef0123456789abcdef";
const AUTH_ID: &str = "auth-0123456789abcdef0123456789abcdef";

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
            "formatVersion: 2\nid: {WS_ID}\nname: Endpoint Command Workspace\ncollections:\n  - {COL_ID}\n"
        ),
    );
    write_file(
        root,
        &format!("collections/{COL_ID}/collection.yaml"),
        &format!("formatVersion: 2\nid: {COL_ID}\nname: API\nrevision: {REV}\nnodes: []\n"),
    );
}

fn endpoint_draft(name: &str) -> EndpointDraftDto {
    EndpointDraftDto {
        name: name.into(),
        protocol: ProtocolType::Http,
        path: "/users/{id}".into(),
        params: vec![KeyValue {
            key: "id".into(),
            value: "42".into(),
            enabled: true,
        }],
        description: Some("Endpoint description".into()),
        tags: vec!["users".into()],
        metadata: EndpointMetadataDto::default(),
        operation: EndpointOperationDto {
            protocol: ProtocolType::Http,
            auth: Some(EndpointAuthEnvelopeDto {
                mode: Some(contract::AuthMode::Inherit),
                reference: None,
            }),
            variables: vec![KeyValue {
                key: "user".into(),
                value: "42".into(),
                enabled: true,
            }],
            scripts: EndpointScriptsDto {
                pre_request: Some("pre".into()),
                post_response: None,
            },
            execution: EndpointExecutionDto {
                timeout_ms: DecimalU64(30_000),
                network: None,
            },
            extension: EndpointHttpExtensionDto {
                method: "get".into(),
                url: "{{base}}/users/{id}".into(),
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
            },
        },
    }
}

fn folder_id(summary: &EndpointTreeSummary) -> String {
    match &summary.nodes[0] {
        EndpointTreeNodeSummary::Folder { id, .. } => id.clone(),
        other => panic!("expected folder node, got {other:?}"),
    }
}

#[tokio::test]
async fn v1_workspace_omits_endpoint_trees_and_rejects_endpoint_writes() {
    let (temp, app) = temp_app();
    let opened = workspace_open_inner(&app).await.unwrap();
    assert_eq!(opened.format_version, 1);
    assert!(opened.endpoint_trees.is_none());
    let wire = serde_json::to_value(&opened).unwrap();
    assert!(wire.get("endpointTrees").is_none());

    let list = endpoint_list_inner(
        &app,
        EndpointListParams {
            collection_id: "col-default".into(),
        },
    )
    .unwrap();
    assert!(list.endpoints.is_empty());
    assert!(list.tree_revision.is_none());

    let created = endpoint_create_inner(
        &app,
        EndpointCreateParams {
            collection_id: "col-default".into(),
            parent_folder_id: None,
            index: None,
            draft: endpoint_draft("Blocked"),
            base_tree_revision: None,
        },
    )
    .unwrap_err();
    assert_eq!(created.code, "WORKSPACE_READ_ONLY");
    assert_eq!(
        created.message,
        "Workspace formatVersion 1 is read-only; migrate to formatVersion 2 before writing"
    );
    assert!(!temp
        .path()
        .join("workspace")
        .join("collections")
        .join("col-default")
        .join("endpoints.yaml")
        .exists());
}

#[tokio::test]
async fn v2_endpoint_commands_complete_crud_folder_tree_and_effective_auth() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v2_workspace(&root);
    let app = apix_adapters::compose(root.clone()).unwrap();

    let opened = workspace_open_inner(&app).await.unwrap();
    assert_eq!(opened.format_version, 2);
    assert_eq!(opened.endpoint_trees, Some(vec![]));
    let wire = serde_json::to_value(&opened).unwrap();
    assert_eq!(wire["endpointTrees"], serde_json::json!([]));

    let initial = endpoint_list_inner(
        &app,
        EndpointListParams {
            collection_id: COL_ID.into(),
        },
    )
    .unwrap();
    assert!(initial.endpoints.is_empty());
    assert!(initial.tree_revision.is_none());

    let folder_summary = endpoint_folder_create_inner(
        &app,
        EndpointFolderCreateParams {
            collection_id: COL_ID.into(),
            parent_folder_id: None,
            index: None,
            name: "Users".into(),
            base_tree_revision: None,
        },
    )
    .unwrap();
    assert_eq!(folder_summary.collection_id, COL_ID);
    let first_tree_revision = folder_summary.revision.clone();
    assert!(first_tree_revision.starts_with("rev-"));
    let folder = folder_id(&folder_summary);
    assert!(folder.starts_with("fld-"));

    let stale_create = endpoint_create_inner(
        &app,
        EndpointCreateParams {
            collection_id: COL_ID.into(),
            parent_folder_id: Some(folder.clone()),
            index: None,
            draft: endpoint_draft("Stale"),
            base_tree_revision: None,
        },
    )
    .unwrap_err();
    assert_eq!(stale_create.code, "SAVE_CONFLICT");
    assert_eq!(
        stale_create
            .details
            .as_ref()
            .and_then(|details| details.get("currentRevision"))
            .map(String::as_str),
        Some(first_tree_revision.as_str())
    );

    let created = endpoint_create_inner(
        &app,
        EndpointCreateParams {
            collection_id: COL_ID.into(),
            parent_folder_id: Some(folder.clone()),
            index: Some(0),
            draft: endpoint_draft("Get user"),
            base_tree_revision: Some(first_tree_revision.clone()),
        },
    )
    .unwrap();
    assert!(created.id.starts_with("ep-"));
    assert_eq!(created.id.len(), 35);
    assert!(created.revision.starts_with("rev-"));
    assert_eq!(created.name, "Get user");
    assert_eq!(created.path, "/users/{id}");
    assert_eq!(created.operation.extension.method, "GET");
    assert!(root
        .join("collections")
        .join(COL_ID)
        .join("endpoints")
        .join(format!("{}.yaml", created.id))
        .is_file());

    let after_create = endpoint_list_inner(
        &app,
        EndpointListParams {
            collection_id: COL_ID.into(),
        },
    )
    .unwrap();
    let tree_revision = after_create.tree_revision.clone().unwrap();
    assert_ne!(tree_revision, first_tree_revision);
    assert_eq!(after_create.endpoints.len(), 1);
    assert_eq!(after_create.endpoints[0].id, created.id);
    assert_eq!(after_create.endpoints[0].method, "GET");
    assert_eq!(after_create.endpoints[0].name, "Get user");
    assert_eq!(after_create.endpoints[0].path, "/users/{id}");

    let opened_tree = workspace_open_inner(&app).await.unwrap();
    let trees = opened_tree.endpoint_trees.clone().unwrap();
    assert_eq!(trees.len(), 1);
    match &trees[0].nodes[0] {
        EndpointTreeNodeSummary::Folder { children, .. } => match &children[0] {
            EndpointTreeNodeSummary::Endpoint {
                endpoint_id,
                name,
                method,
                path,
            } => {
                assert_eq!(endpoint_id, &created.id);
                assert_eq!(name, "Get user");
                assert_eq!(method, "GET");
                assert_eq!(path, "/users/{id}");
            }
            other => panic!("expected endpoint node, got {other:?}"),
        },
        other => panic!("expected folder node, got {other:?}"),
    }

    let loaded = endpoint_load_inner(
        &app,
        EndpointLoadParams {
            collection_id: COL_ID.into(),
            endpoint_id: created.id.clone(),
        },
    )
    .unwrap();
    assert_eq!(loaded.endpoint.id, created.id);
    assert_eq!(
        loaded.effective.auth.source,
        EffectiveEndpointAuthSource::None
    );
    assert!(loaded.effective.auth.auth_id.is_none());
    assert_eq!(loaded.effective.execution.timeout_ms, DecimalU64(30_000));
    assert_eq!(loaded.effective.network_settings.max_redirects, 5);
    let loaded_wire = serde_json::to_value(&loaded).unwrap();
    assert_eq!(loaded_wire["effective"]["execution"]["timeoutMs"], "30000");

    let updated_folder = endpoint_folder_update_inner(
        &app,
        EndpointFolderUpdateParams {
            collection_id: COL_ID.into(),
            folder: EndpointFolderDto {
                id: folder.clone(),
                name: "Users".into(),
                auth_mode: contract::AuthMode::Config,
                auth_ref: Some(AUTH_ID.into()),
                variables: EndpointVariablesOverride::Set {
                    value: vec![KeyValue {
                        key: "b".into(),
                        value: "folder".into(),
                        enabled: true,
                    }],
                },
                scripts: EndpointScriptsOverride::Clear,
                network: EndpointNetworkOverride::Inherit,
                timeout_ms: EndpointTimeoutOverride::Set {
                    value: DecimalU64(4_000),
                },
                children: vec![EndpointNodeDto::Endpoint {
                    endpoint_id: created.id.clone(),
                }],
            },
            base_tree_revision: tree_revision,
        },
    )
    .unwrap();
    let tree_revision = updated_folder.revision.clone();

    let loaded = endpoint_load_inner(
        &app,
        EndpointLoadParams {
            collection_id: COL_ID.into(),
            endpoint_id: created.id.clone(),
        },
    )
    .unwrap();
    assert_eq!(
        loaded.effective.auth.source,
        EffectiveEndpointAuthSource::Folder
    );
    assert_eq!(loaded.effective.auth.auth_id.as_deref(), Some(AUTH_ID));
    assert_eq!(loaded.effective.execution.timeout_ms, DecimalU64(4_000));
    assert_eq!(loaded.effective.scripts.pre_request.as_deref(), Some("pre"));
    assert_eq!(loaded.effective.scripts.post_response, None);
    let effective_vars: Vec<(&str, &str)> = loaded
        .effective
        .variables
        .iter()
        .map(|row| (row.key.as_str(), row.value.as_str()))
        .collect();
    assert_eq!(effective_vars, vec![("user", "42"), ("b", "folder")]);

    let mut edited = loaded.endpoint.clone();
    edited.name = "Get user v2".into();
    let wrong_base = endpoint_update_inner(
        &app,
        EndpointUpdateParams {
            collection_id: COL_ID.into(),
            endpoint: edited.clone(),
            base_endpoint_revision: "rev-00000000000000000000000000000000".into(),
            base_tree_revision: tree_revision.clone(),
        },
    )
    .unwrap_err();
    assert_eq!(wrong_base.code, "SAVE_CONFLICT");
    assert_eq!(
        wrong_base
            .details
            .as_ref()
            .and_then(|details| details.get("currentRevision"))
            .map(String::as_str),
        Some(created.revision.as_str())
    );

    let updated = endpoint_update_inner(
        &app,
        EndpointUpdateParams {
            collection_id: COL_ID.into(),
            endpoint: edited,
            base_endpoint_revision: created.revision.clone(),
            base_tree_revision: tree_revision,
        },
    )
    .unwrap();
    assert_ne!(updated.revision, created.revision);
    assert_eq!(updated.name, "Get user v2");

    let current_tree_revision = endpoint_list_inner(
        &app,
        EndpointListParams {
            collection_id: COL_ID.into(),
        },
    )
    .unwrap()
    .tree_revision
    .unwrap();
    let deleted = endpoint_delete_inner(
        &app,
        EndpointDeleteParams {
            collection_id: COL_ID.into(),
            endpoint_id: created.id.clone(),
            base_tree_revision: current_tree_revision,
        },
    )
    .unwrap();
    assert_eq!(deleted.collection_id, COL_ID);
    match &deleted.nodes[0] {
        EndpointTreeNodeSummary::Folder { children, .. } => assert!(children.is_empty()),
        other => panic!("expected folder node, got {other:?}"),
    }

    let missing = endpoint_load_inner(
        &app,
        EndpointLoadParams {
            collection_id: COL_ID.into(),
            endpoint_id: created.id.clone(),
        },
    )
    .unwrap_err();
    assert_eq!(missing.code, "ENDPOINT_NOT_FOUND");
    assert_eq!(missing.code, contract::ENDPOINT_NOT_FOUND_ERROR_CODE);

    let restarted = apix_adapters::compose(root).unwrap();
    let reopened = workspace_open_inner(&restarted).await.unwrap();
    assert_eq!(reopened.format_version, 2);
    let trees = reopened.endpoint_trees.unwrap();
    assert_eq!(trees.len(), 1);
    assert_eq!(trees[0].revision, deleted.revision);
    match &trees[0].nodes[0] {
        EndpointTreeNodeSummary::Folder { id, children, .. } => {
            assert_eq!(id, &folder);
            assert!(children.is_empty());
        }
        other => panic!("expected folder node, got {other:?}"),
    }
    assert!(endpoint_list_inner(
        &restarted,
        EndpointListParams {
            collection_id: COL_ID.into(),
        }
    )
    .unwrap()
    .endpoints
    .is_empty());
}

#[tokio::test]
async fn endpoint_commands_report_validation_not_found_and_conflict_errors() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v2_workspace(&root);
    let app = apix_adapters::compose(root).unwrap();
    workspace_open_inner(&app).await.unwrap();

    let invalid = endpoint_load_inner(
        &app,
        EndpointLoadParams {
            collection_id: COL_ID.into(),
            endpoint_id: "req-not-an-endpoint".into(),
        },
    )
    .unwrap_err();
    assert_eq!(invalid.code, domain::error_codes::INVALID_INPUT);
    assert_eq!(invalid.field_errors[0].field, "endpointId");

    let missing_endpoint = endpoint_load_inner(
        &app,
        EndpointLoadParams {
            collection_id: COL_ID.into(),
            endpoint_id: "ep-00000000000000000000000000000000".into(),
        },
    )
    .unwrap_err();
    assert_eq!(missing_endpoint.code, "ENDPOINT_NOT_FOUND");

    let invalid_draft = endpoint_create_inner(
        &app,
        EndpointCreateParams {
            collection_id: COL_ID.into(),
            parent_folder_id: None,
            index: None,
            draft: EndpointDraftDto {
                name: " Bad ".into(),
                ..endpoint_draft("Bad")
            },
            base_tree_revision: None,
        },
    )
    .unwrap_err();
    assert_eq!(invalid_draft.code, domain::error_codes::INVALID_INPUT);
    assert!(invalid_draft
        .field_errors
        .iter()
        .any(|issue| issue.field == "name"));

    let missing_folder = endpoint_folder_create_inner(
        &app,
        EndpointFolderCreateParams {
            collection_id: COL_ID.into(),
            parent_folder_id: Some("fld-00000000000000000000000000000000".into()),
            index: None,
            name: "Nested".into(),
            base_tree_revision: None,
        },
    )
    .unwrap_err();
    assert_eq!(missing_folder.code, "ENDPOINT_FOLDER_NOT_FOUND");
    assert_eq!(
        missing_folder.code,
        contract::ENDPOINT_FOLDER_NOT_FOUND_ERROR_CODE
    );

    let folder_summary = endpoint_folder_create_inner(
        &app,
        EndpointFolderCreateParams {
            collection_id: COL_ID.into(),
            parent_folder_id: None,
            index: None,
            name: "Root".into(),
            base_tree_revision: None,
        },
    )
    .unwrap();
    let folder = folder_id(&folder_summary);
    let missing_folder_update = endpoint_folder_update_inner(
        &app,
        EndpointFolderUpdateParams {
            collection_id: COL_ID.into(),
            folder: EndpointFolderDto {
                id: "fld-00000000000000000000000000000000".into(),
                name: "Missing".into(),
                auth_mode: contract::AuthMode::Inherit,
                auth_ref: None,
                variables: EndpointVariablesOverride::Inherit,
                scripts: EndpointScriptsOverride::Inherit,
                network: EndpointNetworkOverride::Inherit,
                timeout_ms: EndpointTimeoutOverride::Inherit,
                children: vec![],
            },
            base_tree_revision: folder_summary.revision.clone(),
        },
    )
    .unwrap_err();
    assert_eq!(missing_folder_update.code, "ENDPOINT_FOLDER_NOT_FOUND");

    let stale_tree = endpoint_folder_update_inner(
        &app,
        EndpointFolderUpdateParams {
            collection_id: COL_ID.into(),
            folder: EndpointFolderDto {
                id: folder,
                name: "Root".into(),
                auth_mode: contract::AuthMode::Inherit,
                auth_ref: None,
                variables: EndpointVariablesOverride::Inherit,
                scripts: EndpointScriptsOverride::Inherit,
                network: EndpointNetworkOverride::Inherit,
                timeout_ms: EndpointTimeoutOverride::Inherit,
                children: vec![],
            },
            base_tree_revision: "rev-00000000000000000000000000000000".into(),
        },
    )
    .unwrap_err();
    assert_eq!(stale_tree.code, "SAVE_CONFLICT");
    assert_eq!(
        stale_tree
            .details
            .as_ref()
            .and_then(|details| details.get("currentRevision"))
            .map(String::as_str),
        Some(folder_summary.revision.as_str())
    );

    let generated = apix_core::contract::typescript_bindings();
    for needle in [
        "export const ENDPOINT_LIST_COMMAND = 'endpoint_list' as const;",
        "export const ENDPOINT_LOAD_COMMAND = 'endpoint_load' as const;",
        "export const ENDPOINT_CREATE_COMMAND = 'endpoint_create' as const;",
        "export const ENDPOINT_UPDATE_COMMAND = 'endpoint_update' as const;",
        "export const ENDPOINT_DELETE_COMMAND = 'endpoint_delete' as const;",
        "export const ENDPOINT_FOLDER_CREATE_COMMAND = 'endpoint_folder_create' as const;",
        "export const ENDPOINT_FOLDER_UPDATE_COMMAND = 'endpoint_folder_update' as const;",
        "export const ENDPOINT_FOLDER_DELETE_COMMAND = 'endpoint_folder_delete' as const;",
        "export const ENDPOINT_FOLDER_LOAD_COMMAND = 'endpoint_folder_load' as const;",
        "export const ENDPOINT_NOT_FOUND_ERROR_CODE = 'ENDPOINT_NOT_FOUND' as const;",
        "export const ENDPOINT_FOLDER_NOT_FOUND_ERROR_CODE = 'ENDPOINT_FOLDER_NOT_FOUND' as const;",
        "export type EndpointFolderDeleteParams",
        "export type EndpointFolderLoadParams",
        "export type EndpointLoadResponse",
        "endpointTrees?: Array<EndpointTreeSummary>",
    ] {
        assert!(
            generated.contains(needle),
            "missing generated contract: {needle}"
        );
    }
    assert_eq!(
        contract::ENDPOINT_NOT_FOUND_ERROR_CODE,
        "ENDPOINT_NOT_FOUND"
    );
    assert_eq!(
        contract::ENDPOINT_FOLDER_NOT_FOUND_ERROR_CODE,
        "ENDPOINT_FOLDER_NOT_FOUND"
    );
}

#[tokio::test]
async fn endpoint_folder_load_and_delete_roundtrip_preserves_overrides_and_guards_non_empty() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    write_v2_workspace(&root);
    let app = apix_adapters::compose(root.clone()).unwrap();
    workspace_open_inner(&app).await.unwrap();

    let folder_summary = endpoint_folder_create_inner(
        &app,
        EndpointFolderCreateParams {
            collection_id: COL_ID.into(),
            parent_folder_id: None,
            index: None,
            name: "Users".into(),
            base_tree_revision: None,
        },
    )
    .unwrap();
    let folder_id_value = folder_id(&folder_summary);
    let tree_revision = folder_summary.revision.clone();
    let created = endpoint_create_inner(
        &app,
        EndpointCreateParams {
            collection_id: COL_ID.into(),
            parent_folder_id: Some(folder_id_value.clone()),
            index: None,
            draft: endpoint_draft("Get user"),
            base_tree_revision: Some(tree_revision),
        },
    )
    .unwrap();
    let list = endpoint_list_inner(
        &app,
        EndpointListParams {
            collection_id: COL_ID.into(),
        },
    )
    .unwrap();
    let tree_revision = list.tree_revision.unwrap();
    let updated = endpoint_folder_update_inner(
        &app,
        EndpointFolderUpdateParams {
            collection_id: COL_ID.into(),
            folder: EndpointFolderDto {
                id: folder_id_value.clone(),
                name: "Users v1".into(),
                auth_mode: contract::AuthMode::Config,
                auth_ref: Some(AUTH_ID.into()),
                variables: EndpointVariablesOverride::Set {
                    value: vec![KeyValue {
                        key: "region".into(),
                        value: "eu".into(),
                        enabled: true,
                    }],
                },
                scripts: EndpointScriptsOverride::Set {
                    value: EndpointScriptsOverrideDto {
                        pre_request: EndpointScriptSlotOverride::Set {
                            value: "pre".into(),
                        },
                        post_response: EndpointScriptSlotOverride::Clear,
                    },
                },
                network: EndpointNetworkOverride::Set {
                    value: contract::RequestNetwork {
                        follow_redirects: Some(false),
                        ..Default::default()
                    },
                },
                timeout_ms: EndpointTimeoutOverride::Set {
                    value: DecimalU64(4_500),
                },
                children: vec![EndpointNodeDto::Endpoint {
                    endpoint_id: created.id.clone(),
                }],
            },
            base_tree_revision: tree_revision,
        },
    )
    .unwrap();
    let tree_revision = updated.revision.clone();

    let loaded = endpoint_folder_load_inner(
        &app,
        EndpointFolderLoadParams {
            collection_id: COL_ID.into(),
            folder_id: folder_id_value.clone(),
        },
    )
    .unwrap();
    assert_eq!(loaded.id, folder_id_value);
    assert_eq!(loaded.name, "Users v1");
    assert_eq!(loaded.auth_mode, contract::AuthMode::Config);
    assert_eq!(loaded.auth_ref.as_deref(), Some(AUTH_ID));
    assert_eq!(
        loaded.variables,
        EndpointVariablesOverride::Set {
            value: vec![KeyValue {
                key: "region".into(),
                value: "eu".into(),
                enabled: true,
            }],
        }
    );
    assert!(matches!(
        loaded.scripts,
        EndpointScriptsOverride::Set { .. }
    ));
    assert_eq!(
        loaded.network,
        EndpointNetworkOverride::Set {
            value: contract::RequestNetwork {
                follow_redirects: Some(false),
                ..Default::default()
            },
        }
    );
    assert_eq!(
        loaded.timeout_ms,
        EndpointTimeoutOverride::Set {
            value: DecimalU64(4_500),
        }
    );
    assert_eq!(loaded.children.len(), 1);

    let mut renamed = loaded.clone();
    renamed.name = "Users v2".into();
    let renamed_summary = endpoint_folder_update_inner(
        &app,
        EndpointFolderUpdateParams {
            collection_id: COL_ID.into(),
            folder: renamed,
            base_tree_revision: tree_revision.clone(),
        },
    )
    .unwrap();
    let tree_revision = renamed_summary.revision.clone();
    let after_rename = endpoint_folder_load_inner(
        &app,
        EndpointFolderLoadParams {
            collection_id: COL_ID.into(),
            folder_id: folder_id_value.clone(),
        },
    )
    .unwrap();
    assert_eq!(after_rename.name, "Users v2");
    assert_eq!(after_rename.auth_ref.as_deref(), Some(AUTH_ID));
    assert_eq!(after_rename.children.len(), 1);

    let non_empty = endpoint_folder_delete_inner(
        &app,
        EndpointFolderDeleteParams {
            collection_id: COL_ID.into(),
            folder_id: folder_id_value.clone(),
            base_tree_revision: tree_revision.clone(),
        },
    )
    .unwrap_err();
    assert_eq!(non_empty.code, domain::error_codes::INVALID_INPUT);
    assert_eq!(non_empty.message, "Folder is not empty");
    assert!(non_empty.field_errors.is_empty());

    let stale = endpoint_folder_delete_inner(
        &app,
        EndpointFolderDeleteParams {
            collection_id: COL_ID.into(),
            folder_id: folder_id_value.clone(),
            base_tree_revision: "rev-00000000000000000000000000000000".into(),
        },
    )
    .unwrap_err();
    assert_eq!(stale.code, "SAVE_CONFLICT");

    let missing = endpoint_folder_load_inner(
        &app,
        EndpointFolderLoadParams {
            collection_id: COL_ID.into(),
            folder_id: "fld-00000000000000000000000000000000".into(),
        },
    )
    .unwrap_err();
    assert_eq!(missing.code, "ENDPOINT_FOLDER_NOT_FOUND");

    let invalid_id = endpoint_folder_load_inner(
        &app,
        EndpointFolderLoadParams {
            collection_id: COL_ID.into(),
            folder_id: "fld-not-safe".into(),
        },
    )
    .unwrap_err();
    assert_eq!(invalid_id.code, domain::error_codes::INVALID_INPUT);
    assert_eq!(invalid_id.field_errors[0].field, "folderId");

    let after_delete_endpoint = endpoint_delete_inner(
        &app,
        EndpointDeleteParams {
            collection_id: COL_ID.into(),
            endpoint_id: created.id.clone(),
            base_tree_revision: tree_revision,
        },
    )
    .unwrap();
    let deleted = endpoint_folder_delete_inner(
        &app,
        EndpointFolderDeleteParams {
            collection_id: COL_ID.into(),
            folder_id: folder_id_value.clone(),
            base_tree_revision: after_delete_endpoint.revision.clone(),
        },
    )
    .unwrap();
    assert!(deleted.nodes.is_empty());

    let missing_after_delete = endpoint_folder_load_inner(
        &app,
        EndpointFolderLoadParams {
            collection_id: COL_ID.into(),
            folder_id: folder_id_value,
        },
    )
    .unwrap_err();
    assert_eq!(missing_after_delete.code, "ENDPOINT_FOLDER_NOT_FOUND");

    let restarted = apix_adapters::compose(root.clone()).unwrap();
    let reopened = workspace_open_inner(&restarted).await.unwrap();
    let trees = reopened.endpoint_trees.unwrap();
    assert_eq!(trees.len(), 1);
    assert_eq!(trees[0].revision, deleted.revision);
    assert!(trees[0].nodes.is_empty());
    assert!(!root
        .join("collections")
        .join(COL_ID)
        .join("endpoints")
        .join(format!("{}.yaml", created.id))
        .exists());
}
