use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use apix_adapters::blob::FileBlobStore;
use apix_adapters::compose;
use apix_adapters::compose_with_keychain;
use apix_adapters::ids::UuidGenerator;
use apix_adapters::keychain::MemoryKeychain;
use apix_adapters::sqlite::SqliteHistoryRepository;
use apix_adapters::workspace::FileWorkspaceRepository;
use apix_core::adapters::SystemClock;
use apix_core::application::Application;
use apix_core::domain::{
    error_codes, limits, ApiKeyLocation, AppError, AuthConfig, AuthConfigCreate, AuthConfigDraft,
    AuthConfigSpec, AuthId, AuthType, BodyKind, CancelOutcomeKind, EnvironmentDraft, EnvironmentId,
    EnvironmentVariable, ExecutionEvent, ExecutionEventKind, ExecutionId, ExecutionStatus,
    KeyValue, KeychainPort, RequestDraft, RequestHooks,
};
use apix_core::ports::{
    ApplicationDeps, EventSink, HttpTransport, IdGenerator, TransportError, TransportRequest,
    TransportResponse,
};
use async_trait::async_trait;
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

fn sink_channel() -> (Arc<dyn EventSink>, mpsc::UnboundedReceiver<ExecutionEvent>) {
    let (sender, receiver) = mpsc::unbounded_channel();
    (Arc::new(ChannelSink { sender }), receiver)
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
        hooks: RequestHooks::default(),
        timeout_ms: 5_000,
        base_revision: None,
        auth_mode: None,

        auth_ref: None,
        path_params: vec![],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![],
        network: None,
    }
}

async fn start_test_server() -> String {
    let (addr, _handle) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
    format!("http://{addr}")
}

async fn collect_until_terminal(
    receiver: &mut mpsc::UnboundedReceiver<ExecutionEvent>,
) -> Vec<ExecutionEvent> {
    let mut events = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), receiver.recv())
            .await
            .expect("timed out waiting for execution event")
            .expect("event channel closed before terminal event");
        let terminal = matches!(
            &event.kind,
            ExecutionEventKind::Completed { .. }
                | ExecutionEventKind::Failed { .. }
                | ExecutionEventKind::Cancelled { .. }
        );
        events.push(event);
        if terminal {
            break;
        }
    }
    events
}

async fn execute_to_terminal(
    app: &Application,
    request: RequestDraft,
) -> (ExecutionId, Vec<ExecutionEvent>) {
    let (sink, mut receiver) = sink_channel();
    let execution_id = app.request_execute(request, sink).await.unwrap();
    let events = collect_until_terminal(&mut receiver).await;
    (execution_id, events)
}

fn terminal(events: &[ExecutionEvent]) -> &ExecutionEventKind {
    &events.last().unwrap().kind
}

fn assert_sequence_contiguous(events: &[ExecutionEvent]) {
    for (index, event) in events.iter().enumerate() {
        assert_eq!(event.envelope.sequence, (index + 1) as u64);
        assert_eq!(
            event.envelope.execution_id.0,
            events[0].envelope.execution_id.0
        );
    }
}

fn large_expected(total: usize) -> Vec<u8> {
    (0..total)
        .map(|index| b'a' + ((index % 26) as u8))
        .collect()
}
#[tokio::test]
async fn workspace_save_reload_and_sqlite_deletion_do_not_lose_primary_data() {
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let saved = {
        let app = compose(workspace_root.clone()).unwrap();
        let view = app.workspace_open().await.unwrap();
        assert_eq!(view.format_version, limits::WORKSPACE_FORMAT_VERSION);
        assert_eq!(view.collections.len(), 1);
        assert_eq!(view.requests.len(), 1);
        let mut request = draft("POST", "http://127.0.0.1:8787/echo");
        request.query = vec![KeyValue::enabled("q", "value")];
        request.headers = vec![
            KeyValue::enabled("X-Dup", "1"),
            KeyValue::enabled("X-Dup", "2"),
            KeyValue {
                key: "X-Off".into(),
                value: "disabled".into(),
                enabled: false,
            },
        ];
        request.body_kind = BodyKind::Json;
        request.body = "{ \"kept\":  true }".into();
        request.hooks = RequestHooks {
            pre_request: Some("not executed".into()),
            post_response: Some("not executed".into()),
        };
        request.timeout_ms = 9_876;
        app.request_save(request).await.unwrap()
    };
    assert!(saved.id.0.starts_with("req-"));

    // Delete SQLite database files only; YAML request/collection data must remain loadable.
    let state_dir = workspace_root.join(".apix");
    for name in ["apix.sqlite3", "apix.sqlite3-wal", "apix.sqlite3-shm"] {
        let path = state_dir.join(name);
        if path.exists() {
            std::fs::remove_file(path).unwrap();
        }
    }
    assert!(workspace_root
        .join("collections")
        .join("col-default")
        .join("requests")
        .join(format!("{}.yaml", saved.id.0))
        .exists());

    let reopened = compose(workspace_root).unwrap();
    let view = reopened.workspace_open().await.unwrap();
    assert!(view.requests.iter().any(|summary| summary.id == saved.id));
    let loaded = reopened.request_load(&saved.id.0).await.unwrap();
    assert_eq!(loaded, saved);
    assert_eq!(loaded.headers.len(), 3);
    assert_eq!(loaded.headers[1].value, "2");
    assert!(!loaded.headers[2].enabled);
    assert_eq!(loaded.body, "{ \"kept\":  true }");
    assert_eq!(loaded.hooks.pre_request.as_deref(), Some("not executed"));
    assert_eq!(loaded.timeout_ms, 9_876);
}

#[tokio::test]
async fn application_save_enforces_validation_and_base_revision_conflicts() {
    let temp = TempDir::new().unwrap();
    let app = compose(temp.path().join("workspace")).unwrap();
    app.workspace_open().await.unwrap();

    let mut invalid = draft("TRACE", "ftp://example.test");
    invalid.body_kind = BodyKind::Json;
    invalid.body = "{bad".into();
    invalid.timeout_ms = 0;
    let validation = app.request_save(invalid).await.unwrap_err();
    assert_eq!(validation.code, error_codes::INVALID_INPUT);
    let fields: Vec<&str> = validation
        .field_errors
        .iter()
        .map(|issue| issue.field.as_str())
        .collect();
    assert!(fields.contains(&"method"));
    assert!(fields.contains(&"url"));
    assert!(fields.contains(&"body"));
    assert!(fields.contains(&"timeoutMs"));

    let created = app
        .request_save(draft("GET", "http://127.0.0.1:8787/ok"))
        .await
        .unwrap();

    let mut first = draft("GET", "http://127.0.0.1:8787/ok");
    first.id = Some(created.id.clone());
    first.base_revision = Some(created.revision.clone());
    first.url = "http://127.0.0.1:8787/echo?first=1".into();
    let updated = app.request_save(first).await.unwrap();
    assert_ne!(updated.revision, created.revision);

    let mut stale = draft("GET", "http://127.0.0.1:8787/ok");
    stale.id = Some(created.id.clone());
    stale.base_revision = Some(created.revision.clone());
    stale.url = "http://127.0.0.1:8787/echo?stale=1".into();
    let conflict = app.request_save(stale).await.unwrap_err();
    assert_eq!(conflict.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        conflict.details.get("currentRevision"),
        Some(&updated.revision)
    );
    let loaded = app.request_load(&created.id.0).await.unwrap();
    assert_eq!(loaded.url, "http://127.0.0.1:8787/echo?first=1");
    assert_eq!(loaded.revision, updated.revision);

    let missing = app.request_load("req-missing").await.unwrap_err();
    assert_eq!(missing.code, error_codes::REQUEST_NOT_FOUND);
    let unsafe_id = app.request_load("../apix").await.unwrap_err();
    assert_eq!(unsafe_id.code, error_codes::INVALID_INPUT);
}

#[tokio::test]
async fn get_success_streams_preview_persists_blob_and_history_with_range_reads() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let app = compose(workspace_root.clone()).unwrap();
    app.workspace_open().await.unwrap();

    let mut request = draft("GET", &format!("{base}/echo"));
    request.headers = vec![
        KeyValue::enabled("X-Dup", "one"),
        KeyValue::enabled("X-Dup", "two"),
        KeyValue {
            key: "X-Off".into(),
            value: "disabled".into(),
            enabled: false,
        },
    ];
    request.query = vec![
        KeyValue::enabled("a", "1"),
        KeyValue {
            key: "a".into(),
            value: "off".into(),
            enabled: false,
        },
    ];
    let (execution_id, events) = execute_to_terminal(&app, request).await;
    assert_sequence_contiguous(&events);
    assert!(matches!(events[0].kind, ExecutionEventKind::Started));
    let mut response_headers = None;
    let mut preview = String::new();
    let mut terminal_status = None;
    for event in &events {
        match &event.kind {
            ExecutionEventKind::ResponseMetadata {
                status_code,
                headers,
            } => {
                assert_eq!(*status_code, 200);
                response_headers = Some(headers.clone());
            }
            ExecutionEventKind::Preview { text, .. } => preview.push_str(text),
            ExecutionEventKind::Completed {
                status_code,
                body_size_bytes,
                preview_truncated,
                preview_invalid_utf8,
                ..
            } => {
                terminal_status = Some(*status_code);
                assert_eq!(*body_size_bytes, preview.len() as u64);
                assert!(!preview_truncated);
                assert!(!preview_invalid_utf8);
            }
            _ => {}
        }
    }
    assert_eq!(terminal_status, Some(200));
    assert!(response_headers
        .as_ref()
        .unwrap()
        .iter()
        .any(|header| header.key.eq_ignore_ascii_case("content-type")));
    let echoed: serde_json::Value = serde_json::from_str(&preview).unwrap();
    assert_eq!(echoed["method"], "GET");
    assert_eq!(echoed["path"], "/echo");
    let header_pairs = echoed["headers"].as_array().unwrap();
    let dup_values: Vec<&str> = header_pairs
        .iter()
        .filter(|pair| pair[0].as_str().unwrap().eq_ignore_ascii_case("x-dup"))
        .map(|pair| pair[1].as_str().unwrap())
        .collect();
    assert_eq!(dup_values, vec!["one", "two"]);
    assert!(!header_pairs
        .iter()
        .any(|pair| pair[0].as_str().unwrap().eq_ignore_ascii_case("x-off")));

    let expected_body = preview.as_bytes();
    let record = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == execution_id)
        .unwrap();
    assert_eq!(record.status, ExecutionStatus::Success);
    assert_eq!(record.http_status, Some(200));
    assert_eq!(record.body_size_bytes, expected_body.len() as u64);
    assert!(record.blob_ref.is_some());
    let blob_path = workspace_root
        .join(".apix")
        .join("blobs")
        .join(record.blob_ref.as_ref().unwrap());
    assert_eq!(std::fs::read(&blob_path).unwrap(), expected_body);

    let first_page = app.execution_read_body(&execution_id, 0, 10).await.unwrap();
    assert_eq!(first_page.data, expected_body[..10]);
    assert_eq!(first_page.total_bytes, expected_body.len() as u64);
    assert!(!first_page.eof);
    let second_page = app
        .execution_read_body(&execution_id, 10, (expected_body.len() - 10) as u64)
        .await
        .unwrap();
    assert_eq!(second_page.data, expected_body[10..]);
    assert!(second_page.eof);
    assert_eq!(
        first_page.data.len() + second_page.data.len(),
        expected_body.len()
    );
}

#[tokio::test]
async fn post_json_and_raw_body_reach_server_with_ordered_headers_and_disabled_hooks() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let app = compose(temp.path().join("workspace")).unwrap();
    app.workspace_open().await.unwrap();

    let mut json_request = draft("POST", &format!("{base}/echo"));
    json_request.headers = vec![
        KeyValue::enabled("X-Dup", "first"),
        KeyValue::enabled("X-Dup", "second"),
        KeyValue {
            key: "X-Off".into(),
            value: "disabled".into(),
            enabled: false,
        },
    ];
    json_request.body_kind = BodyKind::Json;
    json_request.body = "{ \"z\": 1,  \"a\": 2 }".into();
    json_request.hooks = RequestHooks {
        pre_request: Some("throw new Error('pre must not execute')".into()),
        post_response: Some("throw new Error('post must not execute')".into()),
    };
    let (_, events) = execute_to_terminal(&app, json_request).await;
    let preview = preview_text(&events);
    let echoed: serde_json::Value = serde_json::from_str(&preview).unwrap();
    assert_eq!(echoed["method"], "POST");
    assert_eq!(echoed["body"], "{ \"z\": 1,  \"a\": 2 }");
    let headers = echoed["headers"].as_array().unwrap();
    let content_types: Vec<&str> = headers
        .iter()
        .filter(|pair| {
            pair[0]
                .as_str()
                .unwrap()
                .eq_ignore_ascii_case("content-type")
        })
        .map(|pair| pair[1].as_str().unwrap())
        .collect();
    assert_eq!(content_types, vec!["application/json"]);
    let dups: Vec<&str> = headers
        .iter()
        .filter(|pair| pair[0].as_str().unwrap().eq_ignore_ascii_case("x-dup"))
        .map(|pair| pair[1].as_str().unwrap())
        .collect();
    assert_eq!(dups, vec!["first", "second"]);
    assert!(!headers
        .iter()
        .any(|pair| pair[0].as_str().unwrap().eq_ignore_ascii_case("x-off")));

    let mut raw_request = draft("POST", &format!("{base}/echo"));
    raw_request.headers = vec![KeyValue::enabled("Content-Type", "text/plain")];
    raw_request.body_kind = BodyKind::Raw;
    raw_request.body = "raw=value&line=two".into();
    let (_, events) = execute_to_terminal(&app, raw_request).await;
    let echoed: serde_json::Value = serde_json::from_str(&preview_text(&events)).unwrap();
    assert_eq!(echoed["body"], "raw=value&line=two");
    let content_types: Vec<&str> = echoed["headers"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|pair| {
            pair[0]
                .as_str()
                .unwrap()
                .eq_ignore_ascii_case("content-type")
        })
        .map(|pair| pair[1].as_str().unwrap())
        .collect();
    assert_eq!(content_types, vec!["text/plain"]);
}

#[tokio::test]
async fn post_form_urlencoded_reaches_server_decoded_with_auto_content_type() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let app = compose(temp.path().join("workspace")).unwrap();
    app.workspace_open().await.unwrap();

    let mut request = draft("post", &format!("{base}/form-echo"));
    request.body_kind = BodyKind::FormUrlEncoded;
    request.body = "ignored".into();
    request.form_fields = vec![
        KeyValue::enabled("na me&=", "a b&c=d中文+%"),
        KeyValue {
            key: "off".into(),
            value: "must-not-arrive".into(),
            enabled: false,
        },
        KeyValue::enabled("tag", "1"),
        KeyValue::enabled("tag", "2"),
    ];
    let (_, events) = execute_to_terminal(&app, request.clone()).await;
    let echoed: serde_json::Value = serde_json::from_str(&preview_text(&events)).unwrap();
    assert_eq!(echoed["method"], "POST");
    assert_eq!(echoed["contentType"], "application/x-www-form-urlencoded");
    assert_eq!(
        echoed["rawBody"],
        "na+me%26%3D=a+b%26c%3Dd%E4%B8%AD%E6%96%87%2B%25&tag=1&tag=2"
    );
    assert_eq!(
        echoed["fields"],
        serde_json::json!([["na me&=", "a b&c=d中文+%"], ["tag", "1"], ["tag", "2"]])
    );

    let mut compatible = request.clone();
    compatible.headers = vec![KeyValue::enabled(
        "Content-Type",
        "application/x-www-form-urlencoded; charset=utf-8",
    )];
    let (_, events) = execute_to_terminal(&app, compatible).await;
    let echoed: serde_json::Value = serde_json::from_str(&preview_text(&events)).unwrap();
    assert_eq!(
        echoed["contentType"],
        "application/x-www-form-urlencoded; charset=utf-8"
    );

    let mut conflicting = request;
    conflicting.headers = vec![KeyValue::enabled("Content-Type", "application/json")];
    let execute_error = app
        .request_execute(conflicting.clone(), sink_channel().0)
        .await
        .unwrap_err();
    assert_eq!(execute_error.code, error_codes::INVALID_INPUT);
    assert!(execute_error
        .field_errors
        .iter()
        .any(|issue| issue.field == "headers[0].value"));
    let save_error = app.request_save(conflicting).await.unwrap_err();
    assert_eq!(save_error.code, error_codes::INVALID_INPUT);
    assert!(save_error
        .field_errors
        .iter()
        .any(|issue| issue.field == "headers[0].value"));
}

#[tokio::test]
async fn seven_http_methods_execute_against_local_test_server() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let app = compose(temp.path().join("workspace")).unwrap();
    app.workspace_open().await.unwrap();
    for method in ["GET", "POST", "PUT", "DELETE", "PATCH", "HEAD", "OPTIONS"] {
        let request = draft(method, &format!("{base}/ok"));
        let (_, events) = execute_to_terminal(&app, request).await;
        match terminal(&events) {
            ExecutionEventKind::Completed { status_code, .. } => {
                assert_eq!(*status_code, 200, "method {method} should complete");
            }
            other => panic!("method {method} failed unexpectedly: {other:?}"),
        }
    }
}

#[tokio::test]
async fn saved_method_case_is_normalized_to_uppercase() {
    let temp = TempDir::new().unwrap();
    let app = compose(temp.path().join("workspace")).unwrap();
    app.workspace_open().await.unwrap();
    let saved = app
        .request_save(draft("patch", "http://127.0.0.1:8787/echo"))
        .await
        .unwrap();
    assert_eq!(saved.method, "PATCH");
    let loaded = app.request_load(&saved.id.0).await.unwrap();
    assert_eq!(loaded.method, "PATCH");
    let mut invalid = draft("TRACE", "http://127.0.0.1:8787/echo");
    invalid.timeout_ms = 5_000;
    let error = app.request_save(invalid).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert!(error
        .field_errors
        .iter()
        .any(|issue| issue.field == "method"));
}

fn preview_text(events: &[ExecutionEvent]) -> String {
    let mut text = String::new();
    for event in events {
        if let ExecutionEventKind::Preview { text: chunk, .. } = &event.kind {
            text.push_str(chunk);
        }
    }
    text
}

#[tokio::test]
async fn non_two_xx_is_completed_http_error_not_transport_failure() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let app = compose(temp.path().join("workspace")).unwrap();
    app.workspace_open().await.unwrap();

    for code in [404_u16, 500_u16] {
        let (execution_id, events) =
            execute_to_terminal(&app, draft("GET", &format!("{base}/status/{code}"))).await;
        assert!(matches!(
            terminal(&events),
            ExecutionEventKind::Completed { status_code, .. } if *status_code == code
        ));
        let page = app.history_list(None, Some(10)).await.unwrap();
        let item = page
            .items
            .iter()
            .find(|item| item.execution_id == execution_id)
            .unwrap();
        assert_eq!(item.status, ExecutionStatus::HttpError);
        assert_eq!(item.http_status, Some(code));
        assert!(item.blob_ref.is_some());
        assert_eq!(
            app.execution_read_body(&execution_id, 0, 1024)
                .await
                .unwrap()
                .data,
            format!("status {code}").into_bytes()
        );
    }
}

#[tokio::test]
async fn transport_failure_is_distinct_from_http_error_and_success() {
    let temp = TempDir::new().unwrap();
    let app = compose(temp.path().join("workspace")).unwrap();
    app.workspace_open().await.unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);

    let (execution_id, events) = execute_to_terminal(
        &app,
        draft("GET", &format!("http://127.0.0.1:{port}/closed")),
    )
    .await;
    let ExecutionEventKind::Failed {
        error,
        body_size_bytes,
        http_status,
        ..
    } = terminal(&events)
    else {
        panic!(
            "expected failed terminal event, got {:?}",
            terminal(&events)
        );
    };
    assert_eq!(error.code, error_codes::CONNECT_FAILED);
    assert!(error.retryable);
    assert_eq!(*body_size_bytes, 0);
    assert_eq!(*http_status, None);
    let item = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == execution_id)
        .unwrap();
    assert_eq!(item.status, ExecutionStatus::TransportFailed);
    assert_eq!(item.http_status, None);
    assert_eq!(item.blob_ref, None);
    assert_eq!(
        item.error_code.as_deref(),
        Some(error_codes::CONNECT_FAILED)
    );
}

#[tokio::test]
async fn timeout_before_headers_and_during_body_fail_with_timeout() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let app = compose(temp.path().join("workspace")).unwrap();
    app.workspace_open().await.unwrap();

    let mut slow = draft("GET", &format!("{base}/slow?ms=2000"));
    slow.timeout_ms = 120;
    let (early_id, events) = execute_to_terminal(&app, slow).await;
    let ExecutionEventKind::Failed {
        error,
        duration_ms,
        http_status,
        ..
    } = terminal(&events)
    else {
        panic!("expected timeout failure");
    };
    assert_eq!(error.code, error_codes::TIMEOUT);
    assert!(error.retryable);
    assert!(*duration_ms >= 100 && *duration_ms < 1500);
    assert_eq!(*http_status, None);
    let early = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == early_id)
        .unwrap();
    assert_eq!(early.status, ExecutionStatus::TransportFailed);
    assert_eq!(early.error_code.as_deref(), Some(error_codes::TIMEOUT));

    let mut stalled = draft("GET", &format!("{base}/stall-body"));
    stalled.timeout_ms = 250;
    let (stalled_id, events) = execute_to_terminal(&app, stalled).await;
    let mut saw_preview = false;
    let mut saw_metadata = false;
    for event in &events {
        match &event.kind {
            ExecutionEventKind::ResponseMetadata { status_code, .. } => {
                assert_eq!(*status_code, 200);
                saw_metadata = true;
            }
            ExecutionEventKind::Preview { text, .. } if text.contains("partial-chunk") => {
                saw_preview = true;
            }
            _ => {}
        }
    }
    assert!(saw_metadata && saw_preview);
    let ExecutionEventKind::Failed {
        error,
        body_size_bytes,
        http_status,
        ..
    } = terminal(&events)
    else {
        panic!("expected body timeout failure");
    };
    assert_eq!(error.code, error_codes::TIMEOUT);
    assert_eq!(*http_status, Some(200));
    assert_eq!(*body_size_bytes, "partial-chunk\n".len() as u64);
    let stalled_item = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == stalled_id)
        .unwrap();
    assert_eq!(stalled_item.status, ExecutionStatus::TransportFailed);
    assert_eq!(stalled_item.http_status, Some(200));
    assert!(stalled_item.blob_ref.is_some());
}

#[tokio::test]
async fn chunked_close_delimited_and_invalid_utf8_binary_responses_stream_correctly() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let app = compose(temp.path().join("workspace")).unwrap();
    app.workspace_open().await.unwrap();

    let (_, events) = execute_to_terminal(
        &app,
        draft("GET", &format!("{base}/chunked?count=4&delayMs=20")),
    )
    .await;
    let expected_chunks = "chunk-0\nchunk-1\nchunk-2\nchunk-3\n";
    assert_eq!(preview_text(&events), expected_chunks);
    assert!(matches!(
        terminal(&events),
        ExecutionEventKind::Completed {
            body_size_bytes,
            duration_ms,
            preview_truncated: false,
            ..
        } if *body_size_bytes == expected_chunks.len() as u64 && *duration_ms >= 60
    ));

    let (_, events) = execute_to_terminal(&app, draft("GET", &format!("{base}/no-length"))).await;
    assert_eq!(preview_text(&events), "close-delimited-body");
    assert!(matches!(
        terminal(&events),
        ExecutionEventKind::Completed {
            body_size_bytes,
            preview_truncated: false,
            ..
        } if *body_size_bytes == 20
    ));

    let (binary_id, events) =
        execute_to_terminal(&app, draft("GET", &format!("{base}/binary?bytes=512"))).await;
    assert!(preview_text(&events).contains('\u{FFFD}'));
    assert!(matches!(
        terminal(&events),
        ExecutionEventKind::Completed {
            body_size_bytes,
            preview_truncated: false,
            preview_invalid_utf8: true,
            ..
        } if *body_size_bytes == 512
    ));
    let slice = app.execution_read_body(&binary_id, 0, 512).await.unwrap();
    assert!(!slice.utf8_valid);
    let pattern: [u8; 9] = [0xff, 0xfe, 0x00, 0x80, 0xc3, 0x28, b'B', b'i', b'n'];
    let expected: Vec<u8> = (0..512)
        .map(|index| pattern[index % pattern.len()])
        .collect();
    assert_eq!(slice.data, expected);
    assert!(slice.eof);
}

#[tokio::test]
async fn large_response_has_bounded_preview_events_and_paged_blob_reads() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let app = compose(workspace_root.clone()).unwrap();
    app.workspace_open().await.unwrap();

    let total = 2 * 1024 * 1024;
    let (execution_id, events) =
        execute_to_terminal(&app, draft("GET", &format!("{base}/large?bytes={total}"))).await;
    assert_sequence_contiguous(&events);
    let mut preview_bytes = 0_usize;
    let mut preview_events = 0_usize;
    let mut progress_events = 0_usize;
    let mut last_progress = 0_u64;
    let mut preview_text_bytes = 0_usize;
    let mut saw_truncated = false;
    for event in &events {
        match &event.kind {
            ExecutionEventKind::Preview {
                text, truncated, ..
            } => {
                preview_events += 1;
                preview_text_bytes += text.len();
                assert!(
                    text.len() <= limits::PREVIEW_EVENT_MAX_BYTES,
                    "single preview event must stay bounded"
                );
                saw_truncated |= *truncated;
            }
            ExecutionEventKind::Progress { received_bytes } => {
                progress_events += 1;
                assert!(*received_bytes >= last_progress);
                last_progress = *received_bytes;
            }
            _ => {}
        }
    }
    preview_bytes += preview_text_bytes;
    assert_eq!(preview_bytes, limits::PREVIEW_LIMIT_BYTES);
    assert!(preview_events <= 8, "preview event count must be bounded");
    assert!((1..200).contains(&progress_events));
    assert!(saw_truncated);
    match terminal(&events) {
        ExecutionEventKind::Completed {
            status_code,
            body_size_bytes,
            preview_truncated,
            preview_invalid_utf8,
            ..
        } => {
            assert_eq!(*status_code, 200);
            assert_eq!(*body_size_bytes, total as u64);
            assert!(*preview_truncated);
            assert!(!*preview_invalid_utf8);
        }
        other => panic!("unexpected terminal: {other:?}"),
    }

    let expected = large_expected(total);
    let mut collected = Vec::new();
    let mut offset = 0_u64;
    loop {
        let page = app
            .execution_read_body(&execution_id, offset, limits::BODY_PAGE_MAX_BYTES)
            .await
            .unwrap();
        assert!(page.data.len() as u64 <= limits::BODY_PAGE_MAX_BYTES);
        assert_eq!(page.total_bytes, total as u64);
        assert_eq!(page.offset, offset);
        assert!(page.utf8_valid);
        offset += page.data.len() as u64;
        collected.extend_from_slice(&page.data);
        if page.eof {
            break;
        }
        assert!(!page.data.is_empty());
    }
    assert_eq!(collected, expected);
    assert_eq!(offset, total as u64);

    let at_end = app
        .execution_read_body(&execution_id, total as u64, 16)
        .await
        .unwrap();
    assert!(at_end.data.is_empty());
    assert!(at_end.eof);

    let out_of_range = app
        .execution_read_body(&execution_id, total as u64 + 1, 16)
        .await
        .unwrap_err();
    assert_eq!(out_of_range.code, error_codes::RANGE_OUT_OF_BOUNDS);
    let too_large = app
        .execution_read_body(&execution_id, 0, limits::BODY_PAGE_MAX_BYTES + 1)
        .await
        .unwrap_err();
    assert_eq!(too_large.code, error_codes::INVALID_INPUT);
    let zero = app
        .execution_read_body(&execution_id, 0, 0)
        .await
        .unwrap_err();
    assert_eq!(zero.code, error_codes::INVALID_INPUT);

    let item = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == execution_id)
        .unwrap();
    assert_eq!(item.body_size_bytes, total as u64);
    assert!(item.preview_truncated);
    let blob_path = workspace_root
        .join(".apix")
        .join("blobs")
        .join(item.blob_ref.clone().unwrap());
    assert_eq!(std::fs::metadata(&blob_path).unwrap().len(), total as u64);
    let db_total: u64 = ["apix.sqlite3", "apix.sqlite3-wal", "apix.sqlite3-shm"]
        .iter()
        .filter_map(|name| std::fs::metadata(workspace_root.join(".apix").join(name)).ok())
        .map(|metadata| metadata.len())
        .sum();
    assert!(
        db_total < (total as u64) / 2,
        "large body must stay out of SQLite (db bytes={db_total})"
    );
}

async fn wait_for_event(
    receiver: &mut mpsc::UnboundedReceiver<ExecutionEvent>,
    predicate: impl Fn(&ExecutionEvent) -> bool,
    events: &mut Vec<ExecutionEvent>,
) {
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), receiver.recv())
            .await
            .expect("timed out waiting for event")
            .expect("channel closed early");
        let matched = predicate(&event);
        events.push(event);
        if matched {
            return;
        }
    }
}

#[tokio::test]
async fn cancel_during_waiting_for_headers_terminates_and_repeat_is_deterministic() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let app = compose(temp.path().join("workspace")).unwrap();
    app.workspace_open().await.unwrap();

    let (sink, mut receiver) = sink_channel();
    let mut request = draft("GET", &format!("{base}/hang-headers"));
    request.timeout_ms = 30_000;
    let execution_id = app.request_execute(request, sink).await.unwrap();
    let mut events = Vec::new();
    wait_for_event(
        &mut receiver,
        |event| matches!(event.kind, ExecutionEventKind::Started),
        &mut events,
    )
    .await;
    let first_cancel = app.request_cancel(&execution_id).await.unwrap();
    assert_eq!(first_cancel.outcome, CancelOutcomeKind::Requested);
    let second_cancel = app.request_cancel(&execution_id).await.unwrap();
    assert!(matches!(
        second_cancel.outcome,
        CancelOutcomeKind::AlreadyRequested | CancelOutcomeKind::AlreadyFinished
    ));
    let rest = collect_until_terminal(&mut receiver).await;
    events.extend(rest);
    let ExecutionEventKind::Cancelled {
        http_status,
        body_size_bytes,
        duration_ms,
        preview_truncated,
        ..
    } = terminal(&events)
    else {
        panic!("expected cancelled terminal, got {:?}", terminal(&events));
    };
    assert_eq!(*http_status, None);
    assert_eq!(*body_size_bytes, 0);
    assert!(*duration_ms < 2_000);
    assert!(!*preview_truncated);

    let after = app.request_cancel(&execution_id).await.unwrap();
    assert_eq!(after.outcome, CancelOutcomeKind::AlreadyFinished);
    let item = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == execution_id)
        .unwrap();
    assert_eq!(item.status, ExecutionStatus::Cancelled);
    assert_eq!(item.http_status, None);
    assert_eq!(item.blob_ref, None);
    assert_eq!(item.error_code.as_deref(), Some(error_codes::CANCELLED));

    let unknown = app
        .request_cancel(&ExecutionId("exec-unknown".into()))
        .await
        .unwrap_err();
    assert_eq!(unknown.code, error_codes::EXECUTION_NOT_FOUND);
    let invalid = app
        .request_cancel(&ExecutionId("../bad".into()))
        .await
        .unwrap_err();
    assert_eq!(invalid.code, error_codes::INVALID_INPUT);
}

#[tokio::test]
async fn cancel_during_download_stops_reading_keeps_partial_blob_and_records_cancelled() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let app = compose(workspace_root.clone()).unwrap();
    app.workspace_open().await.unwrap();

    let (sink, mut receiver) = sink_channel();
    let mut request = draft("GET", &format!("{base}/stall-body"));
    request.timeout_ms = 30_000;
    let execution_id = app.request_execute(request, sink).await.unwrap();
    let mut events = Vec::new();
    wait_for_event(
        &mut receiver,
        |event| matches!(&event.kind, ExecutionEventKind::Preview { text, .. } if text.contains("partial-chunk")),
        &mut events,
    )
    .await;
    let cancel = app.request_cancel(&execution_id).await.unwrap();
    assert_eq!(cancel.outcome, CancelOutcomeKind::Requested);
    let rest = collect_until_terminal(&mut receiver).await;
    events.extend(rest);
    assert_sequence_contiguous(&events);
    let ExecutionEventKind::Cancelled {
        http_status,
        body_size_bytes,
        preview_truncated,
        ..
    } = terminal(&events)
    else {
        panic!("expected cancelled terminal");
    };
    assert_eq!(*http_status, Some(200));
    assert_eq!(*body_size_bytes, "partial-chunk\n".len() as u64);
    assert!(!*preview_truncated);
    // No events may arrive after the terminal event and the sink is released.
    let after_terminal = tokio::time::timeout(Duration::from_secs(2), receiver.recv()).await;
    assert!(matches!(after_terminal, Ok(None)));

    let item = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == execution_id)
        .unwrap();
    assert_eq!(item.status, ExecutionStatus::Cancelled);
    assert_eq!(item.http_status, Some(200));
    assert_eq!(item.body_size_bytes, "partial-chunk\n".len() as u64);
    let blob_ref = item.blob_ref.clone().unwrap();
    let blob_path = workspace_root.join(".apix").join("blobs").join(&blob_ref);
    assert_eq!(std::fs::metadata(&blob_path).unwrap().len(), 14);
    let slice = app
        .execution_read_body(&execution_id, 0, 1024)
        .await
        .unwrap();
    assert_eq!(slice.data, b"partial-chunk\n");
    assert!(slice.eof);

    let repeat = app.request_cancel(&execution_id).await.unwrap();
    assert_eq!(repeat.outcome, CancelOutcomeKind::AlreadyFinished);
}

struct PendingTransport;

#[async_trait]
impl HttpTransport for PendingTransport {
    async fn send(&self, _request: TransportRequest) -> Result<TransportResponse, TransportError> {
        std::future::pending::<()>().await;
        Err(TransportError::new(
            error_codes::TRANSPORT_ERROR,
            "unreachable",
            false,
        ))
    }
}

struct DroppedSink {
    sender: mpsc::UnboundedSender<ExecutionEvent>,
}

impl EventSink for DroppedSink {
    fn emit(&self, event: ExecutionEvent) {
        // Receiver was dropped: mirrors a disconnected UI channel; send errors are ignored.
        let _ = self.sender.send(event);
    }
}

#[tokio::test]
async fn cancel_interrupts_in_flight_connection_attempt_and_cleans_up() {
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let state_root = workspace_root.join(".apix");
    let ids: Arc<dyn IdGenerator> = Arc::new(UuidGenerator);
    let workspace = Arc::new(FileWorkspaceRepository::new(
        workspace_root.clone(),
        Arc::clone(&ids),
    ));
    let history = Arc::new(SqliteHistoryRepository::open(state_root.join("apix.sqlite3")).unwrap());
    let blobs = Arc::new(FileBlobStore::new(state_root.join("blobs")).unwrap());
    let app = Application::new(ApplicationDeps {
        clock: Arc::new(SystemClock),
        ids,
        workspace,
        history,
        blobs,
        transport: Arc::new(PendingTransport),
        keychain: Arc::new(apix_adapters::keychain::MemoryKeychain::new()),
        dynamic: std::sync::Arc::new(apix_adapters::dynamic::SystemDynamicValues),
        import_parser: std::sync::Arc::new(apix_adapters::import::UnifiedImportParser),
        lifecycle_guard: None,
    });
    app.workspace_open().await.unwrap();

    let (sink, mut receiver) = sink_channel();
    let mut request = draft("GET", "http://127.0.0.1:1/never-connects");
    request.timeout_ms = 30_000;
    let execution_id = app.request_execute(request, sink).await.unwrap();
    let mut events = Vec::new();
    wait_for_event(
        &mut receiver,
        |event| matches!(event.kind, ExecutionEventKind::Started),
        &mut events,
    )
    .await;
    // Give the in-flight transport future a moment to actually be polled.
    tokio::time::sleep(Duration::from_millis(30)).await;
    let canceled = app.request_cancel(&execution_id).await.unwrap();
    assert_eq!(canceled.outcome, CancelOutcomeKind::Requested);
    let rest = collect_until_terminal(&mut receiver).await;
    events.extend(rest);
    let ExecutionEventKind::Cancelled {
        http_status,
        body_size_bytes,
        duration_ms,
        ..
    } = terminal(&events)
    else {
        panic!("expected cancelled terminal");
    };
    assert_eq!(*http_status, None);
    assert_eq!(*body_size_bytes, 0);
    assert!(*duration_ms < 2_000);
    let item = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == execution_id)
        .unwrap();
    assert_eq!(item.status, ExecutionStatus::Cancelled);
    assert_eq!(item.blob_ref, None);
    assert_eq!(
        app.request_cancel(&execution_id).await.unwrap().outcome,
        CancelOutcomeKind::AlreadyFinished
    );
}

#[tokio::test]
async fn disconnected_ui_sink_does_not_cancel_execution_or_lose_history() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let app = compose(workspace_root.clone()).unwrap();
    app.workspace_open().await.unwrap();

    let (sender, receiver) = mpsc::unbounded_channel();
    drop(receiver);
    let sink: Arc<dyn EventSink> = Arc::new(DroppedSink { sender });
    let execution_id = app
        .request_execute(draft("GET", &format!("{base}/ok")), sink)
        .await
        .unwrap();

    let mut found = None;
    for _ in 0..100 {
        if let Some(item) = app
            .history_list(None, Some(10))
            .await
            .unwrap()
            .items
            .into_iter()
            .find(|item| item.execution_id == execution_id)
        {
            found = Some(item);
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let item = found.expect("execution should persist history after UI disconnect");
    assert_eq!(item.status, ExecutionStatus::Success);
    assert_eq!(item.http_status, Some(200));
    let slice = app
        .execution_read_body(&execution_id, 0, 1024)
        .await
        .unwrap();
    assert!(String::from_utf8_lossy(&slice.data).contains("apix-test-server"));
}

/// Delivers exactly one event, then drops the channel sender so the UI end appears disconnected
/// while the execution is still streaming.
struct DisconnectAfterFirstSink {
    sender: Mutex<Option<mpsc::UnboundedSender<ExecutionEvent>>>,
}

impl EventSink for DisconnectAfterFirstSink {
    fn emit(&self, event: ExecutionEvent) {
        let mut sender = self.sender.lock().unwrap();
        if let Some(active) = sender.as_ref() {
            let _ = active.send(event);
        }
        *sender = None;
    }
}

#[tokio::test]
async fn mid_stream_ui_disconnect_keeps_executing_and_persists_terminal_history_and_blob() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let app = compose(workspace_root.clone()).unwrap();
    app.workspace_open().await.unwrap();

    let (sender, mut receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(DisconnectAfterFirstSink {
        sender: Mutex::new(Some(sender)),
    });
    let execution_id = app
        .request_execute(draft("GET", &format!("{base}/large?bytes=200000")), sink)
        .await
        .unwrap();

    // The disconnected UI only observes the first event before its channel closes.
    let first = receiver
        .recv()
        .await
        .expect("first event before disconnect");
    assert!(matches!(first.kind, ExecutionEventKind::Started));
    assert!(
        receiver.recv().await.is_none(),
        "sink drops its sender after the first event"
    );

    // Execution continues without an attached UI; the terminal record and full body blob are
    // still persisted and readable from history/blob storage.
    let mut found = None;
    for _ in 0..250 {
        if let Some(item) = app
            .history_list(None, Some(10))
            .await
            .unwrap()
            .items
            .into_iter()
            .find(|item| item.execution_id == execution_id)
        {
            found = Some(item);
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let item = found.expect("terminal history must be persisted after UI disconnect");
    assert_eq!(item.status, ExecutionStatus::Success);
    assert_eq!(item.http_status, Some(200));
    assert_eq!(item.body_size_bytes, 200_000);
    let blob_ref = item.blob_ref.expect("completed body blob must be recorded");
    let blob_path = workspace_root.join(".apix").join("blobs").join(&blob_ref);
    assert_eq!(std::fs::metadata(&blob_path).unwrap().len(), 200_000);
    let slice = app
        .execution_read_body(&execution_id, 0, 65_536)
        .await
        .unwrap();
    assert_eq!(slice.data.len(), 65_536);
    assert!(!slice.eof);
}

#[tokio::test]
async fn history_pagination_validation_and_redaction_hold_end_to_end() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let app = compose(workspace_root.clone()).unwrap();
    app.workspace_open().await.unwrap();

    let mut request = draft("GET", &format!("{base}/echo?token=secret-token&page=2"));
    request.headers = vec![
        KeyValue::enabled("Authorization", "Bearer top-secret-value"),
        KeyValue::enabled("Cookie", "session=secret-cookie"),
        KeyValue::enabled("X-Visible", "ok"),
    ];
    let (sensitive_id, events) = execute_to_terminal(&app, request.clone()).await;
    assert!(matches!(
        terminal(&events),
        ExecutionEventKind::Completed { .. }
    ));
    for _ in 0..3 {
        execute_to_terminal(&app, draft("GET", &format!("{base}/ok"))).await;
    }

    let first = app.history_list(None, Some(2)).await.unwrap();
    assert_eq!(first.items.len(), 2);
    assert!(first.next_cursor.is_some());
    let second = app
        .history_list(first.next_cursor.clone(), Some(2))
        .await
        .unwrap();
    assert_eq!(second.items.len(), 2);
    assert!(second.next_cursor.is_none());
    let all_ids: Vec<ExecutionId> = first
        .items
        .iter()
        .chain(second.items.iter())
        .map(|item| item.execution_id.clone())
        .collect();
    assert_eq!(all_ids.len(), 4);
    assert!(all_ids.contains(&sensitive_id));

    assert_eq!(
        app.history_list(None, Some(0)).await.unwrap_err().code,
        error_codes::INVALID_INPUT
    );
    assert_eq!(
        app.history_list(None, Some(limits::MAX_HISTORY_PAGE_SIZE + 1))
            .await
            .unwrap_err()
            .code,
        error_codes::INVALID_INPUT
    );
    assert_eq!(
        app.history_list(Some("bad-cursor".into()), Some(2))
            .await
            .unwrap_err()
            .code,
        error_codes::INVALID_INPUT
    );

    let record = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == sensitive_id)
        .unwrap();
    assert_eq!(record.request.method, "GET");
    assert!(!record.request.url.contains("secret-token"));
    assert!(record.request.url.contains("REDACTED"));
    let auth = record
        .request
        .headers
        .iter()
        .find(|header| header.key.eq_ignore_ascii_case("authorization"))
        .unwrap();
    assert_eq!(auth.value, "[REDACTED]");
    let cookie = record
        .request
        .headers
        .iter()
        .find(|header| header.key.eq_ignore_ascii_case("cookie"))
        .unwrap();
    assert_eq!(cookie.value, "[REDACTED]");
    let visible = record
        .request
        .headers
        .iter()
        .find(|header| header.key.eq_ignore_ascii_case("x-visible"))
        .unwrap();
    assert_eq!(visible.value, "ok");

    let mut raw_db = Vec::new();
    for name in ["apix.sqlite3", "apix.sqlite3-wal"] {
        let path = workspace_root.join(".apix").join(name);
        if let Ok(bytes) = std::fs::read(&path) {
            raw_db.extend_from_slice(&bytes);
        }
    }
    let text = String::from_utf8_lossy(&raw_db);
    assert!(!text.contains("top-secret-value"));
    assert!(!text.contains("secret-token"));
    assert!(!text.contains("secret-cookie"));

    let error: AppError = app
        .history_list(Some("bad".into()), Some(1))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    let body = app.execution_read_body(&sensitive_id, 0, 64).await.unwrap();
    let decoded = base64::engine::general_purpose::STANDARD.encode(&body.data);
    assert!(!decoded.is_empty());
}

#[tokio::test]
async fn environment_crud_resolves_variables_per_active_environment_and_redacts_history() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let app = compose(workspace_root.clone()).unwrap();
    app.workspace_open().await.unwrap();

    let initial = app.environment_list().await.unwrap();
    assert_eq!(initial.environments.len(), 1);
    assert_eq!(initial.environments[0].id.0, "env-default");
    assert_eq!(
        initial.active_environment_id.as_ref().unwrap().0,
        "env-default"
    );

    let created = app.environment_create("Staging".into()).await.unwrap();
    let staging = created.environments.last().unwrap().clone();
    assert_eq!(
        created.active_environment_id.as_ref().unwrap().0,
        staging.id.0
    );
    let staging_vars = vec![
        EnvironmentVariable::plain("base", base.clone(), true),
        EnvironmentVariable::plain("region", "eu-west", true),
        EnvironmentVariable::plain("query_key", "fromQuery", true),
        EnvironmentVariable::plain("header_name", "X-Env-Header", true),
        EnvironmentVariable::plain("body_text", "hello-eu", true),
        EnvironmentVariable::plain("auth_value", "env-auth-staging-value", true),
        EnvironmentVariable::plain("token_value", "env-token-staging-value", true),
        EnvironmentVariable::plain("yaml_only", "only-in-environment-yaml", true),
    ];
    let updated = app
        .environment_update(EnvironmentDraft {
            id: staging.id.clone(),
            name: "Staging".into(),
            variables: staging_vars,
            base_revision: Some(staging.revision.clone()),
        })
        .await
        .unwrap();
    let staging_updated = updated
        .environments
        .iter()
        .find(|env| env.id == staging.id)
        .unwrap()
        .clone();
    let stale_update = app
        .environment_update(EnvironmentDraft {
            id: staging.id.clone(),
            name: "Stale".into(),
            variables: vec![],
            base_revision: Some(staging.revision.clone()),
        })
        .await
        .unwrap_err();
    assert_eq!(stale_update.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        stale_update.details.get("currentRevision"),
        Some(&staging_updated.revision)
    );

    let mut request = draft(
        "POST",
        "{{base}}/echo?fromUrl={{region}}&escaped=\\{{region}}",
    );
    request.query = vec![
        KeyValue::enabled("{{query_key}}", "{{region}}"),
        KeyValue::enabled("token", "{{token_value}}"),
    ];
    request.headers = vec![
        KeyValue::enabled("{{header_name}}", "{{region}}"),
        KeyValue::enabled("Authorization", "Bearer {{auth_value}}"),
    ];
    request.body_kind = BodyKind::Raw;
    request.body = "body={{body_text}} nested={{region}}".into();

    // Saving keeps the template text in YAML; validation resolves against the active env.
    let saved = app.request_save(request.clone()).await.unwrap();
    assert!(saved.url.contains("{{base}}"));
    assert_eq!(saved.body, "body={{body_text}} nested={{region}}");

    let (_exec_id, events) = execute_to_terminal(&app, request.clone()).await;
    let preview = preview_text(&events);
    let echoed: serde_json::Value = serde_json::from_str(&preview).unwrap();
    assert_eq!(echoed["method"], "POST");
    let query = echoed["query"].as_str().unwrap();
    assert!(query.contains("fromUrl=eu-west"), "query was {query}");
    assert!(query.contains("fromQuery=eu-west"), "query was {query}");
    assert!(query.contains("token=env-token-staging-value"));
    assert!(
        query.contains("escaped=%7B%7Bregion%7D%7D"),
        "query was {query}"
    );
    assert_eq!(echoed["body"], "body=hello-eu nested=eu-west");
    assert_eq!(echoed["bodyLength"], 28);
    let headers = echoed["headers"].as_array().unwrap();
    let pairs: Vec<(String, String)> = headers
        .iter()
        .map(|pair| {
            (
                pair[0].as_str().unwrap().to_ascii_lowercase(),
                pair[1].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert!(pairs.contains(&("x-env-header".into(), "eu-west".into())));
    assert!(pairs.contains(&(
        "authorization".into(),
        "Bearer env-auth-staging-value".into()
    )));

    // Switch to a second environment: the same template resolves to different values.
    let prod_created = app.environment_create("Prod".into()).await.unwrap();
    let prod = prod_created.environments.last().unwrap().clone();
    let prod_vars = vec![
        EnvironmentVariable::plain("base", base.clone(), true),
        EnvironmentVariable::plain("region", "us-east", true),
        EnvironmentVariable::plain("query_key", "fromQuery", true),
        EnvironmentVariable::plain("header_name", "X-Env-Header", true),
        EnvironmentVariable::plain("body_text", "hello-us", true),
        EnvironmentVariable::plain("auth_value", "env-auth-prod-value", true),
        EnvironmentVariable::plain("token_value", "env-token-prod-value", true),
    ];
    app.environment_update(EnvironmentDraft {
        id: prod.id.clone(),
        name: "Prod".into(),
        variables: prod_vars,
        base_revision: Some(prod.revision.clone()),
    })
    .await
    .unwrap();
    let (_exec_id, events) = execute_to_terminal(&app, request.clone()).await;
    let preview = preview_text(&events);
    let echoed: serde_json::Value = serde_json::from_str(&preview).unwrap();
    assert!(echoed["query"]
        .as_str()
        .unwrap()
        .contains("fromUrl=us-east"));
    assert_eq!(echoed["body"], "body=hello-us nested=us-east");
    let headers = echoed["headers"].as_array().unwrap();
    assert!(headers.iter().any(|pair| {
        pair[0]
            .as_str()
            .unwrap()
            .eq_ignore_ascii_case("X-Env-Header")
            && pair[1].as_str().unwrap() == "us-east"
    }));

    // History stores redacted resolved URL/headers; variable values never leak into SQLite.
    let history = app.history_list(None, Some(10)).await.unwrap();
    assert_eq!(history.items.len(), 2);
    for item in &history.items {
        assert!(!item.request.url.contains("env-token-staging-value"));
        assert!(!item.request.url.contains("env-token-prod-value"));
        assert!(item.request.url.contains("REDACTED"));
        let auth = item
            .request
            .headers
            .iter()
            .find(|header| header.key.eq_ignore_ascii_case("authorization"))
            .unwrap();
        assert_eq!(auth.value, "[REDACTED]");
        assert!(!item.request.headers.iter().any(|header| {
            header.value.contains("env-auth-staging-value")
                || header.value.contains("env-auth-prod-value")
        }));
    }
    let mut raw_db = Vec::new();
    for name in ["apix.sqlite3", "apix.sqlite3-wal"] {
        let path = workspace_root.join(".apix").join(name);
        if let Ok(bytes) = std::fs::read(&path) {
            raw_db.extend_from_slice(&bytes);
        }
    }
    let db_text = String::from_utf8_lossy(&raw_db);
    assert!(!db_text.contains("only-in-environment-yaml"));
    assert!(!db_text.contains("env-auth-staging-value"));
    assert!(!db_text.contains("env-token-staging-value"));
    assert!(!db_text.contains("env-auth-prod-value"));
    let env_yaml = std::fs::read_to_string(
        workspace_root
            .join("environments")
            .join(format!("{}.yaml", staging.id.0)),
    )
    .unwrap();
    assert!(env_yaml.contains("only-in-environment-yaml"));

    // Unresolved variables fail save and execute without sending or adding history.
    let history_before = app.history_list(None, Some(50)).await.unwrap().items.len();
    let mut unresolved = request.clone();
    unresolved.url = format!("{base}/echo?region={{{{missing}}}}&token=env-token-staging-value");
    let save_error = app.request_save(unresolved.clone()).await.unwrap_err();
    assert_eq!(save_error.code, error_codes::VARIABLE_UNRESOLVED);
    assert!(!save_error.retryable);
    assert_eq!(save_error.field_errors[0].field, "url");
    assert_eq!(
        save_error.field_errors[0].message,
        "Unresolved variable: missing"
    );
    let error_debug = format!("{:?}", save_error);
    assert!(!error_debug.contains("env-token-staging-value"));
    let (sink, _receiver) = sink_channel();
    let execute_error = app.request_execute(unresolved, sink).await.unwrap_err();
    assert_eq!(execute_error.code, error_codes::VARIABLE_UNRESOLVED);
    assert!(!execute_error.message.contains("env-token-staging-value"));
    let history_after = app.history_list(None, Some(50)).await.unwrap().items;
    assert_eq!(history_after.len(), history_before);

    // Switching to an environment without the variables blocks execution the same way.
    app.environment_set_active(&EnvironmentId("env-default".into()))
        .await
        .unwrap();
    let (sink, _receiver) = sink_channel();
    let missing = app
        .request_execute(request.clone(), sink)
        .await
        .unwrap_err();
    assert_eq!(missing.code, error_codes::VARIABLE_UNRESOLVED);
    assert!(missing
        .field_errors
        .iter()
        .all(|issue| !issue.message.contains("env-auth")));

    // Deleting the active environment falls back to the first remaining environment in order.
    app.environment_set_active(&prod.id).await.unwrap();
    let after_delete = app.environment_delete(&prod.id).await.unwrap();
    assert_eq!(after_delete.environments.len(), 2);
    assert_eq!(
        after_delete.active_environment_id.as_ref().unwrap().0,
        "env-default"
    );
    let after_staging_delete = app.environment_delete(&staging.id).await.unwrap();
    assert_eq!(after_staging_delete.environments.len(), 1);
    let missing_update = app
        .environment_update(EnvironmentDraft {
            id: EnvironmentId("env-missing".into()),
            name: "Missing".into(),
            variables: vec![],
            base_revision: Some("rev-1".into()),
        })
        .await
        .unwrap_err();
    assert_eq!(missing_update.code, error_codes::ENVIRONMENT_NOT_FOUND);
}

struct CapturedRequest {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

async fn start_capture_server() -> (String, mpsc::UnboundedReceiver<CapturedRequest>) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (sender, receiver) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                break;
            };
            let sender = sender.clone();
            tokio::spawn(async move {
                use tokio::io::{AsyncReadExt, AsyncWriteExt};
                let mut buffer = Vec::new();
                let mut chunk = [0u8; 2048];
                loop {
                    let Ok(read) = stream.read(&mut chunk).await else {
                        return;
                    };
                    if read == 0 {
                        break;
                    }
                    buffer.extend_from_slice(&chunk[..read]);
                    if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
                        break;
                    }
                    if buffer.len() > 64 * 1024 {
                        return;
                    }
                }
                let Some(head_end) = buffer
                    .windows(4)
                    .position(|window| window == b"\r\n\r\n")
                    .map(|position| position + 4)
                else {
                    return;
                };
                let head = String::from_utf8_lossy(&buffer[..head_end]).into_owned();
                let mut lines = head.split("\r\n");
                let request_line = lines.next().unwrap_or_default();
                let mut parts = request_line.split_whitespace();
                let method = parts.next().unwrap_or_default().to_owned();
                let target = parts.next().unwrap_or_default().to_owned();
                let headers: Vec<(String, String)> = lines
                    .filter_map(|line| line.split_once(':'))
                    .map(|(key, value)| (key.trim().to_ascii_lowercase(), value.trim().to_owned()))
                    .collect();
                let content_length = headers
                    .iter()
                    .find(|(key, _)| key == "content-length")
                    .and_then(|(_, value)| value.parse::<usize>().ok())
                    .unwrap_or(0);
                let mut total = buffer.len();
                while total < head_end + content_length {
                    let Ok(read) = stream.read(&mut chunk).await else {
                        break;
                    };
                    if read == 0 {
                        break;
                    }
                    buffer.extend_from_slice(&chunk[..read]);
                    total += read;
                }
                let body_end = (head_end + content_length).min(buffer.len());
                let body = buffer[head_end..body_end].to_vec();
                let _ = sender.send(CapturedRequest {
                    method,
                    target,
                    headers,
                    body,
                });
                let body = b"{\"ok\":true}";
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
                let _ = stream.write_all(body).await;
            });
        }
    });
    (format!("http://{addr}"), receiver)
}

fn captured_header<'a>(request: &'a CapturedRequest, name: &str) -> Option<&'a str> {
    request
        .headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

fn files_containing(root: &Path, needle: &str) -> Vec<PathBuf> {
    let mut hits = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                continue;
            };
            if bytes
                .windows(needle.len())
                .any(|window| window == needle.as_bytes())
            {
                hits.push(path);
            }
        }
    }
    hits
}

async fn create_auth(app: &Application, name: &str, spec: AuthConfigSpec) -> AuthConfig {
    let list = app
        .auth_create(AuthConfigCreate {
            name: name.into(),
            spec,
        })
        .await
        .unwrap();
    list.auth_configs
        .iter()
        .find(|view| view.config.name == name)
        .map(|view| view.config.clone())
        .unwrap()
}

fn bearer_spec() -> AuthConfigSpec {
    AuthConfigSpec::bearer()
}

fn basic_spec(username: &str) -> AuthConfigSpec {
    AuthConfigSpec {
        auth_type: AuthType::Basic,
        oauth2: None,
        jwt_bearer: None,
        username: Some(username.into()),
        api_key_name: None,
        api_key_location: None,
    }
}

fn api_key_spec(name: &str, location: ApiKeyLocation) -> AuthConfigSpec {
    AuthConfigSpec {
        auth_type: AuthType::ApiKey,
        oauth2: None,
        jwt_bearer: None,
        username: None,
        api_key_name: Some(name.into()),
        api_key_location: Some(location),
    }
}

#[tokio::test]
async fn auth_crud_secret_lifecycle_cascade_cleanup_and_unavailable_keychain() {
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = compose_with_keychain(workspace_root.clone(), keychain.clone()).unwrap();
    app.workspace_open().await.unwrap();

    assert!(app.auth_list().await.unwrap().auth_configs.is_empty());

    let invalid_name = app
        .auth_create(AuthConfigCreate {
            name: " ".into(),
            spec: bearer_spec(),
        })
        .await
        .unwrap_err();
    assert_eq!(invalid_name.code, error_codes::INVALID_INPUT);
    assert_eq!(invalid_name.field_errors[0].field, "name");
    let mixed_spec = app
        .auth_create(AuthConfigCreate {
            name: "Mixed".into(),
            spec: AuthConfigSpec {
                auth_type: AuthType::Bearer,
                oauth2: None,
                jwt_bearer: None,
                username: Some("alice".into()),
                api_key_name: None,
                api_key_location: None,
            },
        })
        .await
        .unwrap_err();
    assert_eq!(mixed_spec.code, error_codes::INVALID_INPUT);
    assert_eq!(mixed_spec.field_errors[0].field, "username");

    let bearer = create_auth(&app, "Bearer", bearer_spec()).await;
    let basic = create_auth(&app, "Basic", basic_spec("alice")).await;
    let api_header = create_auth(
        &app,
        "Header Key",
        api_key_spec("X-Api-Key", ApiKeyLocation::Header),
    )
    .await;
    let api_query = create_auth(
        &app,
        "Query Key",
        api_key_spec("api_key", ApiKeyLocation::Query),
    )
    .await;
    let initial = app.auth_list().await.unwrap();
    assert_eq!(initial.auth_configs.len(), 4);
    assert!(initial
        .auth_configs
        .iter()
        .all(|view| !view.secret_configured));
    assert!(initial
        .auth_configs
        .iter()
        .all(|view| view.config.id.as_str().starts_with("auth-")));

    for bad_value in [
        String::new(),
        "line\nbreak".to_owned(),
        "nul\0byte".to_owned(),
        "x".repeat(limits::MAX_SECRET_VALUE_BYTES + 1),
    ] {
        let error = app
            .auth_set_secret(&bearer.id, &bad_value)
            .await
            .unwrap_err();
        assert_eq!(error.code, error_codes::INVALID_INPUT);
        assert_eq!(error.field_errors[0].field, "value");
        if !bad_value.is_empty() {
            assert!(!format!("{error:?}").contains(&bad_value));
        }
    }
    let missing_set = app
        .auth_set_secret(
            &AuthId("auth-ffffffffffffffffffffffffffffffff".into()),
            "synthetic-value",
        )
        .await
        .unwrap_err();
    assert_eq!(missing_set.code, error_codes::AUTH_NOT_FOUND);

    let bearer_secret = "synthetic-bearer-secret-A1";
    let after_set = app
        .auth_set_secret(&bearer.id, bearer_secret)
        .await
        .unwrap();
    let bearer_view = after_set
        .auth_configs
        .iter()
        .find(|view| view.config.id == bearer.id)
        .unwrap();
    assert!(bearer_view.secret_configured);
    assert!(!format!("{after_set:?}").contains(bearer_secret));
    assert_eq!(
        keychain
            .get_secret(bearer.secret_ref().unwrap().account())
            .unwrap(),
        bearer_secret
    );

    let after_clear = app.auth_clear_secret(&bearer.id).await.unwrap();
    assert!(
        !after_clear
            .auth_configs
            .iter()
            .find(|view| view.config.id == bearer.id)
            .unwrap()
            .secret_configured
    );
    assert!(!keychain.contains(bearer.secret_ref().unwrap().account()));
    // Clearing an already missing secret is idempotent.
    app.auth_clear_secret(&bearer.id).await.unwrap();

    // Unavailable keychain: writes and clears fail with KEYCHAIN_UNAVAILABLE and store nothing;
    // listing still reports status without failing.
    keychain.set_unavailable(true);
    let unavailable = app
        .auth_set_secret(&bearer.id, "synthetic-must-not-store")
        .await
        .unwrap_err();
    assert_eq!(unavailable.code, error_codes::KEYCHAIN_UNAVAILABLE);
    assert!(!unavailable.retryable);
    assert_eq!(unavailable.message, "OS keychain is unavailable");
    assert!(!keychain.contains(bearer.secret_ref().unwrap().account()));
    let listed = app.auth_list().await.unwrap();
    assert!(listed
        .auth_configs
        .iter()
        .all(|view| !view.secret_configured));
    let clear_unavailable = app.auth_clear_secret(&bearer.id).await.unwrap_err();
    assert_eq!(clear_unavailable.code, error_codes::KEYCHAIN_UNAVAILABLE);
    keychain.set_unavailable(false);

    // Optimistic concurrency and type immutability on update.
    let stale = app
        .auth_update(AuthConfigDraft {
            id: bearer.id.clone(),
            name: "Stale".into(),
            spec: bearer_spec(),
            base_revision: Some("rev-stale".into()),
        })
        .await
        .unwrap_err();
    assert_eq!(stale.code, error_codes::SAVE_CONFLICT);
    assert_eq!(stale.details.get("currentRevision"), Some(&bearer.revision));
    let renamed = app
        .auth_update(AuthConfigDraft {
            id: bearer.id.clone(),
            name: "Renamed".into(),
            spec: bearer_spec(),
            base_revision: Some(bearer.revision.clone()),
        })
        .await
        .unwrap();
    let renamed_view = renamed
        .auth_configs
        .iter()
        .find(|view| view.config.id == bearer.id)
        .unwrap();
    assert_eq!(renamed_view.config.name, "Renamed");
    assert_ne!(renamed_view.config.revision, bearer.revision);
    let type_change = app
        .auth_update(AuthConfigDraft {
            id: bearer.id.clone(),
            name: "Renamed".into(),
            spec: basic_spec("alice"),
            base_revision: Some(renamed_view.config.revision.clone()),
        })
        .await
        .unwrap_err();
    assert_eq!(type_change.code, error_codes::INVALID_INPUT);
    assert_eq!(type_change.field_errors[0].field, "type");
    let update_missing = app
        .auth_update(AuthConfigDraft {
            id: AuthId("auth-ffffffffffffffffffffffffffffffff".into()),
            name: "Missing".into(),
            spec: bearer_spec(),
            base_revision: Some("rev-1".into()),
        })
        .await
        .unwrap_err();
    assert_eq!(update_missing.code, error_codes::AUTH_NOT_FOUND);

    // Delete cascades to keychain accounts matched by canonical account and prefix.
    let basic_secret = "synthetic-basic-secret-B2";
    let api_header_secret = "synthetic-header-secret-C3";
    let extra_account = format!("auth/{}/legacy-slot", basic.id.as_str());
    app.auth_set_secret(&bearer.id, "synthetic-bearer-secret-D4")
        .await
        .unwrap();
    app.auth_set_secret(&basic.id, basic_secret).await.unwrap();
    app.auth_set_secret(&api_header.id, api_header_secret)
        .await
        .unwrap();
    keychain
        .set_secret(&extra_account, "synthetic-extra-slot-value")
        .unwrap();
    assert_eq!(keychain.list_accounts().unwrap().len(), 4);

    app.auth_delete(&bearer.id).await.unwrap();
    assert!(!keychain.contains(bearer.secret_ref().unwrap().account()));
    app.auth_delete(&basic.id).await.unwrap();
    assert!(!keychain.contains(basic.secret_ref().unwrap().account()));
    assert!(!keychain.contains(&extra_account));
    assert!(keychain.contains(api_header.secret_ref().unwrap().account()));
    let delete_missing = app.auth_delete(&basic.id).await.unwrap_err();
    assert_eq!(delete_missing.code, error_codes::AUTH_NOT_FOUND);
    let invalid_delete = app
        .auth_delete(&AuthId("../escape".into()))
        .await
        .unwrap_err();
    assert_eq!(invalid_delete.code, error_codes::INVALID_INPUT);

    // Cleanup failures never block deletion: leftovers are recorded and retried on auth_list.
    keychain.set_unavailable(true);
    let after_delete = app.auth_delete(&api_header.id).await.unwrap();
    assert_eq!(after_delete.auth_configs.len(), 1);
    assert_eq!(after_delete.auth_configs[0].config.id, api_query.id);
    let cleanup_file = workspace_root.join(".apix").join("keychain-cleanup.json");
    assert!(cleanup_file.exists());
    let ledger = std::fs::read_to_string(&cleanup_file).unwrap();
    assert!(ledger.contains(&format!("auth/{}/", api_header.id.as_str())));
    assert!(!ledger.contains(api_header_secret));
    assert!(keychain.contains(api_header.secret_ref().unwrap().account()));

    keychain.set_unavailable(false);
    let retried = app.auth_list().await.unwrap();
    assert_eq!(retried.auth_configs.len(), 1);
    assert!(!keychain.contains(api_header.secret_ref().unwrap().account()));
    assert!(!cleanup_file.exists());

    // Secret values never reach workspace files.
    for secret in [
        bearer_secret,
        basic_secret,
        api_header_secret,
        "synthetic-extra-slot-value",
        "synthetic-must-not-store",
    ] {
        assert!(
            files_containing(&workspace_root, secret).is_empty(),
            "secret leaked into files under workspace"
        );
    }
}

#[tokio::test]
async fn request_save_validates_auth_ref_existence_and_injected_header_conflicts() {
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = compose_with_keychain(workspace_root, keychain).unwrap();
    app.workspace_open().await.unwrap();

    let bearer = create_auth(&app, "Bearer", bearer_spec()).await;
    let api_header = create_auth(
        &app,
        "Header Key",
        api_key_spec("X-Api-Key", ApiKeyLocation::Header),
    )
    .await;
    let api_query = create_auth(
        &app,
        "Query Key",
        api_key_spec("api_key", ApiKeyLocation::Query),
    )
    .await;

    let mut invalid_ref = draft("GET", "http://127.0.0.1:8787/echo");
    invalid_ref.auth_ref = Some("../auth-0123456789abcdef0123456789abcdef".into());
    let error = app.request_save(invalid_ref).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert_eq!(error.field_errors[0].field, "authRef");

    let mut dangling = draft("GET", "http://127.0.0.1:8787/echo");
    dangling.auth_ref = Some("auth-ffffffffffffffffffffffffffffffff".into());
    let error = app.request_save(dangling).await.unwrap_err();
    assert_eq!(error.code, error_codes::AUTH_NOT_FOUND);
    assert!(!error.retryable);

    // Empty authRef means "no authentication" and is normalized to absent.
    let mut no_auth = draft("GET", "http://127.0.0.1:8787/echo");
    no_auth.auth_ref = Some(String::new());
    let saved = app.request_save(no_auth).await.unwrap();
    assert_eq!(saved.auth_ref, None);

    // Bearer/Authorization conflict (case-insensitive) on enabled rows only.
    let mut conflict = draft("GET", "http://127.0.0.1:8787/echo");
    conflict.auth_ref = Some(bearer.id.as_str().into());
    conflict.headers = vec![
        KeyValue::enabled("Accept", "*/*"),
        KeyValue::enabled("authorization", "Bearer manual"),
        KeyValue {
            key: "Authorization".into(),
            value: "disabled".into(),
            enabled: false,
        },
    ];
    let error = app.request_save(conflict.clone()).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert_eq!(error.field_errors.len(), 1);
    assert_eq!(error.field_errors[0].field, "headers[1].value");
    assert_eq!(
        error.field_errors[0].message,
        apix_core::domain::AUTH_HEADER_CONFLICT_MESSAGE
    );
    assert!(!format!("{error:?}").contains("manual"));

    conflict.headers[1].enabled = false;
    let saved_conflict = app.request_save(conflict).await.unwrap();
    assert_eq!(saved_conflict.auth_ref.as_deref(), Some(bearer.id.as_str()));

    // API Key header conflict, while the query variant never conflicts with headers.
    let mut api_conflict = draft("GET", "http://127.0.0.1:8787/echo");
    api_conflict.auth_ref = Some(api_header.id.as_str().into());
    api_conflict.headers = vec![KeyValue::enabled("x-api-key", "manual")];
    let error = app.request_save(api_conflict.clone()).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert_eq!(error.field_errors[0].field, "headers[0].value");

    api_conflict.auth_ref = Some(api_query.id.as_str().into());
    let saved_query = app.request_save(api_conflict).await.unwrap();
    assert_eq!(saved_query.auth_ref.as_deref(), Some(api_query.id.as_str()));

    // Deleting a referenced config makes later saves fail with AUTH_NOT_FOUND.
    app.auth_delete(&bearer.id).await.unwrap();
    let mut after_delete = draft("GET", "http://127.0.0.1:8787/echo");
    after_delete.auth_ref = Some(bearer.id.as_str().into());
    let error = app.request_save(after_delete).await.unwrap_err();
    assert_eq!(error.code, error_codes::AUTH_NOT_FOUND);
}

#[tokio::test]
async fn execution_injects_bearer_basic_and_api_key_and_redacts_history_and_storage() {
    let (base, mut captured) = start_capture_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = compose_with_keychain(workspace_root.clone(), keychain.clone()).unwrap();
    app.workspace_open().await.unwrap();

    let bearer = create_auth(&app, "Bearer", bearer_spec()).await;
    let basic = create_auth(&app, "Basic", basic_spec("alice")).await;
    let api_header = create_auth(
        &app,
        "Header Key",
        api_key_spec("X-Custom-Key", ApiKeyLocation::Header),
    )
    .await;
    let api_query = create_auth(
        &app,
        "Query Key",
        api_key_spec("api_key", ApiKeyLocation::Query),
    )
    .await;

    let bearer_secret = "synthetic-bearer-exec-token";
    let basic_password = "synthetic-basic-exec-password";
    let header_secret = "synthetic-header-exec-value";
    let query_secret = "synthetic query&exec/value";
    app.auth_set_secret(&bearer.id, bearer_secret)
        .await
        .unwrap();
    app.auth_set_secret(&basic.id, basic_password)
        .await
        .unwrap();
    app.auth_set_secret(&api_header.id, header_secret)
        .await
        .unwrap();
    app.auth_set_secret(&api_query.id, query_secret)
        .await
        .unwrap();

    // Bearer
    let mut request = draft("GET", &format!("{base}/bearer"));
    request.auth_ref = Some(bearer.id.as_str().into());
    let (bearer_exec, events) = execute_to_terminal(&app, request).await;
    assert!(matches!(
        terminal(&events),
        ExecutionEventKind::Completed {
            status_code: 200,
            ..
        }
    ));
    let received = tokio::time::timeout(Duration::from_secs(5), captured.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(received.method, "GET");
    assert_eq!(received.target, "/bearer");
    assert_eq!(
        captured_header(&received, "authorization"),
        Some(format!("Bearer {bearer_secret}").as_str())
    );

    // Basic
    let mut request = draft("GET", &format!("{base}/basic"));
    request.auth_ref = Some(basic.id.as_str().into());
    let (basic_exec, events) = execute_to_terminal(&app, request).await;
    assert!(matches!(
        terminal(&events),
        ExecutionEventKind::Completed {
            status_code: 200,
            ..
        }
    ));
    let received = tokio::time::timeout(Duration::from_secs(5), captured.recv())
        .await
        .unwrap()
        .unwrap();
    let expected_basic = base64::engine::general_purpose::STANDARD
        .encode(format!("alice:{basic_password}").as_bytes());
    assert_eq!(
        captured_header(&received, "authorization"),
        Some(format!("Basic {expected_basic}").as_str())
    );

    // API Key header
    let mut request = draft("GET", &format!("{base}/header"));
    request.auth_ref = Some(api_header.id.as_str().into());
    let (header_exec, events) = execute_to_terminal(&app, request).await;
    assert!(matches!(
        terminal(&events),
        ExecutionEventKind::Completed {
            status_code: 200,
            ..
        }
    ));
    let received = tokio::time::timeout(Duration::from_secs(5), captured.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        captured_header(&received, "x-custom-key"),
        Some(header_secret)
    );
    assert!(captured_header(&received, "authorization").is_none());

    // API Key query appended after existing url/query rows and encoded.
    let mut request = draft("GET", &format!("{base}/query?page=1"));
    request.query = vec![KeyValue::enabled("sort", "a b")];
    request.auth_ref = Some(api_query.id.as_str().into());
    let (query_exec, events) = execute_to_terminal(&app, request).await;
    assert!(matches!(
        terminal(&events),
        ExecutionEventKind::Completed {
            status_code: 200,
            ..
        }
    ));
    let received = tokio::time::timeout(Duration::from_secs(5), captured.recv())
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        received.target,
        "/query?page=1&sort=a+b&api_key=synthetic+query%26exec%2Fvalue"
    );

    // History digests redact auth-injected headers, custom header names and query values.
    let history = app.history_list(None, Some(10)).await.unwrap();
    assert_eq!(history.items.len(), 4);
    let bearer_item = history
        .items
        .iter()
        .find(|item| item.execution_id == bearer_exec)
        .unwrap();
    let auth_header = bearer_item
        .request
        .headers
        .iter()
        .find(|header| header.key.eq_ignore_ascii_case("authorization"))
        .unwrap();
    assert_eq!(auth_header.value, "[REDACTED]");
    assert!(!format!("{:?}", bearer_item.request).contains(bearer_secret));

    let header_item = history
        .items
        .iter()
        .find(|item| item.execution_id == header_exec)
        .unwrap();
    let custom = header_item
        .request
        .headers
        .iter()
        .find(|header| header.key == "X-Custom-Key")
        .unwrap();
    assert_eq!(custom.value, "[REDACTED]");
    assert!(!format!("{:?}", header_item.request).contains(header_secret));

    let query_item = history
        .items
        .iter()
        .find(|item| item.execution_id == query_exec)
        .unwrap();
    assert!(query_item.request.url.contains("page=1"));
    assert!(query_item.request.url.contains("sort=a"));
    assert!(!query_item.request.url.contains("synthetic"));
    assert!(query_item.request.url.contains("REDACTED"));
    let basic_item = history
        .items
        .iter()
        .find(|item| item.execution_id == basic_exec)
        .unwrap();
    assert!(!format!("{:?}", basic_item.request).contains(&expected_basic));

    // Neither persisted workspace files (YAML/SQLite/blob) nor any response blob contain secrets.
    let mut secrets = vec![
        bearer_secret.to_owned(),
        basic_password.to_owned(),
        header_secret.to_owned(),
        query_secret.to_owned(),
        expected_basic.clone(),
    ];
    // The query value is percent/form encoded in the URL; check its encoded form too.
    secrets.push("synthetic+query%26exec%2Fvalue".to_owned());
    for secret in &secrets {
        assert!(
            files_containing(&workspace_root, secret).is_empty(),
            "secret leaked into persisted files: {secret}"
        );
    }
    for name in ["apix.sqlite3", "apix.sqlite3-wal"] {
        let path = workspace_root.join(".apix").join(name);
        if let Ok(bytes) = std::fs::read(&path) {
            let text = String::from_utf8_lossy(&bytes);
            for secret in &secrets {
                assert!(
                    !text.contains(secret.as_str()),
                    "history DB leaked a secret"
                );
            }
        }
    }
    for dir in ["authConfigs", "collections"] {
        let mut stack = vec![workspace_root.join(dir)];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|ext| ext.to_str()) == Some("yaml") {
                    let yaml = std::fs::read_to_string(&path).unwrap();
                    for secret in &secrets {
                        assert!(!yaml.contains(secret.as_str()), "YAML leaked a secret");
                    }
                    if dir.ends_with("authConfigs") {
                        assert!(yaml.contains("keychain://apix-rust/auth/"));
                    }
                }
            }
        }
    }
}

#[tokio::test]
async fn execution_auth_failures_abort_before_any_request_is_sent() {
    let (base, mut captured) = start_capture_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = compose_with_keychain(workspace_root, keychain.clone()).unwrap();
    app.workspace_open().await.unwrap();

    let bearer = create_auth(&app, "Bearer", bearer_spec()).await;

    // Missing secret -> SECRET_NOT_FOUND, nothing sent.
    let mut request = draft("GET", &format!("{base}/never"));
    request.auth_ref = Some(bearer.id.as_str().into());
    let (sink, _receiver) = sink_channel();
    let error = app
        .request_execute(request.clone(), sink)
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::SECRET_NOT_FOUND);
    assert!(!error.retryable);
    assert_eq!(error.message, "Secret was not found");

    // Keychain unavailable -> KEYCHAIN_UNAVAILABLE, nothing sent.
    app.auth_set_secret(&bearer.id, "synthetic-never-sent-value")
        .await
        .unwrap();
    keychain.set_unavailable(true);
    let (sink, _receiver) = sink_channel();
    let error = app
        .request_execute(request.clone(), sink)
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::KEYCHAIN_UNAVAILABLE);
    assert!(!error.retryable);
    keychain.set_unavailable(false);

    // Injected header conflict -> INVALID_INPUT located at the conflicting header, nothing sent.
    let mut conflict = request.clone();
    conflict.headers = vec![
        KeyValue::enabled("Accept", "*/*"),
        KeyValue::enabled("Authorization", "Bearer manual"),
    ];
    let (sink, _receiver) = sink_channel();
    let error = app.request_execute(conflict, sink).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert_eq!(error.field_errors[0].field, "headers[1].value");
    assert_eq!(
        error.field_errors[0].message,
        apix_core::domain::AUTH_HEADER_CONFLICT_MESSAGE
    );

    // Invalid and dangling authRef values fail before transport.
    let mut invalid_ref = request.clone();
    invalid_ref.auth_ref = Some("bad-auth-id".into());
    let (sink, _receiver) = sink_channel();
    let error = app.request_execute(invalid_ref, sink).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    assert_eq!(error.field_errors[0].field, "authRef");

    let mut dangling = request.clone();
    dangling.auth_ref = Some("auth-ffffffffffffffffffffffffffffffff".into());
    let (sink, _receiver) = sink_channel();
    let error = app.request_execute(dangling, sink).await.unwrap_err();
    assert_eq!(error.code, error_codes::AUTH_NOT_FOUND);

    // None of the failures reached the server.
    assert!(
        tokio::time::timeout(Duration::from_millis(300), captured.recv())
            .await
            .is_err(),
        "a request was sent despite auth failure"
    );
    let history = app.history_list(None, Some(10)).await.unwrap();
    assert!(history.items.is_empty());
}

#[tokio::test]
async fn auth_config_survives_restart_and_deleted_config_requires_secret_rewrite() {
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let (bearer_id, account) = {
        let app = compose_with_keychain(workspace_root.clone(), keychain.clone()).unwrap();
        app.workspace_open().await.unwrap();
        let bearer = create_auth(&app, "Bearer", bearer_spec()).await;
        app.auth_set_secret(&bearer.id, "synthetic-restart-value")
            .await
            .unwrap();
        let account = bearer.secret_ref().unwrap().account().to_owned();
        app.auth_delete(&bearer.id).await.unwrap();
        (bearer.id, account)
    };
    assert!(!keychain.contains(&account));

    // Simulate a fresh process with the same isolated workspace/keychain mocks.
    let app = compose_with_keychain(workspace_root, keychain.clone()).unwrap();
    app.workspace_open().await.unwrap();
    assert!(app.auth_list().await.unwrap().auth_configs.is_empty());
    let recreated = create_auth(&app, "Bearer", bearer_spec()).await;
    assert_ne!(recreated.id, bearer_id);
    let view = app
        .auth_list()
        .await
        .unwrap()
        .auth_configs
        .into_iter()
        .find(|view| view.config.id == recreated.id)
        .unwrap();
    assert!(
        !view.secret_configured,
        "a new config must not inherit old secrets"
    );
    let missing = app.auth_clear_secret(&recreated.id).await.unwrap();
    assert!(!missing.auth_configs[0].secret_configured);
}

fn env_secret_draft(
    id: &EnvironmentId,
    name: &str,
    base_revision: Option<&str>,
    variables: Vec<EnvironmentVariable>,
) -> EnvironmentDraft {
    EnvironmentDraft {
        id: id.clone(),
        name: name.to_owned(),
        variables,
        base_revision: base_revision.map(str::to_owned),
    }
}

fn secret_variable_spec(key: &str, enabled: bool) -> EnvironmentVariable {
    EnvironmentVariable {
        key: key.to_owned(),
        enabled,
        value_kind: apix_core::domain::EnvironmentVariableKind::Secret,
        value: None,
        secret_ref: None,
    }
}

#[tokio::test]
async fn environment_secret_variables_resolve_execute_redact_and_cleanup_lifecycle() {
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = compose_with_keychain(workspace_root.clone(), keychain.clone()).unwrap();
    app.workspace_open().await.unwrap();

    let created = app.environment_create("Secrets".into()).await.unwrap();
    let env_id = created.active_environment_id.clone().unwrap();
    let revision = created
        .environments
        .iter()
        .find(|env| env.id == env_id)
        .unwrap()
        .revision
        .clone();
    let (base, mut captured) = start_capture_server().await;
    let host = base.trim_start_matches("http://").to_owned();

    // Caller-supplied secretRef or plaintext for a secret variable is rejected.
    let env_id_struct = env_id.clone();
    let caller_value = EnvironmentVariable {
        key: "api_token".into(),
        enabled: true,
        value_kind: apix_core::domain::EnvironmentVariableKind::Secret,
        value: Some("caller-plaintext".into()),
        secret_ref: None,
    };
    let caller_ref = EnvironmentVariable {
        key: "api_token".into(),
        enabled: true,
        value_kind: apix_core::domain::EnvironmentVariableKind::Secret,
        value: None,
        secret_ref: Some(apix_core::domain::build_secret_ref(&env_id_struct, "other").unwrap()),
    };
    let error = app
        .environment_update(env_secret_draft(
            &env_id,
            "Secrets",
            Some(&revision),
            vec![caller_value, caller_ref],
        ))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    let fields: Vec<&str> = error
        .field_errors
        .iter()
        .map(|issue| issue.field.as_str())
        .collect();
    assert!(fields.contains(&"variables[0].value"));
    assert!(fields.contains(&"variables[1].secretRef"));

    // Save plain + secret rows (including a Unicode-named disabled secret row).
    let updated = app
        .environment_update(env_secret_draft(
            &env_id,
            "Secrets",
            Some(&revision),
            vec![
                EnvironmentVariable::plain("host", host.clone(), true),
                secret_variable_spec("api_token", true),
                secret_variable_spec("中文密钥", false),
            ],
        ))
        .await
        .unwrap();
    let env_view = updated
        .environments
        .iter()
        .find(|env| env.id == env_id)
        .unwrap();
    assert_eq!(env_view.variables.len(), 3);
    assert!(!env_view.variables[1].secret_configured);
    assert_eq!(env_view.variables[1].variable.value, None);
    let token_ref = env_view.variables[1]
        .variable
        .secret_ref
        .as_ref()
        .unwrap()
        .clone();
    assert_eq!(token_ref.account(), format!("env/{}/api_token", env_id.0));
    let unicode_ref = env_view.variables[2]
        .variable
        .secret_ref
        .as_ref()
        .unwrap()
        .clone();
    assert!(unicode_ref
        .account()
        .starts_with(&format!("env/{}/sha256-", env_id.0)));
    let env_yaml = std::fs::read_to_string(
        workspace_root
            .join("environments")
            .join(format!("{}.yaml", env_id.0)),
    )
    .unwrap();
    assert!(env_yaml.contains("valueKind: secret"));
    assert!(env_yaml.contains(token_ref.to_uri().as_str()));
    assert!(!env_yaml.contains("caller-plaintext"));
    // Secret rows never serialize a value key; the plain row keeps its value.
    let yaml_value: serde_yaml_ng::Value = serde_yaml_ng::from_str(&env_yaml).unwrap();
    let rows = yaml_value["variables"].as_sequence().unwrap();
    assert_eq!(rows[0]["key"], "host");
    assert_eq!(rows[0]["value"], host);
    assert!(rows[1].get("value").is_none());
    assert!(rows[2].get("value").is_none());

    // Secret set/clear validation errors.
    let bad_value = app
        .environment_set_secret(&env_id, "api_token", "line\nbreak")
        .await
        .unwrap_err();
    assert_eq!(bad_value.code, error_codes::INVALID_INPUT);
    assert_eq!(bad_value.field_errors[0].field, "value");
    let unknown_key = app
        .environment_set_secret(&env_id, "missing_key", "synthetic-value")
        .await
        .unwrap_err();
    assert_eq!(unknown_key.code, error_codes::INVALID_INPUT);
    assert_eq!(unknown_key.field_errors[0].field, "key");
    let plain_key = app
        .environment_set_secret(&env_id, "host", "synthetic-value")
        .await
        .unwrap_err();
    assert_eq!(plain_key.code, error_codes::INVALID_INPUT);
    assert_eq!(plain_key.field_errors[0].field, "key");
    let bad_env = app
        .environment_set_secret(&EnvironmentId("env-missing".into()), "api_token", "x")
        .await
        .unwrap_err();
    assert_eq!(bad_env.code, error_codes::ENVIRONMENT_NOT_FOUND);
    let bad_env_id = app
        .environment_set_secret(&EnvironmentId("../escape".into()), "api_token", "x")
        .await
        .unwrap_err();
    assert_eq!(bad_env_id.code, error_codes::INVALID_INPUT);

    // Write the keychain secret: list exposes only the boolean status, never plaintext.
    let secret_a = "synthetic-env-secret-A1";
    let configured = app
        .environment_set_secret(&env_id, "api_token", secret_a)
        .await
        .unwrap();
    let configured_view = configured
        .environments
        .iter()
        .find(|env| env.id == env_id)
        .unwrap();
    assert!(configured_view.variables[1].secret_configured);
    let configured_dto: apix_core::contract::EnvironmentListResponse = configured.clone().into();
    let wire = serde_json::to_string(&configured_dto).unwrap();
    assert!(!wire.contains(secret_a));
    assert!(!format!("{configured:?}").contains(secret_a));
    assert_eq!(keychain.get_secret(token_ref.account()).unwrap(), secret_a);

    // Resolve the secret through URL, query, header and body; server receives the value.
    let mut request = draft("POST", "http://{{host}}/echo?fromUrl={{api_token}}");
    request.query = vec![KeyValue::enabled("q", "{{api_token}}")];
    request.headers = vec![KeyValue::enabled("X-Token", "{{api_token}}")];
    request.body_kind = BodyKind::Raw;
    request.body = "body={{api_token}}".into();
    let saved = app.request_save(request.clone()).await.unwrap();
    assert!(saved.url.contains("{{api_token}}"));
    assert_eq!(saved.body, "body={{api_token}}");
    let (execution_id, events) = execute_to_terminal(&app, request.clone()).await;
    let received = tokio::time::timeout(Duration::from_secs(5), captured.recv())
        .await
        .expect("captured request")
        .expect("capture channel");
    assert!(received.target.contains(&format!("fromUrl={secret_a}")));
    assert!(received.target.contains(&format!("q={secret_a}")));
    assert_eq!(captured_header(&received, "x-token"), Some(secret_a));
    assert!(String::from_utf8_lossy(&received.body).contains(secret_a));
    assert!(!format!("{events:?}").contains(secret_a));
    assert!(!format!("{execution_id:?}").contains(secret_a));

    // History digest is redacted; no persisted workspace file contains the plaintext.
    let history = app.history_list(None, Some(10)).await.unwrap();
    let item = history
        .items
        .iter()
        .find(|item| item.execution_id == execution_id)
        .unwrap();
    assert!(!item.request.url.contains(secret_a));
    assert!(item.request.url.contains("REDACTED"));
    assert!(item
        .request
        .headers
        .iter()
        .all(|header| { header.key != "X-Token" || header.value == "[REDACTED]" }));
    assert!(!format!("{:?}", item).contains(secret_a));
    assert!(files_containing(&workspace_root, secret_a).is_empty());
    assert!(!env_yaml.contains(secret_a));

    // Missing / unavailable secrets block save and execute before sending or creating history.
    let history_before = history.items.len();
    app.environment_clear_secret(&env_id, "api_token")
        .await
        .unwrap();
    let cleared = app.environment_list().await.unwrap();
    assert!(
        !cleared
            .environments
            .iter()
            .find(|env| env.id == env_id)
            .unwrap()
            .variables[1]
            .secret_configured
    );
    // Clearing again is idempotent.
    app.environment_clear_secret(&env_id, "api_token")
        .await
        .unwrap();
    let missing_save = app.request_save(request.clone()).await.unwrap_err();
    assert_eq!(missing_save.code, error_codes::SECRET_NOT_FOUND);
    assert!(!missing_save.retryable);
    assert!(!format!("{missing_save:?}").contains("fromUrl"));
    let (sink, mut receiver) = sink_channel();
    let missing_execute = app
        .request_execute(request.clone(), sink)
        .await
        .unwrap_err();
    assert_eq!(missing_execute.code, error_codes::SECRET_NOT_FOUND);
    assert!(receiver.try_recv().is_err());
    assert!(captured.try_recv().is_err());
    assert_eq!(
        app.history_list(None, Some(50)).await.unwrap().items.len(),
        history_before
    );

    keychain.set_unavailable(true);
    let unavailable_list = app.environment_list().await.unwrap();
    assert!(
        !unavailable_list
            .environments
            .iter()
            .find(|env| env.id == env_id)
            .unwrap()
            .variables[1]
            .secret_configured
    );
    let unavailable_save = app.request_save(request.clone()).await.unwrap_err();
    assert_eq!(unavailable_save.code, error_codes::KEYCHAIN_UNAVAILABLE);
    let unavailable_execute = app
        .request_execute(request.clone(), sink_channel().0)
        .await
        .unwrap_err();
    assert_eq!(unavailable_execute.code, error_codes::KEYCHAIN_UNAVAILABLE);
    let unavailable_set = app
        .environment_set_secret(&env_id, "api_token", "synthetic-unavailable")
        .await
        .unwrap_err();
    assert_eq!(unavailable_set.code, error_codes::KEYCHAIN_UNAVAILABLE);
    keychain.set_unavailable(false);

    // Rename policy: old account is deleted; the renamed secret variable must be written again.
    app.environment_set_secret(&env_id, "api_token", secret_a)
        .await
        .unwrap();
    assert!(keychain.contains(token_ref.account()));
    let renamed = app
        .environment_update(env_secret_draft(
            &env_id,
            "Secrets",
            Some(&configured_view.revision),
            vec![
                EnvironmentVariable::plain("host", host.clone(), true),
                secret_variable_spec("api_key2", true),
            ],
        ))
        .await
        .unwrap();
    let renamed_view = renamed
        .environments
        .iter()
        .find(|env| env.id == env_id)
        .unwrap();
    assert!(!keychain.contains(token_ref.account()));
    assert!(!renamed_view.variables[1].secret_configured);
    assert!(files_containing(&workspace_root, secret_a).is_empty());
    let secret_b = "synthetic-env-secret-B2";
    app.environment_set_secret(&env_id, "api_key2", secret_b)
        .await
        .unwrap();
    let new_ref = apix_core::domain::build_secret_ref(&env_id, "api_key2").unwrap();
    assert!(keychain.contains(new_ref.account()));

    // Restart: secret state persists in the keychain (not in YAML) and still resolves.
    drop(app);
    let app = compose_with_keychain(workspace_root.clone(), keychain.clone()).unwrap();
    app.workspace_open().await.unwrap();
    let reloaded = app.environment_list().await.unwrap();
    assert!(
        reloaded
            .environments
            .iter()
            .find(|env| env.id == env_id)
            .unwrap()
            .variables[1]
            .secret_configured
    );
    assert!(files_containing(&workspace_root, secret_b).is_empty());
    let mut renamed_request = draft("GET", "http://{{host}}/echo?token={{api_key2}}");
    renamed_request.body_kind = BodyKind::None;
    let (sink2, mut receiver2) = sink_channel();
    let exec_id = app.request_execute(renamed_request, sink2).await.unwrap();
    let _ = collect_until_terminal(&mut receiver2).await;
    let received = tokio::time::timeout(Duration::from_secs(5), captured.recv())
        .await
        .expect("captured restart request")
        .expect("capture channel");
    assert!(received.target.contains(&format!("token={secret_b}")));
    let history = app.history_list(None, Some(10)).await.unwrap();
    let item = history
        .items
        .iter()
        .find(|item| item.execution_id == exec_id)
        .unwrap();
    assert!(!item.request.url.contains(secret_b));
    assert!(files_containing(&workspace_root, secret_b).is_empty());

    // Deleting the environment cascades to its keychain entries.
    let deleted = app.environment_delete(&env_id).await.unwrap();
    assert!(deleted.environments.iter().all(|env| env.id != env_id));
    assert!(!keychain.contains(new_ref.account()));

    // Cleanup failure writes a non-secret ledger record that retries on the next list call.
    let created2 = app.environment_create("Cleanup".into()).await.unwrap();
    let env2_id = created2.active_environment_id.clone().unwrap();
    let rev2 = created2
        .environments
        .iter()
        .find(|env| env.id == env2_id)
        .unwrap()
        .revision
        .clone();
    let secret_c = "synthetic-env-secret-C3";
    app.environment_update(env_secret_draft(
        &env2_id,
        "Cleanup",
        Some(&rev2),
        vec![secret_variable_spec("cleanup_token", true)],
    ))
    .await
    .unwrap();
    app.environment_set_secret(&env2_id, "cleanup_token", secret_c)
        .await
        .unwrap();
    let cleanup_ref = apix_core::domain::build_secret_ref(&env2_id, "cleanup_token").unwrap();
    keychain.set_unavailable(true);
    app.environment_delete(&env2_id).await.unwrap();
    assert!(keychain.contains(cleanup_ref.account()));
    let ledger_path = workspace_root.join(".apix").join("keychain-cleanup.json");
    let ledger = std::fs::read_to_string(&ledger_path).unwrap();
    assert!(ledger.contains(cleanup_ref.account()));
    assert!(ledger.contains(&format!("env/{}/", env2_id.0)));
    assert!(!ledger.contains(secret_c));
    // List still works while unavailable; ledger is retained.
    app.environment_list().await.unwrap();
    assert!(ledger_path.exists());
    keychain.set_unavailable(false);
    app.environment_list().await.unwrap();
    assert!(!keychain.contains(cleanup_ref.account()));
    assert!(!ledger_path.exists());
    assert!(files_containing(&workspace_root, secret_c).is_empty());
}
