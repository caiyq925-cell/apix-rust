//! S1a loader integration tests: v1 read-only compatibility, write guard, v2 loading and strict
//! rejection on temporary workspaces (never touches a real apix.yaml).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use apix_adapters::ids::UuidGenerator;
use apix_adapters::workspace::v2::{
    parse_collection_variables_file_v2, parse_globals_file_v2, parse_network_file_v2,
    parse_request_file_v2, serialize_auth_config_file_v2, serialize_collection_file_v2,
    serialize_collection_variables_file_v2, serialize_environment_file_v2,
    serialize_globals_file_v2, serialize_network_file_v2, serialize_request_file_v2,
    serialize_saved_example_file_v2, V2Workspace,
};
use apix_adapters::workspace::FileWorkspaceRepository;
use apix_core::domain::{
    auth_secret_ref, build_secret_ref, migrate_collection_v1_to_v2, migrate_request_v1_to_v2,
    migrate_saved_example_v1_to_v2, AuthConfig, AuthId, AuthMode, AuthParams, AuthType, BodyKind,
    CollectionNode, Environment, EnvironmentId, EnvironmentVariable, ExecutionV2, HttpExtensionV2,
    ImportFormat, ImportSource, KeyValue, MetadataV2, NetworkScope, NetworkSettings,
    PlainVariableScope, ProtocolExtensionV2, ProtocolType, RequestContentV2, RequestDefinition,
    RequestDefinitionV2, RequestDraft, RequestHooks, RequestId, RequestNetwork, RequestPlacement,
    RequestProxyMode, SavedExample, SavedExampleDraft, SavedExampleRequest, SavedExampleResponse,
    SavedExampleV2, SavedResponseHeader, ScriptsV2, UpdatedByV2, WorkspaceView,
};
use apix_core::ports::WorkspaceRepository;
use tempfile::TempDir;

const COL_DEFAULT: &str = "col-default";
const V2_COL_ID: &str = "col-22222222222222222222222222222222";
const V2_FOLDER_ID: &str = "fld-33333333333333333333333333333333";
const V2_REQUEST_A: &str = "req-44444444444444444444444444444444";
const V2_REQUEST_B: &str = "req-55555555555555555555555555555555";
const V2_EXAMPLE_ID: &str = "ex-66666666666666666666666666666666";
const V2_ENV_ID: &str = "env-77777777777777777777777777777777";
const V2_AUTH_ID: &str = "auth-88888888888888888888888888888888";
const REV_A: &str = "rev-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const REV_B: &str = "rev-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn repository(root: &Path) -> FileWorkspaceRepository {
    FileWorkspaceRepository::new(root.to_path_buf(), Arc::new(UuidGenerator))
}

fn rich_draft(name: &str) -> RequestDraft {
    RequestDraft {
        id: None,
        name: Some(name.into()),
        method: "POST".into(),
        url: "http://127.0.0.1:8787/items/{id}".into(),
        query: vec![KeyValue::enabled("q", "value")],
        headers: vec![
            KeyValue::enabled("X-Test", "1"),
            KeyValue {
                key: "X-Off".into(),
                value: "disabled".into(),
                enabled: false,
            },
        ],
        body_kind: BodyKind::Json,
        body: "{\"a\":1}".into(),
        form_fields: vec![],
        path_params: vec![KeyValue::enabled("id", "42")],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![KeyValue {
            key: "disabled bad".into(),
            value: "kept".into(),
            enabled: false,
        }],
        hooks: RequestHooks {
            pre_request: Some("pre".into()),
            post_response: Some("post".into()),
        },
        timeout_ms: 4500,
        base_revision: None,
        auth_mode: None,
        auth_ref: None,
        network: Some(RequestNetwork {
            follow_redirects: Some(false),
            max_redirects: Some(0),
            retry_max_attempts: Some(2),
            proxy_mode: Some(RequestProxyMode::Direct),
            ..RequestNetwork::default()
        }),
    }
}

fn saved_request(def: &RequestDefinition) -> SavedExampleRequest {
    SavedExampleRequest {
        method: def.method.clone(),
        url: def.url.clone(),
        query: def.query.clone(),
        headers: def.headers.clone(),
        body_kind: def.body_kind,
        body: def.body.clone(),
        form_fields: def.form_fields.clone(),
        path_params: def.path_params.clone(),
        multipart_fields: def.multipart_fields.clone(),
        body_file_name: def.body_file_name.clone(),
        graphql_variables: def.graphql_variables.clone(),
        graphql_operation_name: def.graphql_operation_name.clone(),
        variables: def.variables.clone(),
        pre_request_script: def.hooks.pre_request.clone(),
        post_response_script: def.hooks.post_response.clone(),
        timeout_ms: def.timeout_ms,
        auth_mode: def.auth_mode,
        auth_ref: def.auth_ref.clone(),
        network: def.network.clone(),
    }
}

fn snapshot(root: &Path) -> (BTreeMap<String, Vec<u8>>, BTreeSet<String>) {
    fn visit(
        root: &Path,
        dir: &Path,
        files: &mut BTreeMap<String, Vec<u8>>,
        dirs: &mut BTreeSet<String>,
    ) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            let relative = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if entry.file_type().unwrap().is_dir() {
                dirs.insert(relative);
                visit(root, &path, files, dirs);
            } else {
                files.insert(relative, fs::read(path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    let mut dirs = BTreeSet::new();
    visit(root, root, &mut files, &mut dirs);
    (files, dirs)
}

fn write_file(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

async fn build_v1_workspace(
    root: &Path,
) -> (WorkspaceView, RequestDefinition, SavedExample, String) {
    let repo = repository(root);
    let initial = repo.open().await.unwrap();
    let folder_view = repo
        .create_folder(
            COL_DEFAULT,
            None,
            "Auth".into(),
            initial.collections[0].revision.clone(),
        )
        .await
        .unwrap();
    let folder_id = folder_view.collections[0]
        .nodes
        .iter()
        .find_map(|node| match node {
            CollectionNode::Folder { id, .. } => Some(id.clone()),
            CollectionNode::Request { .. } => None,
        })
        .expect("folder created");
    let collection_revision = folder_view.collections[0].revision.clone();
    let saved = repo
        .save_request_with_placement(
            rich_draft("Create item"),
            Some(RequestPlacement {
                collection_id: COL_DEFAULT.into(),
                parent_folder_id: Some(folder_id),
                index: Some(0),
                base_revision: collection_revision,
            }),
        )
        .await
        .unwrap();
    let request_id = saved.id.0.clone();
    let example = repo
        .save_example(SavedExampleDraft {
            id: None,
            request_id: request_id.clone(),
            name: "Success".into(),
            request: saved_request(&saved),
            response: Some(SavedExampleResponse {
                status: 200,
                headers: vec![SavedResponseHeader {
                    key: "Content-Type".into(),
                    value: "application/json".into(),
                }],
                body: "{\"ok\":true}".into(),
                body_truncated: false,
                body_invalid_utf8: false,
                body_bytes: 11,
                duration_ms: Some(8),
            }),
            base_revision: None,
        })
        .await
        .unwrap();
    repo.update_globals(
        vec![KeyValue::enabled("base", "http://127.0.0.1:8787")],
        None,
    )
    .await
    .unwrap();
    repo.update_network(NetworkSettings::default(), None)
        .await
        .unwrap();
    repo.update_collection_variables(
        COL_DEFAULT,
        vec![KeyValue::enabled("token", "collection")],
        None,
    )
    .await
    .unwrap();
    let view = repo.open().await.unwrap();
    let definition = repo.load_request(&RequestId(request_id)).await.unwrap();
    let loaded_example = repo
        .load_example(&RequestId(saved.id.0.clone()), &example.id)
        .await
        .unwrap();
    (view, definition, loaded_example, example.id)
}

#[tokio::test]
async fn v1_workspace_is_read_only_compatible_and_bytes_are_unchanged() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let (v1_view, v1_definition, v1_example, example_id) = build_v1_workspace(&root).await;
    let before = snapshot(&root);

    let workspace = V2Workspace::open(&root).unwrap();
    assert_eq!(workspace.format_version(), 1);
    assert!(workspace.is_read_only());
    assert_eq!(workspace.view(), &v1_view);
    let mapped = workspace.load_request(v1_definition.id.0.as_str()).unwrap();
    assert_eq!(mapped, migrate_request_v1_to_v2(&v1_definition));
    let mapped_example = workspace
        .load_example(v1_definition.id.0.as_str(), &example_id)
        .unwrap();
    assert_eq!(mapped_example, migrate_saved_example_v1_to_v2(&v1_example));
    assert_eq!(mapped_example.response, v1_example.response);
    assert!(snapshot(&root) == before);

    let read_only = workspace.ensure_writable().unwrap_err();
    assert_eq!(read_only.code, "WORKSPACE_READ_ONLY");
    assert!(!read_only.retryable);
    assert_eq!(
        read_only.message,
        "Workspace formatVersion 1 is read-only; migrate to formatVersion 2 before writing"
    );
    let skeleton = workspace.save_request_skeleton(&mapped).unwrap_err();
    assert_eq!(skeleton.code, "WORKSPACE_READ_ONLY");
    assert!(snapshot(&root) == before);
}

#[tokio::test]
async fn v1_legacy_request_ids_workspace_loads_read_only_without_creating_state() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("legacy");
    let request_id = "req-cccccccccccccccccccccccccccccccc";
    write_file(
        &root,
        "apix.yaml",
        "formatVersion: 1\nid: ws-legacy\nname: Legacy Workspace\ncollections:\n  - col-default\n",
    );
    write_file(
        &root,
        "collections/col-default/collection.yaml",
        &format!(
            "formatVersion: 1\nid: col-default\nname: Default\nrequestIds:\n  - {request_id}\n"
        ),
    );
    write_file(
        &root,
        &format!("collections/col-default/requests/{request_id}.yaml"),
        &format!(
            "formatVersion: 1\nid: {request_id}\nrevision: rev-legacy\nmethod: get\nurl: http://127.0.0.1:8787/ok\nquery: []\nheaders: []\nbodyKind: none\nbody: ''\npreRequestScript: null\npostResponseScript: null\ntimeoutMs: 30000\n"
        ),
    );
    let before = snapshot(&root);
    let workspace = V2Workspace::open(&root).unwrap();
    assert_eq!(workspace.format_version(), 1);
    assert!(workspace.is_read_only());
    assert!(!root.join(".apix").exists());
    assert_eq!(workspace.view().workspace_id, "ws-legacy");
    assert_eq!(
        workspace.view().collections[0].request_ids,
        vec![request_id]
    );
    let request = workspace.load_request(request_id).unwrap();
    assert_eq!(request.id.0, request_id);
    assert_eq!(request.revision, "rev-legacy");
    assert_eq!(request.http_extension().unwrap().method, "GET");
    assert_eq!(
        request.http_extension().unwrap().url,
        "http://127.0.0.1:8787/ok"
    );
    assert!(workspace.ensure_writable().is_err());
    assert!(snapshot(&root) == before);
}

fn sample_v2_request(id: &str, name: &str) -> RequestDefinitionV2 {
    RequestDefinitionV2 {
        id: RequestId(id.into()),
        revision: REV_A.into(),
        name: Some(name.into()),
        description: Some("v2 request".into()),
        metadata: MetadataV2 {
            tags: vec!["v2".into()],
            source: Some(ImportSource::new(
                ImportFormat::Openapi,
                "openapi:GET /items",
            )),
            operation_key: Some("GET /items".into()),
            created_at: None,
            updated_at: None,
            updated_by: Some(UpdatedByV2::Import),
        },
        content: RequestContentV2 {
            protocol: ProtocolType::Http,
            auth: Some(apix_core::domain::AuthEnvelopeV2 {
                mode: Some(AuthMode::Config),
                reference: Some(V2_AUTH_ID.into()),
            }),
            variables: vec![KeyValue::enabled("base", "http://example.test")],
            scripts: ScriptsV2 {
                pre_request: Some("pre".into()),
                post_response: None,
            },
            execution: ExecutionV2 {
                timeout_ms: 5000,
                network: Some(RequestNetwork {
                    follow_redirects: Some(false),
                    max_redirects: Some(3),
                    ..RequestNetwork::default()
                }),
            },
            extension: ProtocolExtensionV2::Http(HttpExtensionV2 {
                method: "GET".into(),
                url: "{{base}}/items/{id}".into(),
                query: vec![KeyValue::enabled("limit", "10")],
                headers: vec![KeyValue::enabled("Accept", "application/json")],
                body_kind: BodyKind::None,
                body: String::new(),
                form_fields: vec![],
                path_params: vec![KeyValue::enabled("id", "42")],
                multipart_fields: vec![],
                body_file_name: None,
                graphql_variables: String::new(),
                graphql_operation_name: None,
            }),
        },
    }
}

fn sample_v2_collection() -> apix_core::domain::CollectionV2 {
    apix_core::domain::CollectionV2 {
        id: V2_COL_ID.into(),
        name: "V2 Collection".into(),
        revision: REV_B.into(),
        auth_mode: AuthMode::None,
        auth_ref: None,
        nodes: vec![CollectionNode::Folder {
            id: V2_FOLDER_ID.into(),
            name: "Folder".into(),
            auth_mode: AuthMode::Inherit,
            auth_ref: None,
            children: vec![
                CollectionNode::Request {
                    request_id: V2_REQUEST_A.into(),
                },
                CollectionNode::Request {
                    request_id: V2_REQUEST_B.into(),
                },
            ],
        }],
    }
}

fn build_v2_workspace(root: &Path) -> (RequestDefinitionV2, SavedExampleV2) {
    let request_a = sample_v2_request(V2_REQUEST_A, "Request A");
    let mut request_b = sample_v2_request(V2_REQUEST_B, "Request B");
    request_b.revision = REV_B.into();
    request_b.content.auth = None;
    let example = SavedExampleV2 {
        id: V2_EXAMPLE_ID.into(),
        request_id: V2_REQUEST_A.into(),
        revision: REV_A.into(),
        order: 1,
        name: "Example".into(),
        request: request_a.content.clone(),
        response: Some(SavedExampleResponse {
            status: 200,
            headers: vec![SavedResponseHeader {
                key: "Content-Type".into(),
                value: "application/json".into(),
            }],
            body: "{\"ok\":true}".into(),
            body_truncated: false,
            body_invalid_utf8: false,
            body_bytes: 11,
            duration_ms: Some(5),
        }),
    };
    write_file(
        root,
        "apix.yaml",
        &format!(
            "formatVersion: 2\nid: ws-99999999999999999999999999999999\nname: V2 Workspace\ncollections:\n  - {V2_COL_ID}\nenvironments:\n  - {V2_ENV_ID}\nactiveEnvironment: {V2_ENV_ID}\nauthConfigs:\n  - {V2_AUTH_ID}\n"
        ),
    );
    write_file(
        root,
        "collections/V2_COL/collection.yaml",
        &serialize_collection_file_v2(&sample_v2_collection()).unwrap(),
    );
    fs::rename(
        root.join("collections/V2_COL"),
        root.join(format!("collections/{V2_COL_ID}")),
    )
    .unwrap();
    write_file(
        root,
        &format!("collections/{V2_COL_ID}/requests/{V2_REQUEST_A}.yaml"),
        &serialize_request_file_v2(&request_a).unwrap(),
    );
    write_file(
        root,
        &format!("collections/{V2_COL_ID}/requests/{V2_REQUEST_B}.yaml"),
        &serialize_request_file_v2(&request_b).unwrap(),
    );
    write_file(
        root,
        &format!("collections/{V2_COL_ID}/requests/{V2_REQUEST_A}/examples/{V2_EXAMPLE_ID}.yaml"),
        &serialize_saved_example_file_v2(&example).unwrap(),
    );
    let env_id = EnvironmentId(V2_ENV_ID.into());
    let environment = Environment {
        id: env_id.clone(),
        name: "Staging".into(),
        revision: REV_A.into(),
        variables: vec![
            EnvironmentVariable::plain("host", "staging.local", true),
            EnvironmentVariable::secret(
                "api_token",
                build_secret_ref(&env_id, "api_token").unwrap(),
                true,
            ),
        ],
    };
    write_file(
        root,
        &format!("environments/{V2_ENV_ID}.yaml"),
        &serialize_environment_file_v2(&environment).unwrap(),
    );
    let auth_id = AuthId(V2_AUTH_ID.into());
    let config = AuthConfig {
        id: auth_id.clone(),
        name: "Bearer".into(),
        revision: REV_A.into(),
        params: AuthParams::Bearer {
            token_secret_ref: auth_secret_ref(&auth_id, AuthType::Bearer),
        },
    };
    write_file(
        root,
        &format!("authConfigs/{V2_AUTH_ID}.yaml"),
        &serialize_auth_config_file_v2(&config).unwrap(),
    );
    let globals = PlainVariableScope {
        variables: vec![KeyValue::enabled("base", "http://example.test")],
        revision: Some(REV_A.into()),
    };
    write_file(
        root,
        "globals.yaml",
        &serialize_globals_file_v2(&globals).unwrap(),
    );
    let collection_vars = PlainVariableScope {
        variables: vec![KeyValue::enabled("token", "value")],
        revision: Some(REV_B.into()),
    };
    write_file(
        root,
        &format!("collections/{V2_COL_ID}/variables.yaml"),
        &serialize_collection_variables_file_v2(V2_COL_ID, &collection_vars).unwrap(),
    );
    let network = NetworkScope {
        settings: NetworkSettings::default(),
        revision: Some(REV_A.into()),
    };
    write_file(
        root,
        "network.yaml",
        &serialize_network_file_v2(&network).unwrap(),
    );
    (request_a, example)
}

#[test]
fn v2_workspace_opens_loads_and_maps_v1_created_content() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("v2");
    let (request_a, example) = build_v2_workspace(&root);
    let before = snapshot(&root);

    let workspace = V2Workspace::open(&root).unwrap();
    assert_eq!(workspace.format_version(), 2);
    assert!(!workspace.is_read_only());
    assert!(workspace.ensure_writable().is_ok());
    let view = workspace.view();
    assert_eq!(view.format_version, 2);
    assert_eq!(view.workspace_id, "ws-99999999999999999999999999999999");
    assert_eq!(view.collections.len(), 1);
    assert_eq!(
        view.collections[0].request_ids,
        vec![V2_REQUEST_A, V2_REQUEST_B]
    );
    assert_eq!(view.requests.len(), 2);
    assert_eq!(view.requests[0].id.0, V2_REQUEST_A);
    assert_eq!(view.requests[0].name.as_deref(), Some("Request A"));
    assert_eq!(view.requests[0].method, "GET");
    assert_eq!(view.requests[0].url, "{{base}}/items/{id}");
    assert_eq!(view.requests[0].revision, REV_A);
    assert_eq!(workspace.load_request(V2_REQUEST_A).unwrap(), request_a);
    assert_eq!(
        workspace.load_example(V2_REQUEST_A, V2_EXAMPLE_ID).unwrap(),
        example
    );
    assert!(snapshot(&root) == before);
}

#[test]
fn v2_loader_rejects_invalid_versions_corrupt_files_and_missing_references() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("v2");
    let _ = build_v2_workspace(&root);
    let before = snapshot(&root);

    let invalid_version = TempDir::new().unwrap();
    write_file(
        invalid_version.path(),
        "apix.yaml",
        "formatVersion: 3\nid: ws-x\nname: X\ncollections: []\n",
    );
    assert_eq!(
        V2Workspace::open(invalid_version.path()).unwrap_err().code,
        "UNSUPPORTED_FORMAT"
    );

    let wrong_request_version = TempDir::new().unwrap();
    let request_path = root.join(format!(
        "collections/{V2_COL_ID}/requests/{V2_REQUEST_A}.yaml"
    ));
    let request_yaml = fs::read_to_string(&request_path).unwrap();
    let copy = wrong_request_version.path().join("v2");
    copy_dir(&root, &copy);
    fs::write(
        copy.join(format!(
            "collections/{V2_COL_ID}/requests/{V2_REQUEST_A}.yaml"
        )),
        request_yaml.replacen("formatVersion: 2", "formatVersion: 1", 1),
    )
    .unwrap();
    assert_eq!(
        V2Workspace::open(&copy).unwrap_err().code,
        "UNSUPPORTED_FORMAT"
    );

    let unknown_field = TempDir::new().unwrap();
    let copy = unknown_field.path().join("v2");
    copy_dir(&root, &copy);
    fs::write(
        copy.join(format!(
            "collections/{V2_COL_ID}/requests/{V2_REQUEST_A}.yaml"
        )),
        format!("{}extra: true\n", request_yaml),
    )
    .unwrap();
    assert_eq!(V2Workspace::open(&copy).unwrap_err().code, "STORAGE_ERROR");

    let mismatch = TempDir::new().unwrap();
    let copy = mismatch.path().join("v2");
    copy_dir(&root, &copy);
    fs::write(
        copy.join(format!(
            "collections/{V2_COL_ID}/requests/{V2_REQUEST_A}.yaml"
        )),
        request_yaml.replacen("protocol: http", "protocol: websocket", 1),
    )
    .unwrap();
    let error = V2Workspace::open(&copy).unwrap_err();
    assert_eq!(error.code, "STORAGE_ERROR");
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "protocol"));

    let legacy_collection = TempDir::new().unwrap();
    let copy = legacy_collection.path().join("v2");
    copy_dir(&root, &copy);
    fs::write(
        copy.join(format!("collections/{V2_COL_ID}/collection.yaml")),
        format!(
            "formatVersion: 2\nid: {V2_COL_ID}\nname: V2 Collection\nrequestIds:\n  - {V2_REQUEST_A}\n"
        ),
    )
    .unwrap();
    assert_eq!(V2Workspace::open(&copy).unwrap_err().code, "STORAGE_ERROR");

    let example_metadata = TempDir::new().unwrap();
    let copy = example_metadata.path().join("v2");
    copy_dir(&root, &copy);
    let example_path = copy.join(format!(
        "collections/{V2_COL_ID}/requests/{V2_REQUEST_A}/examples/{V2_EXAMPLE_ID}.yaml"
    ));
    let example_yaml = fs::read_to_string(&example_path).unwrap();
    fs::write(
        &example_path,
        example_yaml.replacen("request:\n", "request:\n  metadata: {}\n", 1),
    )
    .unwrap();
    assert_eq!(V2Workspace::open(&copy).unwrap_err().code, "STORAGE_ERROR");

    let missing_request = TempDir::new().unwrap();
    let copy = missing_request.path().join("v2");
    copy_dir(&root, &copy);
    fs::remove_file(copy.join(format!(
        "collections/{V2_COL_ID}/requests/{V2_REQUEST_B}.yaml"
    )))
    .unwrap();
    assert_eq!(V2Workspace::open(&copy).unwrap_err().code, "STORAGE_ERROR");

    let bad_secret = TempDir::new().unwrap();
    let copy = bad_secret.path().join("v2");
    copy_dir(&root, &copy);
    let env_path = copy.join(format!("environments/{V2_ENV_ID}.yaml"));
    let env_yaml = fs::read_to_string(&env_path).unwrap();
    fs::write(
        &env_path,
        env_yaml.replace(
            "valueKind: secret\n",
            "valueKind: secret\n    value: leaked\n",
        ),
    )
    .unwrap();
    assert_eq!(V2Workspace::open(&copy).unwrap_err().code, "STORAGE_ERROR");

    assert!(snapshot(&root) == before);
}

fn copy_dir(source: &Path, target: &Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let destination = target.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&path, &destination);
        } else {
            fs::copy(path, destination).unwrap();
        }
    }
}

#[test]
fn v1_request_mapping_serialization_does_not_fabricate_v2_fields() {
    let source = RequestDefinition {
        id: RequestId("req-dddddddddddddddddddddddddddddddd".into()),
        revision: REV_A.into(),
        name: None,
        method: "get".into(),
        url: "http://127.0.0.1:8787/ok".into(),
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
        variables: vec![],
        hooks: RequestHooks::default(),
        timeout_ms: 30000,
        auth_mode: None,
        auth_ref: None,
        network: None,
        import_source: None,
    };
    let mapped = migrate_request_v1_to_v2(&source);
    let yaml = serialize_request_file_v2(&mapped).unwrap();
    assert!(yaml.contains("formatVersion: 2"));
    assert!(yaml.contains("protocol: http"));
    assert!(yaml.contains("kind: http"));
    assert!(yaml.contains("method: GET"));
    assert!(yaml.contains("timeoutMs: 30000"));
    for fabricated in [
        "description:",
        "metadata:",
        "tags:",
        "source:",
        "operationKey:",
        "createdAt:",
        "updatedAt:",
        "updatedBy:",
        "auth:",
        "scripts:",
        "name:",
    ] {
        assert!(
            !yaml.contains(fabricated),
            "unexpected {fabricated} in {yaml}"
        );
    }
    assert_eq!(parse_request_file_v2(&yaml).unwrap(), mapped);
}

#[test]
fn v1_collection_mapping_integrates_with_public_file_serializers() {
    let v1_collection = apix_core::domain::Collection::new(
        V2_COL_ID.into(),
        "V2 Collection".into(),
        Some(REV_B.into()),
        sample_v2_collection().nodes,
    );
    let mapped = migrate_collection_v1_to_v2(&v1_collection, REV_A).unwrap();
    let yaml = serialize_collection_file_v2(&mapped).unwrap();
    assert!(yaml.contains("formatVersion: 2"));
    assert!(yaml.contains(&format!("id: {V2_COL_ID}")));
    assert!(yaml.contains("kind: folder"));
    assert!(yaml.contains("kind: request"));

    let legacy = apix_core::domain::Collection::new(
        COL_DEFAULT.into(),
        "Default".into(),
        None,
        vec![CollectionNode::Request {
            request_id: V2_REQUEST_A.into(),
        }],
    );
    let upgraded = migrate_collection_v1_to_v2(&legacy, REV_A).unwrap();
    assert_eq!(upgraded.revision, REV_A);
    assert_eq!(
        upgraded.nodes,
        vec![CollectionNode::Request {
            request_id: V2_REQUEST_A.into()
        }]
    );

    let globals = PlainVariableScope {
        variables: vec![KeyValue::enabled("a", "b")],
        revision: Some(REV_A.into()),
    };
    let raw = serialize_globals_file_v2(&globals).unwrap();
    assert!(parse_globals_file_v2(&raw).is_ok());
    let raw = serialize_collection_variables_file_v2(V2_COL_ID, &globals).unwrap();
    assert!(parse_collection_variables_file_v2(&raw, V2_COL_ID).is_ok());
    let network = NetworkScope {
        settings: NetworkSettings::default(),
        revision: Some(REV_A.into()),
    };
    assert!(parse_network_file_v2(&serialize_network_file_v2(&network).unwrap()).is_ok());
}
