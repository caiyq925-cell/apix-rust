//! V0.1-010 authentication inheritance, header conflicts, Example roundtrip and JWT execution.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use apix_adapters::compose_with_keychain;
use apix_adapters::keychain::MemoryKeychain;
use apix_core::application::Application;
use apix_core::domain::{
    error_codes, ApiKeyLocation, AuthConfigCreate, AuthConfigSpec, AuthId, AuthMode, AuthType,
    BodyKind, ExecutionEvent, ExecutionEventKind, JwtBearerConfig, KeyValue, RequestDraft,
    RequestHooks, RequestPlacement, SavedExampleDraft, SavedExampleRequest, TreeAuthUpdate,
};
use apix_core::ports::EventSink;
use tempfile::TempDir;
use tokio::sync::mpsc;

struct ChannelSink {
    sender: mpsc::UnboundedSender<ExecutionEvent>,
}

impl EventSink for ChannelSink {
    fn emit(&self, event: ExecutionEvent) {
        let _ = self.sender.send(event);
    }
}

struct ExecResult {
    http_status: Option<u16>,
    body: String,
    error_code: Option<String>,
}

fn draft(url: &str) -> RequestDraft {
    RequestDraft {
        id: None,
        name: None,
        method: "GET".into(),
        url: url.into(),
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
        timeout_ms: 5_000,
        base_revision: None,
        auth_mode: None,
        auth_ref: None,
        network: None,
    }
}

fn draft_from_definition(definition: &apix_core::domain::RequestDefinition) -> RequestDraft {
    RequestDraft {
        id: Some(definition.id.clone()),
        name: definition.name.clone(),
        method: definition.method.clone(),
        url: definition.url.clone(),
        query: definition.query.clone(),
        headers: definition.headers.clone(),
        body_kind: definition.body_kind,
        body: definition.body.clone(),
        form_fields: definition.form_fields.clone(),
        path_params: definition.path_params.clone(),
        multipart_fields: definition.multipart_fields.clone(),
        body_file_name: definition.body_file_name.clone(),
        graphql_variables: definition.graphql_variables.clone(),
        graphql_operation_name: definition.graphql_operation_name.clone(),
        variables: definition.variables.clone(),
        hooks: definition.hooks.clone(),
        timeout_ms: definition.timeout_ms,
        base_revision: Some(definition.revision.clone()),
        auth_mode: definition.auth_mode,
        auth_ref: definition.auth_ref.clone(),
        network: definition.network.clone(),
    }
}

async fn collect_execution(mut receiver: mpsc::UnboundedReceiver<ExecutionEvent>) -> ExecResult {
    let mut body = String::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(12), receiver.recv())
            .await
            .expect("timed out")
            .expect("closed");
        match event.kind {
            ExecutionEventKind::Preview { text, .. } => body.push_str(&text),
            ExecutionEventKind::Completed { status_code, .. } => {
                return ExecResult {
                    http_status: Some(status_code),
                    body,
                    error_code: None,
                }
            }
            ExecutionEventKind::Failed { error, .. } => {
                return ExecResult {
                    http_status: None,
                    body,
                    error_code: Some(error.code),
                }
            }
            ExecutionEventKind::Cancelled { .. } => {
                return ExecResult {
                    http_status: None,
                    body,
                    error_code: Some(error_codes::CANCELLED.into()),
                }
            }
            _ => {}
        }
    }
}

async fn execute(app: &Application, request: RequestDraft) -> ExecResult {
    let (sender, receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(ChannelSink { sender });
    if let Err(error) = app.request_execute(request, sink).await {
        return ExecResult {
            http_status: None,
            body: String::new(),
            error_code: Some(error.code),
        };
    }
    collect_execution(receiver).await
}

async fn execute_with_context(
    app: &Application,
    request: RequestDraft,
    collection_id: Option<String>,
    parent_folder_id: Option<String>,
) -> ExecResult {
    let (sender, receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(ChannelSink { sender });
    if let Err(error) = app
        .request_execute_with_params(request, collection_id, parent_folder_id, Vec::new(), sink)
        .await
    {
        return ExecResult {
            http_status: None,
            body: String::new(),
            error_code: Some(error.code),
        };
    }
    collect_execution(receiver).await
}

async fn create_auth(
    app: &Application,
    name: &str,
    spec: AuthConfigSpec,
    secret: Option<&str>,
) -> String {
    let list = app
        .auth_create(AuthConfigCreate {
            name: name.into(),
            spec,
        })
        .await
        .unwrap();
    let id = list
        .auth_configs
        .iter()
        .find(|view| view.config.name == name)
        .unwrap()
        .config
        .id
        .0
        .clone();
    if let Some(secret) = secret {
        app.auth_set_secret(&AuthId(id.clone()), secret)
            .await
            .unwrap();
    }
    id
}

fn bearer_spec() -> AuthConfigSpec {
    AuthConfigSpec {
        auth_type: AuthType::Bearer,
        username: None,
        api_key_name: None,
        api_key_location: None,
        oauth2: None,
        jwt_bearer: None,
    }
}

fn api_key_header_spec(name: &str) -> AuthConfigSpec {
    AuthConfigSpec {
        auth_type: AuthType::ApiKey,
        username: None,
        api_key_name: Some(name.into()),
        api_key_location: Some(ApiKeyLocation::Header),
        oauth2: None,
        jwt_bearer: None,
    }
}

fn jwt_spec() -> AuthConfigSpec {
    AuthConfigSpec {
        auth_type: AuthType::JwtBearer,
        username: None,
        api_key_name: None,
        api_key_location: None,
        oauth2: None,
        jwt_bearer: Some(JwtBearerConfig {
            algorithm: "HS256".into(),
            key_id: Some("kid-1".into()),
            issuer: Some("issuer-a".into()),
            subject: Some("subject-b".into()),
            audience: Some("apix-smoke".into()),
            ttl_seconds: 300,
            claims: BTreeMap::from([("role".into(), serde_json::Value::String("tester".into()))]),
        }),
    }
}

fn collection_revision(view: &apix_core::domain::WorkspaceView, id: &str) -> Option<String> {
    view.collections
        .iter()
        .find(|collection| collection.id == id)
        .and_then(|collection| collection.revision.clone())
}

fn folder_id(view: &apix_core::domain::WorkspaceView, collection_id: &str, name: &str) -> String {
    fn find(nodes: &[apix_core::domain::CollectionNode], name: &str) -> Option<String> {
        for node in nodes {
            if let apix_core::domain::CollectionNode::Folder {
                id,
                name: current,
                children,
                ..
            } = node
            {
                if current == name {
                    return Some(id.clone());
                }
                if let Some(found) = find(children, name) {
                    return Some(found);
                }
            }
        }
        None
    }
    let collection = view
        .collections
        .iter()
        .find(|collection| collection.id == collection_id)
        .unwrap();
    find(&collection.nodes, name).unwrap()
}

fn header_value_from_echo(body: &str, name: &str) -> Option<String> {
    let parsed: serde_json::Value = serde_json::from_str(body).ok()?;
    let headers = parsed.get("headers")?.as_array()?;
    headers.iter().find_map(|entry| {
        let pair = entry.as_array()?;
        let key = pair.first()?.as_str()?;
        if key.eq_ignore_ascii_case(name) {
            pair.get(1)?.as_str().map(str::to_owned)
        } else {
            None
        }
    })
}

async fn set_tree_auth(
    app: &Application,
    collection_id: &str,
    node_kind: &str,
    node_id: Option<String>,
    mode: AuthMode,
    auth_ref: Option<String>,
) {
    let current = app.workspace_open().await.unwrap();
    let base_revision = collection_revision(&current, collection_id);
    app.tree_auth_update(TreeAuthUpdate {
        collection_id: collection_id.to_owned(),
        node_kind: node_kind.to_owned(),
        node_id,
        auth_mode: mode,
        auth_ref,
        base_revision,
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn inheritance_matrix_save_example_conflicts_and_missing_refs_work_end_to_end() {
    let (addr, _handle) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{addr}");
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = compose_with_keychain(root.clone(), keychain).unwrap();
    let view = app.workspace_open().await.unwrap();
    let collection_id = view.collections[0].id.clone();
    let collection_auth =
        create_auth(&app, "Collection", bearer_spec(), Some("collection-token")).await;
    let folder_auth = create_auth(&app, "Folder", bearer_spec(), Some("folder-token")).await;
    let inner_auth = create_auth(&app, "Inner", bearer_spec(), Some("inner-token")).await;
    let request_auth = create_auth(&app, "Request", bearer_spec(), Some("request-token")).await;

    let view = app
        .tree_auth_update(TreeAuthUpdate {
            collection_id: collection_id.clone(),
            node_kind: "collection".into(),
            node_id: None,
            auth_mode: AuthMode::Config,
            auth_ref: Some(collection_auth.clone()),
            base_revision: collection_revision(&view, &collection_id),
        })
        .await
        .unwrap();
    let view = app
        .folder_create(
            &collection_id,
            None,
            "Outer".into(),
            collection_revision(&view, &collection_id),
        )
        .await
        .unwrap();
    let outer = folder_id(&view, &collection_id, "Outer");
    let view = app
        .folder_create(
            &collection_id,
            Some(outer.clone()),
            "Inner".into(),
            collection_revision(&view, &collection_id),
        )
        .await
        .unwrap();
    let inner = folder_id(&view, &collection_id, "Inner");

    // Seed legacy request (no authMode/authRef) executes with no Authorization even under
    // collection authentication.
    let legacy_definition = app
        .request_load(view.requests[0].id.as_str())
        .await
        .unwrap();
    let mut legacy = draft_from_definition(&legacy_definition);
    legacy.url = format!("{base}/builder-echo");
    let result = execute(&app, legacy.clone()).await;
    assert_eq!(result.http_status, Some(200));
    assert_eq!(header_value_from_echo(&result.body, "authorization"), None);

    // New request inside Inner inherits collection -> folder -> inner.
    let save_view = app.workspace_open().await.unwrap();
    let placed = app
        .request_save_with_placement(
            RequestDraft {
                url: format!("{base}/builder-echo"),
                auth_mode: Some(AuthMode::Inherit),
                ..draft("")
            },
            Some(RequestPlacement {
                collection_id: collection_id.clone(),
                parent_folder_id: Some(inner.clone()),
                index: None,
                base_revision: collection_revision(&save_view, &collection_id),
            }),
        )
        .await
        .unwrap();
    let inherit_id = placed.id.clone();
    let loaded = app.request_load(inherit_id.as_str()).await.unwrap();
    assert_eq!(loaded.auth_mode, Some(AuthMode::Inherit));
    let mut inherit_draft = draft_from_definition(&loaded);
    let result = execute(&app, inherit_draft.clone()).await;
    assert_eq!(result.http_status, Some(200));
    assert_eq!(
        header_value_from_echo(&result.body, "authorization").as_deref(),
        Some("Bearer collection-token")
    );

    // Inner folder config overrides collection.
    let view = app.workspace_open().await.unwrap();
    app.tree_auth_update(TreeAuthUpdate {
        collection_id: collection_id.clone(),
        node_kind: "folder".into(),
        node_id: Some(inner.clone()),
        auth_mode: AuthMode::Config,
        auth_ref: Some(inner_auth.clone()),
        base_revision: collection_revision(&view, &collection_id),
    })
    .await
    .unwrap();
    let result = execute(&app, inherit_draft.clone()).await;
    assert_eq!(
        header_value_from_echo(&result.body, "authorization").as_deref(),
        Some("Bearer inner-token")
    );

    // Outer config is used when inner inherits (inner -> inherit).
    let view = app.workspace_open().await.unwrap();
    app.tree_auth_update(TreeAuthUpdate {
        collection_id: collection_id.clone(),
        node_kind: "folder".into(),
        node_id: Some(inner.clone()),
        auth_mode: AuthMode::Inherit,
        auth_ref: None,
        base_revision: collection_revision(&view, &collection_id),
    })
    .await
    .unwrap();
    let view = app.workspace_open().await.unwrap();
    app.tree_auth_update(TreeAuthUpdate {
        collection_id: collection_id.clone(),
        node_kind: "folder".into(),
        node_id: Some(outer.clone()),
        auth_mode: AuthMode::Config,
        auth_ref: Some(folder_auth.clone()),
        base_revision: collection_revision(&view, &collection_id),
    })
    .await
    .unwrap();
    let result = execute(&app, inherit_draft.clone()).await;
    assert_eq!(
        header_value_from_echo(&result.body, "authorization").as_deref(),
        Some("Bearer folder-token")
    );

    // Folder none stops inheritance.
    let view = app.workspace_open().await.unwrap();
    app.tree_auth_update(TreeAuthUpdate {
        collection_id: collection_id.clone(),
        node_kind: "folder".into(),
        node_id: Some(outer.clone()),
        auth_mode: AuthMode::None,
        auth_ref: None,
        base_revision: collection_revision(&view, &collection_id),
    })
    .await
    .unwrap();
    let result = execute(&app, inherit_draft.clone()).await;
    assert_eq!(header_value_from_echo(&result.body, "authorization"), None);

    // Request config overrides folder/collection none.
    inherit_draft.auth_mode = Some(AuthMode::Config);
    inherit_draft.auth_ref = Some(request_auth.clone());
    let saved = app.request_save(inherit_draft.clone()).await.unwrap();
    assert_eq!(saved.auth_mode, Some(AuthMode::Config));
    assert_eq!(saved.auth_ref.as_deref(), Some(request_auth.as_str()));
    inherit_draft.base_revision = Some(saved.revision.clone());
    let result = execute(&app, inherit_draft.clone()).await;
    assert_eq!(
        header_value_from_echo(&result.body, "authorization").as_deref(),
        Some("Bearer request-token")
    );

    // Request none stops inheritance.
    inherit_draft.auth_mode = Some(AuthMode::None);
    inherit_draft.auth_ref = None;
    let saved = app.request_save(inherit_draft.clone()).await.unwrap();
    inherit_draft.base_revision = Some(saved.revision);
    let result = execute(&app, inherit_draft.clone()).await;
    assert_eq!(header_value_from_echo(&result.body, "authorization"), None);

    // Header conflict (case-insensitive) with inherited auth blocks save, Example save and execute.
    let view = app.workspace_open().await.unwrap();
    let mut conflict_draft = draft(&format!("{base}/builder-echo"));
    conflict_draft.auth_mode = Some(AuthMode::Inherit);
    conflict_draft.headers = vec![KeyValue::enabled("authorization", "manual")];
    let error = app
        .request_save_with_placement(
            conflict_draft.clone(),
            Some(RequestPlacement {
                collection_id: collection_id.clone(),
                parent_folder_id: None,
                index: None,
                base_revision: collection_revision(&view, &collection_id),
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert_eq!(error.field_errors[0].field, "headers[0].value");
    assert_eq!(error.message, "Request validation failed");
    let error = app.request_save(conflict_draft.clone()).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    let result = execute(&app, conflict_draft).await;
    assert_eq!(
        result.error_code.as_deref(),
        Some(error_codes::INVALID_INPUT)
    );

    // Disabled conflicting row is allowed and exactly one Authorization is injected.
    let mut disabled_conflict = draft(&format!("{base}/builder-echo"));
    disabled_conflict.auth_mode = Some(AuthMode::Config);
    disabled_conflict.auth_ref = Some(collection_auth.clone());
    disabled_conflict.headers = vec![KeyValue {
        key: "Authorization".into(),
        value: "disabled".into(),
        enabled: false,
    }];
    let result = execute(&app, disabled_conflict).await;
    assert_eq!(result.http_status, Some(200));
    assert_eq!(
        header_value_from_echo(&result.body, "authorization").as_deref(),
        Some("Bearer collection-token")
    );

    // Re-enable folder auth so the inherited Example resolves a configured Authorization header.
    let view = app.workspace_open().await.unwrap();
    app.tree_auth_update(TreeAuthUpdate {
        collection_id: collection_id.clone(),
        node_kind: "folder".into(),
        node_id: Some(outer.clone()),
        auth_mode: AuthMode::Config,
        auth_ref: Some(collection_auth.clone()),
        base_revision: collection_revision(&view, &collection_id),
    })
    .await
    .unwrap();

    // Example snapshot keeps original authMode/authRef; conflict checks use effective auth.
    let example_request_draft = RequestDraft {
        id: None,
        name: None,
        method: "GET".into(),
        url: format!("{base}/builder-echo"),
        auth_mode: Some(AuthMode::Inherit),
        ..draft("")
    };
    let example = app
        .example_save(SavedExampleDraft {
            id: None,
            request_id: inherit_id.as_str().to_owned(),
            name: "Inherited".into(),
            request: SavedExampleRequest::from_request_draft(&example_request_draft),
            response: None,
            base_revision: None,
        })
        .await
        .unwrap();
    assert_eq!(example.request.auth_mode, Some(AuthMode::Inherit));
    assert_eq!(example.request.auth_ref, None);
    let loaded_example = app
        .example_load(inherit_id.as_str(), &example.id)
        .await
        .unwrap();
    assert_eq!(loaded_example.request.auth_mode, Some(AuthMode::Inherit));
    let mut conflict_example = example_request_draft.clone();
    conflict_example.headers = vec![KeyValue::enabled("Authorization", "manual")];
    // Inner/outer are none, collection config still applies to inherit chain.
    let error = app
        .example_save(SavedExampleDraft {
            id: None,
            request_id: inherit_id.as_str().to_owned(),
            name: "Conflict".into(),
            request: SavedExampleRequest::from_request_draft(&conflict_example),
            response: None,
            base_revision: None,
        })
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert_eq!(error.error_field(), "headers[0].value");

    // Missing config referenced by collection returns AUTH_NOT_FOUND on save/execute; legacy
    // request without authMode remains unaffected.
    app.auth_delete(&AuthId(collection_auth.clone()))
        .await
        .unwrap();
    let mut missing = draft(&format!("{base}/builder-echo"));
    missing.auth_mode = Some(AuthMode::Inherit);
    let error = app
        .request_save_with_placement(
            missing.clone(),
            Some(RequestPlacement {
                collection_id: collection_id.clone(),
                parent_folder_id: None,
                index: None,
                base_revision: collection_revision(
                    &app.workspace_open().await.unwrap(),
                    &collection_id,
                ),
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::AUTH_NOT_FOUND);
    let result = execute(&app, missing).await;
    assert_eq!(
        result.error_code.as_deref(),
        Some(error_codes::AUTH_NOT_FOUND)
    );
    let view = app.workspace_open().await.unwrap();
    let legacy_loaded = app
        .request_load(view.requests[0].id.as_str())
        .await
        .unwrap();
    let mut legacy_draft = draft_from_definition(&legacy_loaded);
    legacy_draft.url = format!("{base}/builder-echo");
    let result = execute(&app, legacy_draft).await;
    assert_eq!(result.http_status, Some(200));
}

trait ErrorFieldExt {
    fn error_field(&self) -> String;
}

impl ErrorFieldExt for apix_core::domain::AppError {
    fn error_field(&self) -> String {
        self.field_errors
            .first()
            .map(|issue| issue.field.clone())
            .unwrap_or_default()
    }
}

#[tokio::test]
async fn jwt_bearer_execution_signs_hs256_verifies_and_keeps_key_and_token_secret() {
    let (addr, _handle) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{addr}");
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = compose_with_keychain(root.clone(), keychain.clone()).unwrap();
    app.workspace_open().await.unwrap();

    // Invalid configuration shapes are rejected as INVALID_INPUT.
    let mut bad = jwt_spec();
    bad.jwt_bearer.as_mut().unwrap().algorithm = "RS256".into();
    let error = app
        .auth_create(AuthConfigCreate {
            name: "Bad".into(),
            spec: bad,
        })
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    let mut reserved = jwt_spec();
    reserved
        .jwt_bearer
        .as_mut()
        .unwrap()
        .claims
        .insert("exp".into(), serde_json::Value::from(1));
    let error = app
        .auth_create(AuthConfigCreate {
            name: "Reserved".into(),
            spec: reserved,
        })
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    let mut zero_ttl = jwt_spec();
    zero_ttl.jwt_bearer.as_mut().unwrap().ttl_seconds = 0;
    assert_eq!(
        app.auth_create(AuthConfigCreate {
            name: "Zero".into(),
            spec: zero_ttl,
        })
        .await
        .unwrap_err()
        .code,
        error_codes::INVALID_INPUT
    );

    let id = create_auth(&app, "JWT API", jwt_spec(), None).await;
    // Saving a request only validates config/reference/header conflicts, not key presence.
    let saved = app
        .request_save(RequestDraft {
            url: format!("{base}/jwt-verify"),
            auth_mode: Some(AuthMode::Config),
            auth_ref: Some(id.clone()),
            ..draft("")
        })
        .await
        .unwrap();
    assert_eq!(saved.auth_ref.as_deref(), Some(id.as_str()));

    // Missing signing key fails with the fixed SECRET_NOT_FOUND and writes no history.
    let mut request = draft(&format!("{base}/jwt-verify"));
    request.auth_mode = Some(AuthMode::Config);
    request.auth_ref = Some(id.clone());
    let result = execute(&app, request.clone()).await;
    assert_eq!(
        result.error_code.as_deref(),
        Some(error_codes::SECRET_NOT_FOUND)
    );
    assert_eq!(
        app.history_list(None, Some(20)).await.unwrap().items.len(),
        0
    );

    // Keychain unavailable maps to fixed KEYCHAIN_UNAVAILABLE.
    keychain.set_unavailable(true);
    let result = execute(&app, request.clone()).await;
    assert_eq!(
        result.error_code.as_deref(),
        Some(error_codes::KEYCHAIN_UNAVAILABLE)
    );
    keychain.set_unavailable(false);

    app.auth_set_secret(&AuthId(id.clone()), apix_test_server::TEST_JWT_SIGNING_KEY)
        .await
        .unwrap();
    let result = execute(&app, request.clone()).await;
    assert_eq!(result.http_status, Some(200), "{}", result.body);
    let body: serde_json::Value = serde_json::from_str(&result.body).unwrap();
    assert_eq!(body["valid"], true);
    assert_eq!(body["signatureValid"], true);
    assert_eq!(body["alg"], "HS256");
    assert_eq!(body["typ"], "JWT");
    assert_eq!(body["kid"], "kid-1");
    assert_eq!(body["iss"], "issuer-a");
    assert_eq!(body["sub"], "subject-b");
    assert_eq!(body["aud"], "apix-smoke");
    assert_eq!(
        body["exp"].as_i64().unwrap() - body["iat"].as_i64().unwrap(),
        300
    );
    assert_eq!(body["claims"]["role"], "tester");

    // History and workspace files never contain the signing key or generated JWT.
    let history = app.history_list(None, Some(20)).await.unwrap();
    let history_debug = format!("{history:?}");
    assert!(!history_debug.contains(apix_test_server::TEST_JWT_SIGNING_KEY));
    assert!(!history_debug.contains("eyJ"));
    assert_eq!(history.items.len(), 1);
    let mut files = String::new();
    fn visit(path: &std::path::Path, out: &mut String) {
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                visit(&path, out);
            } else if let Ok(bytes) = std::fs::read(&path) {
                out.push_str(&String::from_utf8_lossy(&bytes));
            }
        }
    }
    visit(&root, &mut files);
    assert!(!files.contains(apix_test_server::TEST_JWT_SIGNING_KEY));
    assert!(!files.contains("eyJ"));

    // Header conflict with JWT auth blocks save/execute.
    let mut conflict = request.clone();
    conflict.headers = vec![KeyValue::enabled("Authorization", "manual")];
    let error = app.request_save(conflict.clone()).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert_eq!(error.field_errors[0].field, "headers[0].value");
    let result = execute(&app, conflict).await;
    assert_eq!(
        result.error_code.as_deref(),
        Some(error_codes::INVALID_INPUT)
    );

    // Example save without signing key also succeeds; execution still requires the key.
    let example_request = RequestDraft {
        url: format!("{base}/jwt-verify"),
        auth_mode: Some(AuthMode::Config),
        auth_ref: Some(id.clone()),
        ..draft("")
    };
    let request_id = saved.id.as_str().to_owned();
    let view = app.workspace_open().await.unwrap();
    let _ = view;
    // Saving an Example under the existing request requires an existing request id; the saved
    // request is not placed in the tree, so use the seeded request id for snapshot roundtrip.
    let seeded_id = app.workspace_open().await.unwrap().requests[0]
        .id
        .as_str()
        .to_owned();
    let example = app
        .example_save(SavedExampleDraft {
            id: None,
            request_id: seeded_id,
            name: "JWT example".into(),
            request: SavedExampleRequest::from_request_draft(&example_request),
            response: None,
            base_revision: None,
        })
        .await
        .unwrap();
    assert_eq!(example.request.auth_mode, Some(AuthMode::Config));
    assert_eq!(example.request.auth_ref.as_deref(), Some(id.as_str()));
    let _ = request_id;
}

#[tokio::test]
async fn unsaved_draft_in_folder_uses_folder_context_and_rejects_invalid_placement() {
    let (addr, _handle) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{addr}");
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = compose_with_keychain(root.clone(), keychain).unwrap();
    let view = app.workspace_open().await.unwrap();
    let collection_id = view.collections[0].id.clone();
    let collection_auth =
        create_auth(&app, "Collection", bearer_spec(), Some("collection-token")).await;
    let outer_auth = create_auth(&app, "Outer", bearer_spec(), Some("outer-token")).await;
    let inner_auth = create_auth(&app, "Inner", bearer_spec(), Some("inner-token")).await;
    let api_key_auth = create_auth(
        &app,
        "ApiKey",
        api_key_header_spec("X-Api-Key"),
        Some("api-key-secret"),
    )
    .await;

    let second = app.collection_create("Second".into()).await.unwrap();
    let second_id = second
        .collections
        .iter()
        .find(|collection| collection.name == "Second")
        .unwrap()
        .id
        .clone();
    let second_view = app
        .folder_create(
            &second_id,
            None,
            "Foreign".into(),
            collection_revision(&second, &second_id),
        )
        .await
        .unwrap();
    let foreign_folder = folder_id(&second_view, &second_id, "Foreign");

    let view = app
        .tree_auth_update(TreeAuthUpdate {
            collection_id: collection_id.clone(),
            node_kind: "collection".into(),
            node_id: None,
            auth_mode: AuthMode::Config,
            auth_ref: Some(collection_auth.clone()),
            base_revision: collection_revision(&view, &collection_id),
        })
        .await
        .unwrap();
    let view = app
        .folder_create(
            &collection_id,
            None,
            "Outer".into(),
            collection_revision(&view, &collection_id),
        )
        .await
        .unwrap();
    let outer = folder_id(&view, &collection_id, "Outer");
    let view = app
        .folder_create(
            &collection_id,
            Some(outer.clone()),
            "Inner".into(),
            collection_revision(&view, &collection_id),
        )
        .await
        .unwrap();
    let inner = folder_id(&view, &collection_id, "Inner");
    set_tree_auth(
        &app,
        &collection_id,
        "folder",
        Some(outer.clone()),
        AuthMode::Config,
        Some(outer_auth.clone()),
    )
    .await;
    set_tree_auth(
        &app,
        &collection_id,
        "folder",
        Some(inner.clone()),
        AuthMode::Config,
        Some(inner_auth.clone()),
    )
    .await;

    // 1. Unsaved new draft (id = None) inside Inner inherits the nearest folder config.
    let mut new_draft = draft(&format!("{base}/builder-echo"));
    new_draft.auth_mode = Some(AuthMode::Inherit);
    let result = execute_with_context(
        &app,
        new_draft.clone(),
        Some(collection_id.clone()),
        Some(inner.clone()),
    )
    .await;
    assert_eq!(result.http_status, Some(200), "{}", result.body);
    assert_eq!(
        header_value_from_echo(&result.body, "authorization").as_deref(),
        Some("Bearer inner-token")
    );

    // 2. Folder none blocks collection-root bearer and API key credentials for unsaved drafts.
    set_tree_auth(
        &app,
        &collection_id,
        "folder",
        Some(inner.clone()),
        AuthMode::None,
        None,
    )
    .await;
    let result = execute_with_context(
        &app,
        new_draft.clone(),
        Some(collection_id.clone()),
        Some(inner.clone()),
    )
    .await;
    assert_eq!(result.http_status, Some(200), "{}", result.body);
    assert_eq!(header_value_from_echo(&result.body, "authorization"), None);
    assert_eq!(header_value_from_echo(&result.body, "x-api-key"), None);

    set_tree_auth(
        &app,
        &collection_id,
        "collection",
        None,
        AuthMode::Config,
        Some(api_key_auth.clone()),
    )
    .await;
    let result = execute_with_context(
        &app,
        new_draft.clone(),
        Some(collection_id.clone()),
        Some(inner.clone()),
    )
    .await;
    assert_eq!(result.http_status, Some(200), "{}", result.body);
    assert_eq!(header_value_from_echo(&result.body, "authorization"), None);
    assert_eq!(header_value_from_echo(&result.body, "x-api-key"), None);

    set_tree_auth(
        &app,
        &collection_id,
        "collection",
        None,
        AuthMode::Config,
        Some(collection_auth.clone()),
    )
    .await;

    // 3. Inner inherit falls back to Outer; two inherits fall back to collection root; a draft
    // without folder context also falls back to collection root.
    set_tree_auth(
        &app,
        &collection_id,
        "folder",
        Some(inner.clone()),
        AuthMode::Inherit,
        None,
    )
    .await;
    let result = execute_with_context(
        &app,
        new_draft.clone(),
        Some(collection_id.clone()),
        Some(inner.clone()),
    )
    .await;
    assert_eq!(
        header_value_from_echo(&result.body, "authorization").as_deref(),
        Some("Bearer outer-token")
    );

    set_tree_auth(
        &app,
        &collection_id,
        "folder",
        Some(outer.clone()),
        AuthMode::Inherit,
        None,
    )
    .await;
    let result = execute_with_context(
        &app,
        new_draft.clone(),
        Some(collection_id.clone()),
        Some(inner.clone()),
    )
    .await;
    assert_eq!(
        header_value_from_echo(&result.body, "authorization").as_deref(),
        Some("Bearer collection-token")
    );
    let result =
        execute_with_context(&app, new_draft.clone(), Some(collection_id.clone()), None).await;
    assert_eq!(
        header_value_from_echo(&result.body, "authorization").as_deref(),
        Some("Bearer collection-token")
    );

    // 4. Saved requests keep their persisted tree location even when a caller forges a different
    // parentFolderId (Inner auth must not override the saved request placed in Outer).
    let current = app.workspace_open().await.unwrap();
    app.tree_auth_update(TreeAuthUpdate {
        collection_id: collection_id.clone(),
        node_kind: "folder".into(),
        node_id: Some(outer.clone()),
        auth_mode: AuthMode::Config,
        auth_ref: Some(outer_auth.clone()),
        base_revision: collection_revision(&current, &collection_id),
    })
    .await
    .unwrap();
    let current = app.workspace_open().await.unwrap();
    app.tree_auth_update(TreeAuthUpdate {
        collection_id: collection_id.clone(),
        node_kind: "folder".into(),
        node_id: Some(inner.clone()),
        auth_mode: AuthMode::Config,
        auth_ref: Some(inner_auth.clone()),
        base_revision: collection_revision(&current, &collection_id),
    })
    .await
    .unwrap();
    let placed = app
        .request_save_with_placement(
            RequestDraft {
                url: format!("{base}/builder-echo"),
                auth_mode: Some(AuthMode::Inherit),
                ..draft("")
            },
            Some(RequestPlacement {
                collection_id: collection_id.clone(),
                parent_folder_id: Some(outer.clone()),
                index: None,
                base_revision: collection_revision(
                    &app.workspace_open().await.unwrap(),
                    &collection_id,
                ),
            }),
        )
        .await
        .unwrap();
    let loaded = app.request_load(placed.id.as_str()).await.unwrap();
    let saved_draft = draft_from_definition(&loaded);
    let result = execute_with_context(
        &app,
        saved_draft,
        Some(collection_id.clone()),
        Some(inner.clone()),
    )
    .await;
    assert_eq!(result.http_status, Some(200), "{}", result.body);
    assert_eq!(
        header_value_from_echo(&result.body, "authorization").as_deref(),
        Some("Bearer outer-token")
    );

    // 5. Explicit invalid, missing, request-id or cross-collection parentFolderId fails with a
    // redacted INVALID_INPUT on parentFolderId and sends zero network requests.
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let zero_addr = listener.local_addr().unwrap();
    let mut zero_draft = draft(&format!("http://{zero_addr}/builder-echo"));
    zero_draft.auth_mode = Some(AuthMode::Inherit);
    let invalid_cases = [
        (
            "malformed",
            Some(collection_id.clone()),
            "not-a-folder".to_owned(),
        ),
        (
            "missing",
            Some(collection_id.clone()),
            "fld-ffffffffffffffffffffffffffffffff".to_owned(),
        ),
        (
            "request-id",
            Some(collection_id.clone()),
            "req-ffffffffffffffffffffffffffffffff".to_owned(),
        ),
        (
            "cross-collection",
            Some(collection_id.clone()),
            foreign_folder.clone(),
        ),
        (
            "missing-collection",
            Some("col-ffffffffffffffffffffffffffffffff".to_owned()),
            inner.clone(),
        ),
    ];
    for (label, collection, folder) in invalid_cases {
        let (sender, _receiver) = mpsc::unbounded_channel();
        let sink: Arc<dyn EventSink> = Arc::new(ChannelSink { sender });
        let error = app
            .request_execute_with_params(
                zero_draft.clone(),
                collection,
                Some(folder),
                Vec::new(),
                sink,
            )
            .await
            .unwrap_err();
        assert_eq!(error.code, error_codes::INVALID_INPUT, "case {label}");
        assert_eq!(error.message, "Request validation failed", "case {label}");
        assert_eq!(
            error.field_errors[0].field, "parentFolderId",
            "case {label}"
        );
        assert!(!error.retryable, "case {label}");
    }
    match listener.accept() {
        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
        other => panic!("invalid placement must not open any connection: {other:?}"),
    }
}
