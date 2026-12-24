use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use apix_adapters::compose_with_keychain;
use apix_adapters::keychain::MemoryKeychain;
use apix_core::application::Application;
use apix_core::domain::{
    error_codes, AppError, BodyKind, EnvironmentDraft, EnvironmentVariable,
    EnvironmentVariableKind, ExecutionEvent, ExecutionEventKind, KeyValue, RequestDraft,
    RequestHooks, SavedExampleDraft, SavedExampleRequest,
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

async fn start_test_server() -> String {
    let (addr, _handle) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
    format!("http://{addr}")
}

fn draft(method: &str, url: &str) -> RequestDraft {
    RequestDraft {
        id: None,
        name: None,
        method: method.to_owned(),
        url: url.to_owned(),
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

async fn app_at(root: PathBuf, keychain: Arc<MemoryKeychain>) -> Application {
    compose_with_keychain(root, keychain).unwrap()
}

async fn execute_capture(
    app: &Application,
    request: RequestDraft,
    collection_id: Option<String>,
    temporary_variables: Vec<KeyValue>,
) -> Result<String, AppError> {
    let (sender, mut receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(ChannelSink { sender });
    let _execution_id = app
        .request_execute_with_params(request, collection_id, None, temporary_variables, sink)
        .await?;
    let mut preview = String::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), receiver.recv())
            .await
            .expect("timed out waiting for execution event")
            .expect("event channel closed");
        match event.kind {
            ExecutionEventKind::Preview { text, .. } => preview.push_str(&text),
            ExecutionEventKind::Completed { .. } => return Ok(preview),
            ExecutionEventKind::Failed { error, .. } => panic!("execution failed: {error:?}"),
            ExecutionEventKind::Cancelled { .. } => panic!("execution cancelled"),
            _ => {}
        }
    }
}

fn text(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[tokio::test]
async fn scope_files_are_lazy_strict_isolated_revisioned_and_cleaned_up() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = app_at(root.clone(), keychain.clone()).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = view.requests[0].id.as_str().to_owned();
    let apix_path = root.join("apix.yaml");
    let collection_path = root
        .join("collections")
        .join("col-default")
        .join("collection.yaml");
    let request_path = root
        .join("collections")
        .join("col-default")
        .join("requests")
        .join(format!("{request_id}.yaml"));
    let globals_path = root.join("globals.yaml");
    let collection_vars_path = root
        .join("collections")
        .join("col-default")
        .join("variables.yaml");
    let apix_before = fs::read(&apix_path).unwrap();
    let collection_before = fs::read(&collection_path).unwrap();
    let request_before = fs::read(&request_path).unwrap();
    assert!(!globals_path.exists());
    assert!(!collection_vars_path.exists());

    // Missing files read as empty/null revision and create nothing.
    let empty_globals = app.globals_load().await.unwrap();
    assert!(empty_globals.variables.is_empty());
    assert_eq!(empty_globals.revision, None);
    let empty_collection = app.collection_variables_load("col-default").await.unwrap();
    assert!(empty_collection.variables.is_empty());
    assert_eq!(empty_collection.revision, None);
    let loaded_request = app.request_load(&request_id).await.unwrap();
    assert!(loaded_request.variables.is_empty());
    assert!(!globals_path.exists());
    assert!(!collection_vars_path.exists());
    assert_eq!(fs::read(&apix_path).unwrap(), apix_before);
    assert_eq!(fs::read(&collection_path).unwrap(), collection_before);
    assert_eq!(fs::read(&request_path).unwrap(), request_before);

    // First Globals save creates only globals.yaml with formatVersion 1 and a canonical revision.
    let global_rows = vec![
        KeyValue::enabled("base", "https://api.example.test"),
        KeyValue {
            key: "disabled bad key".into(),
            value: "preserved".into(),
            enabled: false,
        },
        KeyValue::enabled("dup", "first"),
        KeyValue::enabled("dup", "second"),
        KeyValue {
            key: "empty".into(),
            value: String::new(),
            enabled: true,
        },
    ];
    let saved_globals = app.globals_update(global_rows.clone(), None).await.unwrap();
    assert_eq!(saved_globals.variables, global_rows);
    let first_globals_rev = saved_globals.revision.clone().unwrap();
    assert!(first_globals_rev.starts_with("rev-") && first_globals_rev.len() == 36);
    let globals_raw = text(&globals_path);
    assert!(globals_raw.contains("formatVersion: 1"));
    assert!(globals_raw.contains(&format!("revision: {first_globals_rev}")));
    assert_eq!(app.globals_load().await.unwrap(), saved_globals);
    assert_eq!(fs::read(&apix_path).unwrap(), apix_before);
    assert_eq!(fs::read(&collection_path).unwrap(), collection_before);
    assert_eq!(fs::read(&request_path).unwrap(), request_before);

    let updated_globals = app
        .globals_update(
            vec![KeyValue::enabled("base", "https://two.test")],
            Some(first_globals_rev.clone()),
        )
        .await
        .unwrap();
    let second_globals_rev = updated_globals.revision.clone().unwrap();
    assert_ne!(second_globals_rev, first_globals_rev);
    let conflict = app
        .globals_update(vec![], Some(first_globals_rev))
        .await
        .unwrap_err();
    assert_eq!(conflict.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        conflict.details.get("currentRevision").map(String::as_str),
        Some(second_globals_rev.as_str())
    );
    let conflict_null = app.globals_update(vec![], None).await.unwrap_err();
    assert_eq!(conflict_null.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        conflict_null
            .details
            .get("currentRevision")
            .map(String::as_str),
        Some(second_globals_rev.as_str())
    );

    // Collection variables are independently revisioned and never rewrite collection.yaml.
    let collection_rows = vec![
        KeyValue::enabled("base", "https://collection.example.test"),
        KeyValue {
            key: "bad key disabled".into(),
            value: "".into(),
            enabled: false,
        },
    ];
    let saved_collection = app
        .collection_variables_update("col-default", collection_rows.clone(), None)
        .await
        .unwrap();
    assert_eq!(saved_collection.variables, collection_rows);
    let first_collection_rev = saved_collection.revision.clone().unwrap();
    assert!(first_collection_rev.starts_with("rev-") && first_collection_rev.len() == 36);
    let collection_raw = text(&collection_vars_path);
    assert!(collection_raw.contains("formatVersion: 1"));
    assert!(collection_raw.contains("collectionId: col-default"));
    assert!(collection_raw.contains(&format!("revision: {first_collection_rev}")));
    assert_eq!(fs::read(&collection_path).unwrap(), collection_before);
    assert_eq!(fs::read(&request_path).unwrap(), request_before);
    assert_eq!(fs::read(&apix_path).unwrap(), apix_before);
    assert_eq!(
        app.collection_variables_load("col-default").await.unwrap(),
        saved_collection
    );
    let second_collection = app
        .collection_variables_update(
            "col-default",
            vec![KeyValue::enabled(
                "base",
                "https://collection2.example.test",
            )],
            Some(first_collection_rev.clone()),
        )
        .await
        .unwrap();
    let second_collection_rev = second_collection.revision.clone().unwrap();
    let collection_conflict = app
        .collection_variables_update("col-default", vec![], Some(first_collection_rev))
        .await
        .unwrap_err();
    assert_eq!(collection_conflict.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        collection_conflict
            .details
            .get("currentRevision")
            .map(String::as_str),
        Some(second_collection_rev.as_str())
    );
    let collection_conflict_null = app
        .collection_variables_update("col-default", vec![], None)
        .await
        .unwrap_err();
    assert_eq!(collection_conflict_null.code, error_codes::SAVE_CONFLICT);
    assert_eq!(fs::read(&collection_path).unwrap(), collection_before);
    let missing_collection = app
        .collection_variables_load("col-missing")
        .await
        .unwrap_err();
    assert_eq!(missing_collection.code, error_codes::INVALID_INPUT);
    let missing_collection_update = app
        .collection_variables_update("col-missing", vec![], None)
        .await
        .unwrap_err();
    assert_eq!(missing_collection_update.code, error_codes::INVALID_INPUT);

    // Request variables persist inside the request YAML; empty arrays are omitted.
    let mut request = draft("GET", &loaded_request.url);
    request.id = Some(loaded_request.id.clone());
    request.base_revision = Some(loaded_request.revision.clone());
    request.variables = vec![
        KeyValue::enabled("req_base", "https://request.example.test"),
        KeyValue {
            key: "disabled request key".into(),
            value: "preserved".into(),
            enabled: false,
        },
        KeyValue::enabled("dup", "first"),
        KeyValue::enabled("dup", "second"),
    ];
    let saved_request = app.request_save(request.clone()).await.unwrap();
    assert_eq!(saved_request.variables, request.variables);
    let request_raw = text(&request_path);
    assert!(request_raw.contains("formatVersion: 1"));
    assert!(request_raw.contains("variables:"));
    let reloaded = app.request_load(&request_id).await.unwrap();
    assert_eq!(reloaded.variables, request.variables);
    let mut cleared = request.clone();
    cleared.base_revision = Some(saved_request.revision.clone());
    cleared.variables = vec![];
    let cleared_saved = app.request_save(cleared).await.unwrap();
    assert!(cleared_saved.variables.is_empty());
    assert!(!text(&request_path).contains("\nvariables:"));

    // Saved examples carry the Request variables snapshot and roundtrip.
    let mut example_request = request.clone();
    example_request.id = None;
    example_request.base_revision = None;
    let example_snapshot = SavedExampleRequest::from_request_draft(&example_request);
    let example = app
        .example_save_with_temporary(
            SavedExampleDraft {
                id: None,
                request_id: request_id.clone(),
                name: "With request variables".into(),
                request: example_snapshot,
                response: None,
                base_revision: None,
            },
            vec![],
        )
        .await
        .unwrap();
    assert_eq!(example.request.variables, request.variables);
    let reloaded_example = app.example_load(&request_id, &example.id).await.unwrap();
    assert_eq!(reloaded_example.request.variables, request.variables);
    let example_path = root
        .join("collections")
        .join("col-default")
        .join("requests")
        .join(&request_id)
        .join("examples")
        .join(format!("{}.yaml", example.id));
    assert!(text(&example_path).contains("variables:"));

    // Deleting a collection removes its variables.yaml with the collection directory.
    let after_create = app.collection_create("TempVarCol".into()).await.unwrap();
    let temp_collection_id = after_create
        .collections
        .iter()
        .find(|collection| collection.name == "TempVarCol")
        .unwrap()
        .id
        .clone();
    app.collection_variables_update(&temp_collection_id, vec![KeyValue::enabled("x", "1")], None)
        .await
        .unwrap();
    let temp_vars_path = root
        .join("collections")
        .join(&temp_collection_id)
        .join("variables.yaml");
    assert!(temp_vars_path.exists());
    app.collection_delete(&temp_collection_id).await.unwrap();
    assert!(!temp_vars_path.exists());
    assert!(!root.join("collections").join(&temp_collection_id).exists());

    // Stale atomic temp files for new scope files are cleaned; unrelated files survive.
    let hex = "0123456789abcdef0123456789abcdef";
    let stale_globals = root.join(format!(".globals.yaml.{hex}.tmp"));
    let stale_vars = root
        .join("collections")
        .join("col-default")
        .join(format!(".variables.yaml.{hex}.tmp"));
    let stale_apix = root.join(format!(".apix.yaml.{hex}.tmp"));
    let keep_notes = root.join("notes.tmp");
    let keep_hidden = root.join(".hidden.tmp");
    let keep_upper = root.join(format!(".upper.{}.tmp", hex.to_uppercase()));
    for path in [
        &stale_globals,
        &stale_vars,
        &stale_apix,
        &keep_notes,
        &keep_hidden,
        &keep_upper,
    ] {
        fs::write(path, b"temp or user file").unwrap();
    }
    app.globals_update(
        vec![KeyValue::enabled("base", "https://three.test")],
        Some(second_globals_rev),
    )
    .await
    .unwrap();
    assert!(!stale_globals.exists());
    assert!(!stale_vars.exists());
    assert!(!stale_apix.exists());
    assert!(keep_notes.exists());
    assert!(keep_hidden.exists());
    assert!(keep_upper.exists());
}

#[tokio::test]
async fn scope_files_reject_corrupt_unknown_and_mismatched_content() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(root.clone(), Arc::new(MemoryKeychain::new())).await;
    app.workspace_open().await.unwrap();
    let globals_path = root.join("globals.yaml");
    let collection_vars_path = root
        .join("collections")
        .join("col-default")
        .join("variables.yaml");

    for (label, raw) in [
        (
            "malformed",
            "formatVersion: [unterminated\nrevision: rev-0123456789abcdef0123456789abcdef\nvariables: []\n",
        ),
        (
            "unknown field",
            "formatVersion: 1\nrevision: rev-0123456789abcdef0123456789abcdef\nvariables: []\nextra: true\n",
        ),
        (
            "unsupported version",
            "formatVersion: 2\nrevision: rev-0123456789abcdef0123456789abcdef\nvariables: []\n",
        ),
        (
            "bad revision",
            "formatVersion: 1\nrevision: rev-1\nvariables: []\n",
        ),
        (
            "bad enabled key",
            "formatVersion: 1\nrevision: rev-0123456789abcdef0123456789abcdef\nvariables:\n  - key: bad-name\n    value: x\n    enabled: true\n",
        ),
    ] {
        fs::write(&globals_path, raw.as_bytes()).unwrap();
        let error = app.globals_load().await.unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR, "{label}");
        assert!(!error.message.contains('\\'));
        assert!(!format!("{error:?}").contains("bad-name"), "{label}");
    }
    fs::remove_file(&globals_path).unwrap();

    for (label, raw) in [
        (
            "mismatched collection",
            "formatVersion: 1\ncollectionId: col-0123456789abcdef0123456789abcdef\nrevision: rev-0123456789abcdef0123456789abcdef\nvariables: []\n",
        ),
        (
            "unknown field",
            "formatVersion: 1\ncollectionId: col-default\nrevision: rev-0123456789abcdef0123456789abcdef\nvariables: []\nunknown: 1\n",
        ),
        (
            "bad enabled key",
            "formatVersion: 1\ncollectionId: col-default\nrevision: rev-0123456789abcdef0123456789abcdef\nvariables:\n  - key: $guid\n    value: x\n    enabled: true\n",
        ),
    ] {
        fs::write(&collection_vars_path, raw.as_bytes()).unwrap();
        let error = app
            .collection_variables_load("col-default")
            .await
            .unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR, "{label}");
        assert!(!error.message.contains("col-default"));
        assert!(!format!("{error:?}").contains("$guid"), "{label}");
    }
}

#[tokio::test]
async fn loopback_execution_uses_five_scopes_temp_only_for_one_call_and_dynamic_values() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = app_at(root.clone(), keychain.clone()).await;
    app.workspace_open().await.unwrap();

    // Environment: plain layer + secret api_token.
    let environment_list = app.environment_list().await.unwrap();
    let env = &environment_list.environments[0];
    let environment_id = env.id.clone();
    let updated_env = app
        .environment_update(EnvironmentDraft {
            id: environment_id.clone(),
            name: env.name.clone(),
            variables: vec![
                EnvironmentVariable::plain("layer", "environment", true),
                EnvironmentVariable {
                    key: "api_token".into(),
                    enabled: true,
                    value_kind: EnvironmentVariableKind::Secret,
                    value: None,
                    secret_ref: None,
                },
            ],
            base_revision: Some(env.revision.clone()),
        })
        .await
        .unwrap();
    let env_revision = updated_env
        .environments
        .iter()
        .find(|item| item.id == env.id)
        .unwrap()
        .revision
        .clone();
    app.environment_set_secret(&environment_id, "api_token", "s3cr3t-token")
        .await
        .unwrap();

    // Globals / Collection / Request scope files.
    app.globals_update(
        vec![
            KeyValue::enabled("layer", "global"),
            KeyValue::enabled("only_global", "from-global"),
        ],
        None,
    )
    .await
    .unwrap();
    let saved_collection = app
        .collection_variables_update(
            "col-default",
            vec![
                KeyValue::enabled("layer", "collection"),
                KeyValue::enabled("only_col", "from-collection"),
            ],
            None,
        )
        .await
        .unwrap();
    let url = format!(
        "{base}/variables-echo?layer={{{{layer}}}}&only_req={{{{only_req}}}}&only_col={{{{only_col}}}}&only_global={{{{only_global}}}}&token={{{{api_token}}}}"
    );
    let mut request = draft("POST", &url);
    request.headers = vec![KeyValue::enabled("X-Layer", "{{layer}}")];
    request.body_kind = BodyKind::Raw;
    request.body = "layer={{layer}}".into();
    request.variables = vec![
        KeyValue::enabled("layer", "request"),
        KeyValue::enabled("only_req", "from-request"),
    ];
    let saved_request = app.request_save(request.clone()).await.unwrap();
    let mut exec_request = request.clone();
    exec_request.id = Some(saved_request.id.clone());
    exec_request.base_revision = Some(saved_request.revision.clone());

    // Temporary > Environment > Request > Collection > Global, with secret read when referenced.
    let temporary = vec![KeyValue::enabled("layer", "temporary")];
    let first = execute_capture(&app, exec_request.clone(), None, temporary.clone())
        .await
        .unwrap();
    assert!(first.contains("layer=temporary"), "{first}");
    assert!(first.contains("only_req=from-request"), "{first}");
    assert!(first.contains("only_col=from-collection"), "{first}");
    assert!(first.contains("only_global=from-global"), "{first}");
    assert!(first.contains("token=s3cr3t-token"), "{first}");
    assert!(first.contains("[\"x-layer\",\"temporary\"]"), "{first}");
    assert!(first.contains("layer=temporary"), "{first}");

    // Temporary only affects the current call: the next call falls back to Environment.
    let second = execute_capture(&app, exec_request.clone(), None, vec![])
        .await
        .unwrap();
    assert!(second.contains("layer=environment"), "{second}");
    assert!(second.contains("token=s3cr3t-token"), "{second}");

    // A shadowing Temporary secret means the keychain must not be read.
    keychain.set_unavailable(true);
    let shadowed = execute_capture(
        &app,
        exec_request.clone(),
        None,
        vec![
            KeyValue::enabled("layer", "temporary"),
            KeyValue::enabled("api_token", "temp-token"),
        ],
    )
    .await
    .unwrap();
    assert!(shadowed.contains("layer=temporary"), "{shadowed}");
    assert!(shadowed.contains("token=temp-token"), "{shadowed}");
    keychain.set_unavailable(false);

    // History digests never echo secret or Temporary values.
    let history = app.history_list(None, Some(10)).await.unwrap();
    assert!(history.items.len() >= 3);
    for item in &history.items {
        let serialized = format!("{item:?}");
        assert!(!serialized.contains("s3cr3t-token"), "{serialized}");
        assert!(!serialized.contains("temp-token"), "{serialized}");
        assert!(!item.request.url.contains("temporary"), "{serialized}");
    }

    // Remove Environment.layer -> Request shadowing Collection/Global.
    let current_env = app
        .environment_list()
        .await
        .unwrap()
        .environments
        .into_iter()
        .find(|item| item.id == env.id)
        .unwrap();
    let after_env_update = app
        .environment_update(EnvironmentDraft {
            id: environment_id.clone(),
            name: current_env.name.clone(),
            variables: vec![EnvironmentVariable {
                key: "api_token".into(),
                enabled: true,
                value_kind: EnvironmentVariableKind::Secret,
                value: None,
                secret_ref: None,
            }],
            base_revision: Some(env_revision),
        })
        .await
        .unwrap();
    let _ = after_env_update;
    let third = execute_capture(&app, exec_request.clone(), None, vec![])
        .await
        .unwrap();
    assert!(third.contains("layer=request"), "{third}");

    // Remove Request.layer -> Collection.
    let mut no_layer_request = exec_request.clone();
    no_layer_request.variables = vec![KeyValue::enabled("only_req", "from-request")];
    no_layer_request.base_revision = Some(saved_request.revision.clone());
    let saved_no_layer = app.request_save(no_layer_request.clone()).await.unwrap();
    no_layer_request.base_revision = Some(saved_no_layer.revision.clone());
    let fourth = execute_capture(&app, no_layer_request.clone(), None, vec![])
        .await
        .unwrap();
    assert!(fourth.contains("layer=collection"), "{fourth}");

    // Remove Collection.layer -> Global.
    let updated_collection = app
        .collection_variables_update(
            "col-default",
            vec![KeyValue::enabled("only_col", "from-collection")],
            saved_collection.revision.clone(),
        )
        .await
        .unwrap();
    let fifth = execute_capture(&app, no_layer_request.clone(), None, vec![])
        .await
        .unwrap();
    assert!(fifth.contains("layer=global"), "{fifth}");

    // Remove Global.layer -> VARIABLE_UNRESOLVED with field path, no request, no history row.
    app.globals_update(
        vec![KeyValue::enabled("only_global", "from-global")],
        app.globals_load().await.unwrap().revision,
    )
    .await
    .unwrap();
    let _ = updated_collection;
    let history_before = app.history_list(None, Some(10)).await.unwrap().items.len();
    let error = execute_capture(&app, no_layer_request.clone(), None, vec![])
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::VARIABLE_UNRESOLVED);
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "url" && issue.message.contains("layer")));
    let history_after = app.history_list(None, Some(10)).await.unwrap().items.len();
    assert_eq!(history_after, history_before);

    // Dynamic variables resolve consistently across URL/header/body and regenerate per run.
    let dynamic_url = format!(
        "{base}/variables-echo?guid={{{{$guid}}}}&ts={{{{$timestamp}}}}&iso={{{{$isoTimestamp}}}}&int={{{{$randomInt}}}}&alpha={{{{$randomAlphaNumeric}}}}"
    );
    let mut dynamic_request = draft("POST", &dynamic_url);
    dynamic_request.headers = vec![
        KeyValue::enabled("X-Guid", "{{$guid}}"),
        KeyValue::enabled("X-Int", "{{$randomInt}}"),
    ];
    dynamic_request.body_kind = BodyKind::Raw;
    dynamic_request.body = "guid={{$guid}}".into();
    let dynamic_saved = app.request_save(dynamic_request.clone()).await.unwrap();
    dynamic_request.id = Some(dynamic_saved.id.clone());
    dynamic_request.base_revision = Some(dynamic_saved.revision.clone());
    let dyn_first = execute_capture(&app, dynamic_request.clone(), None, vec![])
        .await
        .unwrap();
    let dyn_second = execute_capture(&app, dynamic_request.clone(), None, vec![])
        .await
        .unwrap();
    let json_first: serde_json::Value = serde_json::from_str(&dyn_first).unwrap();
    let json_second: serde_json::Value = serde_json::from_str(&dyn_second).unwrap();
    let query_first = json_first["query"].as_str().unwrap();
    let guid_first = query_first
        .split('&')
        .find_map(|pair| pair.strip_prefix("guid="))
        .unwrap();
    assert_eq!(guid_first.len(), 36);
    assert_eq!(guid_first.as_bytes()[14], b'4');
    assert!(matches!(
        guid_first.as_bytes()[19],
        b'8' | b'9' | b'a' | b'b'
    ));
    let header_guid = json_first["headers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|pair| pair[0].as_str().unwrap().eq_ignore_ascii_case("x-guid"))
        .unwrap()[1]
        .as_str()
        .unwrap();
    assert_eq!(header_guid, guid_first);
    assert_eq!(
        json_first["body"].as_str().unwrap(),
        format!("guid={guid_first}")
    );
    let query_second = json_second["query"].as_str().unwrap();
    let guid_second = query_second
        .split('&')
        .find_map(|pair| pair.strip_prefix("guid="))
        .unwrap();
    assert_ne!(guid_first, guid_second);
    for field in ["ts=", "int="] {
        let value = query_first
            .split('&')
            .find_map(|pair| pair.strip_prefix(field))
            .unwrap();
        assert!(value.bytes().all(|b| b.is_ascii_digit()), "{field} {value}");
    }
    let int_value = query_first
        .split('&')
        .find_map(|pair| pair.strip_prefix("int="))
        .unwrap();
    assert!(int_value.parse::<u32>().unwrap() <= 1000);
    let iso_value = query_first
        .split('&')
        .find_map(|pair| pair.strip_prefix("iso="))
        .unwrap();
    assert!(iso_value.ends_with('Z'));
    assert_eq!(iso_value.len(), 20);
    let alpha_value = query_first
        .split('&')
        .find_map(|pair| pair.strip_prefix("alpha="))
        .unwrap();
    assert_eq!(alpha_value.len(), 1);
    assert!(alpha_value.chars().next().unwrap().is_ascii_alphanumeric());

    // Unknown dynamic token is blocked and sends no request/history.
    let mut unknown_dynamic = draft("GET", &format!("{base}/variables-echo?x={{{{$foo}}}}"));
    let unknown_err = execute_capture(&app, unknown_dynamic.clone(), None, vec![])
        .await
        .unwrap_err();
    assert_eq!(unknown_err.code, error_codes::VARIABLE_UNRESOLVED);
    assert_eq!(unknown_err.field_errors[0].field, "url");
    assert_eq!(
        unknown_err.field_errors[0].message,
        "Unresolved variable: $foo"
    );
    let save_err = app.request_save(unknown_dynamic.clone()).await.unwrap_err();
    assert_eq!(save_err.code, error_codes::VARIABLE_UNRESOLVED);
    unknown_dynamic.url = format!("{base}/variables-echo?x={{{{$guid}}}}");
    // Unquoted dynamic values still follow normal content validation.
    unknown_dynamic.body_kind = BodyKind::Json;
    unknown_dynamic.body = "{\"n\": {{$randomInt}}, \"id\": \"{{$guid}}\"}".into();
    let dynamic_saved = app.request_save(unknown_dynamic.clone()).await.unwrap();
    let example = app
        .example_save_with_temporary(
            SavedExampleDraft {
                id: None,
                request_id: dynamic_saved.id.0.clone(),
                name: "Dynamic valid".into(),
                request: SavedExampleRequest::from_request_draft(&unknown_dynamic),
                response: None,
                base_revision: None,
            },
            vec![],
        )
        .await
        .unwrap();
    assert!(example.request.variables.is_empty());
}

#[tokio::test]
async fn temporary_variables_validate_save_and_are_never_persisted() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(root.clone(), Arc::new(MemoryKeychain::new())).await;
    app.workspace_open().await.unwrap();
    let url = format!("{base}/variables-echo?temp={{{{temp_only}}}}");
    let mut request = draft("GET", &url);
    let temporary = vec![KeyValue::enabled("temp_only", "only-this-call")];
    let saved = app
        .request_save_with_placement_and_temporary(request.clone(), None, temporary.clone())
        .await
        .unwrap();
    assert!(saved.url.contains("{{temp_only}}"));
    let request_path = root
        .join("collections")
        .join("col-default")
        .join("requests")
        .join(format!("{}.yaml", saved.id.0));
    let raw = text(&request_path);
    assert!(!raw.contains("only-this-call"));
    assert!(!raw.contains("temporaryVariables"));
    assert!(raw.contains("{{temp_only}}"));
    request.id = Some(saved.id.clone());
    request.base_revision = Some(saved.revision.clone());
    let missing = execute_capture(&app, request.clone(), None, vec![])
        .await
        .unwrap_err();
    assert_eq!(missing.code, error_codes::VARIABLE_UNRESOLVED);
    let response = execute_capture(&app, request.clone(), None, temporary.clone())
        .await
        .unwrap();
    assert!(response.contains("temp=only-this-call"), "{response}");
    let history = app.history_list(None, Some(10)).await.unwrap();
    let serialized = format!("{:?}", history.items);
    assert!(!serialized.contains("only-this-call"), "{serialized}");

    // Invalid enabled Temporary keys are rejected; disabled rows are kept out of resolution.
    let invalid = app
        .request_save_with_placement_and_temporary(
            request.clone(),
            None,
            vec![KeyValue::enabled("$bad", "x")],
        )
        .await
        .unwrap_err();
    assert_eq!(invalid.code, error_codes::INVALID_INPUT);
    assert_eq!(invalid.field_errors[0].field, "temporaryVariables[0].key");
    let disabled = vec![KeyValue {
        key: "bad key".into(),
        value: "ignored".into(),
        enabled: false,
    }];
    // A disabled row does not resolve the URL template.
    let still_missing = execute_capture(&app, request.clone(), None, disabled)
        .await
        .unwrap_err();
    assert_eq!(still_missing.code, error_codes::VARIABLE_UNRESOLVED);
}
