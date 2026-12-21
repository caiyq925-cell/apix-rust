use std::sync::{Arc, Mutex};
use std::time::Duration;

use apix_adapters::blob::FileBlobStore;
use apix_adapters::compose;
use apix_adapters::ids::UuidGenerator;
use apix_adapters::sqlite::SqliteHistoryRepository;
use apix_adapters::workspace::FileWorkspaceRepository;
use apix_core::adapters::SystemClock;
use apix_core::application::Application;
use apix_core::domain::{
    error_codes, limits, AppError, BodyKind, CancelOutcomeKind, ExecutionEvent, ExecutionEventKind,
    ExecutionId, ExecutionStatus, KeyValue, RequestDraft, RequestHooks,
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
        method: method.to_owned(),
        url: url.to_owned(),
        query: vec![],
        headers: vec![],
        body_kind: BodyKind::None,
        body: String::new(),
        hooks: RequestHooks::default(),
        timeout_ms: 5_000,
        base_revision: None,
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

    let mut invalid = draft("post", "ftp://example.test");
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
