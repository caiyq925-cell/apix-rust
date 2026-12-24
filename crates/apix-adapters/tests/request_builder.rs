use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use apix_adapters::compose_with_keychain;
use apix_adapters::keychain::MemoryKeychain;
use apix_core::application::Application;
use apix_core::domain::{
    error_codes, BodyKind, EnvironmentDraft, EnvironmentId, EnvironmentVariable, ExecutionEvent,
    ExecutionEventKind, KeyValue, MultipartField, MultipartFieldKind, RequestDraft, RequestHooks,
    SavedExampleDraft, SavedExampleRequest,
};
use apix_core::ports::EventSink;
use base64::Engine as _;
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

async fn execute_preview(app: &Application, request: RequestDraft) -> String {
    let (sender, mut receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(ChannelSink { sender });
    let _execution_id = app.request_execute(request, sink).await.unwrap();
    let mut preview = String::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), receiver.recv())
            .await
            .expect("timed out waiting for event")
            .expect("event channel closed");
        match event.kind {
            ExecutionEventKind::Preview { text, .. } => preview.push_str(&text),
            ExecutionEventKind::Completed { .. } => return preview,
            ExecutionEventKind::Failed { error, .. } => {
                panic!("execution failed: {error:?}")
            }
            ExecutionEventKind::Cancelled { .. } => panic!("execution cancelled"),
            _ => {}
        }
    }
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
        hooks: RequestHooks::default(),
        timeout_ms: 5_000,
        base_revision: None,
        auth_mode: None,

        auth_ref: None,
        variables: vec![],
        network: None,
    }
}

fn decode_hex(raw: &str) -> Vec<u8> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.chunks_exact(2) {
        let text = std::str::from_utf8(pair).unwrap();
        out.push(u8::from_str_radix(text, 16).unwrap());
    }
    out
}

fn header_value<'a>(json: &'a serde_json::Value, name: &str) -> Option<&'a str> {
    json["headers"].as_array()?.iter().find_map(|pair| {
        let key = pair.get(0)?.as_str()?;
        if key.eq_ignore_ascii_case(name) {
            pair.get(1)?.as_str()
        } else {
            None
        }
    })
}

async fn app_at(root: &Path) -> Application {
    compose_with_keychain(root.to_path_buf(), Arc::new(MemoryKeychain::default())).unwrap()
}

fn request_path(root: &Path, request_id: &str) -> PathBuf {
    root.join("collections/col-default/requests")
        .join(format!("{request_id}.yaml"))
}

fn example_path(root: &Path, request_id: &str, example_id: &str) -> PathBuf {
    root.join("collections/col-default/requests")
        .join(request_id)
        .join("examples")
        .join(format!("{example_id}.yaml"))
}

#[tokio::test]
async fn legacy_requests_and_examples_read_without_rewriting_and_new_fields_roundtrip() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = view.requests[0].id.0.clone();
    let path = request_path(&root, &request_id);
    let legacy_bytes = fs::read(&path).unwrap();
    let loaded = app.request_load(&request_id).await.unwrap();
    assert!(loaded.path_params.is_empty());
    assert!(loaded.multipart_fields.is_empty());
    assert_eq!(loaded.body_file_name, None);
    assert_eq!(loaded.graphql_variables, "");
    assert_eq!(loaded.graphql_operation_name, None);
    assert_eq!(fs::read(&path).unwrap(), legacy_bytes);
    let legacy_text = String::from_utf8(legacy_bytes).unwrap();
    for key in [
        "pathParams",
        "multipartFields",
        "bodyFileName",
        "graphqlVariables",
        "graphqlOperationName",
    ] {
        assert!(!legacy_text.contains(key), "unexpected legacy key {key}");
    }

    // Saving a legacy request with one new field writes formatVersion 1 and omits empty fields.
    let mut saved_draft = draft("GET", "http://127.0.0.1:8787/ok");
    saved_draft.id = Some(apix_core::domain::RequestId(request_id.clone()));
    saved_draft.base_revision = Some(loaded.revision.clone());
    saved_draft.path_params = vec![KeyValue::enabled("id", "42")];
    let saved = app.request_save(saved_draft).await.unwrap();
    let saved_text = fs::read_to_string(&path).unwrap();
    assert!(saved_text.contains("formatVersion: 1"));
    assert!(saved_text.contains("pathParams:"));
    assert!(saved_text.contains("key: id"));
    assert!(!saved_text.contains("multipartFields:"));
    assert!(!saved_text.contains("bodyFileName:"));
    assert!(!saved_text.contains("graphqlVariables:"));
    assert!(!saved_text.contains("graphqlOperationName:"));
    let reloaded = app.request_load(&request_id).await.unwrap();
    assert_eq!(reloaded.revision, saved.revision);
    assert_eq!(reloaded.path_params, vec![KeyValue::enabled("id", "42")]);

    // Full extension fields survive request save/reload/restart.
    let mut full = draft("POST", "http://127.0.0.1:8787/upload");
    full.id = Some(apix_core::domain::RequestId(request_id.clone()));
    full.base_revision = Some(reloaded.revision.clone());
    full.headers = vec![KeyValue::enabled("Accept", "application/json")];
    full.body_kind = BodyKind::FormData;
    full.path_params = vec![KeyValue::enabled("id", "42")];
    full.multipart_fields = vec![
        MultipartField {
            key: "name".into(),
            kind: MultipartFieldKind::Text,
            value: "apix text".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        },
        MultipartField {
            key: "file".into(),
            kind: MultipartFieldKind::File,
            value: base64::engine::general_purpose::STANDARD.encode(b"hello"),
            file_name: Some("hello.txt".into()),
            content_type: Some("text/plain".into()),
            enabled: true,
        },
    ];
    full.body_file_name = Some("payload.bin".into());
    full.graphql_variables = "{\"id\":1}".into();
    full.graphql_operation_name = Some("Q".into());
    let saved_full = app.request_save(full.clone()).await.unwrap();
    assert_eq!(saved_full.multipart_fields.len(), 2);
    assert_eq!(saved_full.body_file_name.as_deref(), Some("payload.bin"));
    let reopened = app_at(&root).await;
    let loaded_full = reopened.request_load(&request_id).await.unwrap();
    assert_eq!(loaded_full.path_params, full.path_params);
    assert_eq!(loaded_full.multipart_fields, full.multipart_fields);
    assert_eq!(loaded_full.body_file_name.as_deref(), Some("payload.bin"));
    assert_eq!(loaded_full.graphql_variables, "{\"id\":1}");
    assert_eq!(loaded_full.graphql_operation_name.as_deref(), Some("Q"));

    // Example with new fields roundtrips and keeps legacy-empty files clean.
    let snapshot = SavedExampleRequest::from_request_draft(&full);
    let example = app
        .example_save(SavedExampleDraft {
            id: None,
            request_id: request_id.clone(),
            name: "Builder example".into(),
            request: snapshot.clone(),
            response: None,
            base_revision: None,
        })
        .await
        .unwrap();
    let example_text = fs::read_to_string(example_path(&root, &request_id, &example.id)).unwrap();
    assert!(example_text.contains("pathParams:"));
    assert!(example_text.contains("multipartFields:"));
    assert!(example_text.contains("bodyFileName: payload.bin"));
    assert!(example_text.contains("graphqlVariables:"));
    assert!(example_text.contains("graphqlOperationName: Q"));
    let loaded_example = reopened
        .example_load(&request_id, &example.id)
        .await
        .unwrap();
    assert_eq!(loaded_example.request.path_params, snapshot.path_params);
    assert_eq!(
        loaded_example.request.multipart_fields,
        snapshot.multipart_fields
    );
    assert_eq!(
        loaded_example.request.body_file_name.as_deref(),
        Some("payload.bin")
    );
    assert_eq!(loaded_example.request.graphql_variables, "{\"id\":1}");
    assert_eq!(
        loaded_example.request.graphql_operation_name.as_deref(),
        Some("Q")
    );
    let legacy_example = app
        .example_save(SavedExampleDraft {
            id: None,
            request_id: request_id.clone(),
            name: "Legacy shaped".into(),
            request: SavedExampleRequest {
                path_params: vec![],
                multipart_fields: vec![],
                body_file_name: None,
                graphql_variables: String::new(),
                graphql_operation_name: None,
                ..snapshot
            },
            response: None,
            base_revision: None,
        })
        .await
        .unwrap();
    let legacy_example_text =
        fs::read_to_string(example_path(&root, &request_id, &legacy_example.id)).unwrap();
    for key in [
        "pathParams",
        "multipartFields",
        "bodyFileName",
        "graphqlVariables",
        "graphqlOperationName",
    ] {
        assert!(
            !legacy_example_text.contains(key),
            "empty example wrote {key}"
        );
    }
    let loaded_legacy_example = reopened
        .example_load(&request_id, &legacy_example.id)
        .await
        .unwrap();
    assert!(loaded_legacy_example.request.path_params.is_empty());
    assert!(loaded_legacy_example.request.multipart_fields.is_empty());
    assert_eq!(loaded_legacy_example.request.body_file_name, None);
    assert_eq!(loaded_legacy_example.request.graphql_variables, "");
    assert_eq!(loaded_legacy_example.request.graphql_operation_name, None);
}

#[tokio::test]
async fn stored_request_and_example_reject_invalid_extension_fields_and_api_validates_input() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = view.requests[0].id.0.clone();
    let base_path = request_path(&root, &request_id);
    let original = fs::read_to_string(&base_path).unwrap();

    let invalid_files = [
        format!(
            "{original}pathParams:\n  - key: dup\n    value: a\n    enabled: true\n  - key: dup\n    value: b\n    enabled: true\n"
        ),
        original.replace("body: ''", "body: 'not-base64!!'").replace(
            "bodyKind: none",
            "bodyKind: binary\nbodyFileName: ../evil.bin",
        ),
        original.replace(
            "bodyKind: none",
            "bodyKind: formData\nmultipartFields:\n  - key: file\n    kind: file\n    value: 'not-base64!'\n    fileName: ok.txt\n    enabled: true",
        ),
        original.replace("bodyKind: none", "bodyKind: binary\nbodyFileName: CON"),
    ];
    for content in invalid_files {
        fs::write(&base_path, &content).unwrap();
        let error = app.request_load(&request_id).await.unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR, "{content}");
    }
    fs::write(&base_path, &original).unwrap();

    // API save validation rejects invalid new fields with INVALID_INPUT.
    let mut bad = draft("POST", "http://127.0.0.1:8787/ok");
    bad.path_params = vec![KeyValue::enabled("dup", "a"), KeyValue::enabled("dup", "b")];
    let error = app.request_save(bad).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "pathParams[1].key"));

    let mut bad_binary = draft("POST", "http://127.0.0.1:8787/ok");
    bad_binary.body_kind = BodyKind::Binary;
    bad_binary.body = "not-base64!".into();
    bad_binary.body_file_name = Some("../../evil.bin".into());
    let error = app.request_save(bad_binary).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert!(error.field_errors.iter().any(|issue| issue.field == "body"));
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "bodyFileName"));

    let mut bad_graphql = draft("POST", "http://127.0.0.1:8787/ok");
    bad_graphql.body_kind = BodyKind::Graphql;
    bad_graphql.body = "query { ok }".into();
    bad_graphql.graphql_variables = "[1,2]".into();
    let error = app.request_save(bad_graphql).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "graphqlVariables"));

    let mut bad_multipart = draft("POST", "http://127.0.0.1:8787/ok");
    bad_multipart.body_kind = BodyKind::FormData;
    bad_multipart.headers = vec![KeyValue::enabled("Content-Type", "application/json")];
    bad_multipart.multipart_fields = vec![MultipartField {
        key: "file".into(),
        kind: MultipartFieldKind::File,
        value: base64::engine::general_purpose::STANDARD.encode(b"ok"),
        file_name: Some("CON.txt".into()),
        content_type: Some("not a type".into()),
        enabled: true,
    }];
    let error = app.request_save(bad_multipart).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    for field in [
        "headers[0].value",
        "multipartFields[0].fileName",
        "multipartFields[0].contentType",
    ] {
        assert!(
            error.field_errors.iter().any(|issue| issue.field == field),
            "missing {field}: {:?}",
            error.field_errors
        );
    }

    // Manually written example files with invalid or unknown extension fields fail strictly.
    let snapshot =
        SavedExampleRequest::from_request_draft(&draft("GET", "http://127.0.0.1:8787/ok"));
    let example = app
        .example_save(SavedExampleDraft {
            id: None,
            request_id: request_id.clone(),
            name: "Valid".into(),
            request: snapshot,
            response: None,
            base_revision: None,
        })
        .await
        .unwrap();
    let path = example_path(&root, &request_id, &example.id);
    let valid = fs::read_to_string(&path).unwrap();
    let variants = [
        valid.replace(
            "  timeoutMs: 5000",
            "  pathParams:\n  - key: dup\n    value: a\n    enabled: true\n  - key: dup\n    value: b\n    enabled: true\n  timeoutMs: 5000",
        ),
        valid.replace(
            "  timeoutMs: 5000",
            "  pathParams:\n  - key: id\n    value: ok\n    enabled: true\n    unknown: true\n  timeoutMs: 5000",
        ),
        valid.replace(
            "  bodyKind: none",
            "  bodyKind: formData\n  multipartFields:\n  - key: file\n    kind: file\n    value: not-base64\n    fileName: ../evil.txt\n    enabled: true",
        ),
    ];
    for content in variants {
        assert_ne!(content, valid);
        fs::write(&path, &content).unwrap();
        let load_error = app
            .example_load(&request_id, &example.id)
            .await
            .unwrap_err();
        assert_eq!(load_error.code, error_codes::STORAGE_ERROR);
        let list_error = app.example_list(&request_id).await.unwrap_err();
        assert_eq!(list_error.code, error_codes::STORAGE_ERROR);
    }
}

#[tokio::test]
async fn builder_body_kinds_path_headers_and_multipart_are_sent_through_execution() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    app.workspace_open().await.unwrap();
    let base = start_test_server().await;
    // Set an environment variable used by a path value and multipart text value.
    let created = app.environment_create("Builder".into()).await.unwrap();
    let active_id = created.active_environment_id.clone().unwrap();
    let active = created
        .environments
        .iter()
        .find(|environment| environment.id == active_id)
        .unwrap();
    app.environment_update(EnvironmentDraft {
        id: EnvironmentId(active_id.0.clone()),
        name: active.name.clone(),
        variables: vec![
            EnvironmentVariable::plain("id_value", "42", true),
            EnvironmentVariable::plain("field_value", "apix", true),
        ],
        base_revision: Some(active.revision.clone()),
    })
    .await
    .unwrap();

    // Path `:id` and `{slug}` replacement with path-segment encoding + enabled headers.
    let mut path_request = draft(
        "POST",
        &format!("{base}/builder-echo/users/:id/items/{{slug}}?q=1"),
    );
    path_request.path_params = vec![
        KeyValue::enabled("id", "{{id_value}}"),
        KeyValue::enabled("slug", "a/b?c#d 中文"),
    ];
    path_request.headers = vec![
        KeyValue::enabled("X-Enabled", "yes"),
        KeyValue {
            key: "X-Disabled".into(),
            value: "no".into(),
            enabled: false,
        },
    ];
    path_request.body_kind = BodyKind::Raw;
    path_request.body = "text body".into();
    let preview = execute_preview(&app, path_request).await;
    let json: serde_json::Value = serde_json::from_str(&preview).unwrap();
    assert_eq!(json["method"], "POST");
    assert_eq!(
        json["path"],
        "/builder-echo/users/42/items/a%2Fb%3Fc%23d%20%E4%B8%AD%E6%96%87"
    );
    assert_eq!(json["query"], "q=1");
    assert_eq!(header_value(&json, "X-Enabled"), Some("yes"));
    assert!(header_value(&json, "X-Disabled").is_none());
    assert!(header_value(&json, "Content-Type").is_none());
    assert_eq!(decode_hex(json["bodyHex"].as_str().unwrap()), b"text body");

    // XML gets application/xml; charset=utf-8.
    let mut xml = draft("POST", &format!("{base}/builder-echo/xml"));
    xml.body_kind = BodyKind::Xml;
    xml.body = "<root><id>1</id></root>".into();
    let json: serde_json::Value = serde_json::from_str(&execute_preview(&app, xml).await).unwrap();
    assert_eq!(
        header_value(&json, "Content-Type"),
        Some("application/xml; charset=utf-8")
    );
    assert_eq!(
        decode_hex(json["bodyHex"].as_str().unwrap()),
        b"<root><id>1</id></root>"
    );

    // Binary sends decoded raw bytes with application/octet-stream.
    let raw_bytes = vec![0u8, 1, 2, 0xff, b'a', b'p', b'i', b'x'];
    let mut binary = draft("POST", &format!("{base}/builder-echo/binary"));
    binary.method = "PUT".into();
    binary.body_kind = BodyKind::Binary;
    binary.body = base64::engine::general_purpose::STANDARD.encode(&raw_bytes);
    binary.body_file_name = Some("payload.bin".into());
    let json: serde_json::Value =
        serde_json::from_str(&execute_preview(&app, binary).await).unwrap();
    assert_eq!(json["method"], "PUT");
    assert_eq!(
        header_value(&json, "Content-Type"),
        Some("application/octet-stream")
    );
    assert_eq!(decode_hex(json["bodyHex"].as_str().unwrap()), raw_bytes);

    // GraphQL builds the JSON envelope.
    let mut graphql = draft("POST", &format!("{base}/builder-echo/graphql"));
    graphql.body_kind = BodyKind::Graphql;
    graphql.body = "query Q($id: ID!) { user(id: $id) { id } }".into();
    graphql.graphql_variables = "{\"id\":\"{{id_value}}\"}".into();
    graphql.graphql_operation_name = Some("Q".into());
    let json: serde_json::Value =
        serde_json::from_str(&execute_preview(&app, graphql).await).unwrap();
    assert_eq!(
        header_value(&json, "Content-Type"),
        Some("application/json")
    );
    let graphql_body = decode_hex(json["bodyHex"].as_str().unwrap());
    let envelope: serde_json::Value = serde_json::from_slice(&graphql_body).unwrap();
    assert_eq!(
        envelope["query"],
        "query Q($id: ID!) { user(id: $id) { id } }"
    );
    assert_eq!(envelope["variables"]["id"], "42");
    assert_eq!(envelope["operationName"], "Q");

    // Multipart: text + file + duplicate keys + disabled skipped; explicit Content-Type boundary
    // is overridden in the snapshot without mutating the draft.
    let file_bytes = b"hello file bytes\x00\xff";
    let multipart_fields = vec![
        MultipartField {
            key: "name".into(),
            kind: MultipartFieldKind::Text,
            value: "{{field_value}}".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        },
        MultipartField {
            key: "dup".into(),
            kind: MultipartFieldKind::Text,
            value: "one".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        },
        MultipartField {
            key: "dup".into(),
            kind: MultipartFieldKind::Text,
            value: "two".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        },
        MultipartField {
            key: "file".into(),
            kind: MultipartFieldKind::File,
            value: base64::engine::general_purpose::STANDARD.encode(file_bytes),
            file_name: Some("hello.txt".into()),
            content_type: Some("text/plain".into()),
            enabled: true,
        },
        MultipartField {
            key: "disabled".into(),
            kind: MultipartFieldKind::Text,
            value: "skip me".into(),
            file_name: None,
            content_type: None,
            enabled: false,
        },
    ];
    let mut multipart = draft("POST", &format!("{base}/builder-echo/multipart"));
    multipart.body_kind = BodyKind::FormData;
    multipart.headers = vec![KeyValue::enabled(
        "Content-Type",
        "multipart/form-data; boundary=user-boundary",
    )];
    multipart.multipart_fields = multipart_fields.clone();
    let draft_before = multipart.clone();
    let json: serde_json::Value =
        serde_json::from_str(&execute_preview(&app, multipart).await).unwrap();
    let content_type = header_value(&json, "Content-Type").unwrap();
    assert!(content_type.starts_with("multipart/form-data; boundary=----apix-"));
    assert!(!content_type.contains("user-boundary"));
    let body = decode_hex(json["bodyHex"].as_str().unwrap());
    let body_text = String::from_utf8_lossy(&body);
    assert!(body_text.contains("Content-Disposition: form-data; name=\"name\""));
    assert!(body_text.contains("apix"));
    assert_eq!(body_text.matches("name=\"dup\"").count(), 2);
    assert!(body_text.contains("name=\"file\"; filename=\"hello.txt\""));
    assert!(body_text.contains("Content-Type: text/plain\r\n\r\n"));
    assert!(body
        .windows(file_bytes.len())
        .any(|window| window == file_bytes));
    assert!(!body_text.contains("skip me"));
    assert!(body_text.ends_with("--\r\n"));
    // The draft keeps its explicit Content-Type; only the snapshot overrides the boundary.
    assert_eq!(
        draft_before.headers[0].value,
        "multipart/form-data; boundary=user-boundary"
    );

    // Validation errors: missing placeholder, unresolved path variable, invalid GraphQL vars,
    // and conflicting multipart Content-Type all fail before transport.
    let mut missing_placeholder = draft("GET", &format!("{base}/builder-echo/items/:missing"));
    let error = app
        .request_execute(
            missing_placeholder.clone(),
            Arc::new(ChannelSink {
                sender: mpsc::unbounded_channel().0,
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "pathParams.missing"));
    missing_placeholder.path_params = vec![KeyValue::enabled("missing", "{{nope}}")];
    let error = app
        .request_execute(
            missing_placeholder,
            Arc::new(ChannelSink {
                sender: mpsc::unbounded_channel().0,
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::VARIABLE_UNRESOLVED);

    let mut invalid_graphql = draft("POST", &format!("{base}/builder-echo/graphql"));
    invalid_graphql.body_kind = BodyKind::Graphql;
    invalid_graphql.body = "query { ok }".into();
    invalid_graphql.graphql_variables = "\"not-object\"".into();
    let error = app
        .request_execute(
            invalid_graphql,
            Arc::new(ChannelSink {
                sender: mpsc::unbounded_channel().0,
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "graphqlVariables"));

    let mut conflict = draft("POST", &format!("{base}/builder-echo/multipart"));
    conflict.body_kind = BodyKind::FormData;
    conflict.headers = vec![KeyValue::enabled("Content-Type", "application/json")];
    conflict.multipart_fields = multipart_fields;
    let error = app
        .request_execute(
            conflict,
            Arc::new(ChannelSink {
                sender: mpsc::unbounded_channel().0,
            }),
        )
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "headers[0].value"));
}

#[tokio::test]
async fn hidden_multipart_and_disabled_rows_do_not_block_save_or_reload() {
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let app = app_at(&root).await;
    let view = app.workspace_open().await.unwrap();
    let request_id = view.requests[0].id.0.clone();
    let loaded = app.request_load(&request_id).await.unwrap();

    let mut json = draft("POST", "http://127.0.0.1:8787/ok");
    json.id = Some(apix_core::domain::RequestId(request_id.clone()));
    json.base_revision = Some(loaded.revision.clone());
    json.body_kind = BodyKind::Json;
    json.body = "{\"ok\":true}".into();
    json.multipart_fields = vec![
        MultipartField {
            key: String::new(),
            kind: MultipartFieldKind::Text,
            value: String::new(),
            file_name: None,
            content_type: None,
            enabled: true,
        },
        MultipartField {
            key: "bad".into(),
            kind: MultipartFieldKind::File,
            value: "not base64!".into(),
            file_name: None,
            content_type: Some("bad type".into()),
            enabled: false,
        },
    ];
    json.body_file_name = Some("../evil.bin".into());
    json.graphql_variables = "{bad".into();
    json.graphql_operation_name = Some("bad\nname".into());
    let saved_json = app.request_save(json).await.unwrap();
    let reloaded_json = app.request_load(&request_id).await.unwrap();
    assert_eq!(reloaded_json.body_kind, BodyKind::Json);
    assert_eq!(reloaded_json.body, "{\"ok\":true}");
    assert_eq!(reloaded_json.multipart_fields.len(), 2);
    let reopened = app_at(&root).await;
    let restarted_json = reopened.request_load(&request_id).await.unwrap();
    assert_eq!(restarted_json.multipart_fields.len(), 2);

    let mut form = draft("POST", "http://127.0.0.1:8787/upload");
    form.id = Some(apix_core::domain::RequestId(request_id.clone()));
    form.base_revision = Some(saved_json.revision.clone());
    form.body_kind = BodyKind::FormData;
    form.multipart_fields = vec![
        MultipartField {
            key: "name".into(),
            kind: MultipartFieldKind::Text,
            value: "apix".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        },
        MultipartField {
            key: String::new(),
            kind: MultipartFieldKind::File,
            value: "not base64!".into(),
            file_name: None,
            content_type: Some("bad type".into()),
            enabled: false,
        },
    ];
    let saved_form = app.request_save(form.clone()).await.unwrap();
    let reloaded_form = app.request_load(&request_id).await.unwrap();
    assert_eq!(reloaded_form.body_kind, BodyKind::FormData);
    assert_eq!(reloaded_form.multipart_fields.len(), 2);
    assert!(!reloaded_form.multipart_fields[1].enabled);

    let mut enabled_incomplete = form;
    enabled_incomplete.base_revision = Some(saved_form.revision.clone());
    enabled_incomplete.multipart_fields[1].enabled = true;
    let error = app.request_save(enabled_incomplete).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    for field in [
        "multipartFields[1].key",
        "multipartFields[1].fileName",
        "multipartFields[1].contentType",
        "multipartFields[1].value",
    ] {
        assert!(
            error.field_errors.iter().any(|issue| issue.field == field),
            "missing {field}: {:?}",
            error.field_errors
        );
    }
}
