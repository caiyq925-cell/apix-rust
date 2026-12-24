//! B3: local-only HTTPS/TLS verification. All services bind loopback; no public network access.

use std::sync::Arc;
use std::time::Duration;

use apix_adapters::blob::FileBlobStore;
use apix_adapters::compose;
use apix_adapters::http::ReqwestTransport;
use apix_adapters::ids::UuidGenerator;
use apix_adapters::sqlite::SqliteHistoryRepository;
use apix_adapters::workspace::FileWorkspaceRepository;
use apix_core::adapters::SystemClock;
use apix_core::application::Application;
use apix_core::domain::{
    error_codes, BodyKind, ExecutionEvent, ExecutionEventKind, ExecutionId, ExecutionStatus,
    KeyValue, RequestDraft, RequestHooks,
};
use apix_core::ports::{ApplicationDeps, EventSink, HttpTransport, IdGenerator};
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

async fn execute_to_terminal(
    app: &Application,
    request: RequestDraft,
) -> (ExecutionId, Vec<ExecutionEvent>) {
    let (sender, mut receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(ChannelSink { sender });
    let execution_id = app.request_execute(request, sink).await.unwrap();
    let mut events = Vec::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(10), receiver.recv())
            .await
            .expect("timed out waiting for execution event")
            .expect("event channel closed before terminal");
        let terminal = matches!(
            event.kind,
            ExecutionEventKind::Completed { .. }
                | ExecutionEventKind::Failed { .. }
                | ExecutionEventKind::Cancelled { .. }
        );
        events.push(event);
        if terminal {
            return (execution_id, events);
        }
    }
}

fn app_with_transport(
    workspace_root: &std::path::Path,
    transport: Arc<dyn HttpTransport>,
) -> Application {
    let state_root = workspace_root.join(".apix");
    let ids: Arc<dyn IdGenerator> = Arc::new(UuidGenerator);
    let workspace = Arc::new(FileWorkspaceRepository::new(
        workspace_root.to_path_buf(),
        Arc::clone(&ids),
    ));
    let history = Arc::new(SqliteHistoryRepository::open(state_root.join("apix.sqlite3")).unwrap());
    let blobs = Arc::new(FileBlobStore::new(state_root.join("blobs")).unwrap());
    Application::new(ApplicationDeps {
        clock: Arc::new(SystemClock),
        ids,
        workspace,
        history,
        blobs,
        transport,
        keychain: Arc::new(apix_adapters::keychain::MemoryKeychain::new()),
        dynamic: std::sync::Arc::new(apix_adapters::dynamic::SystemDynamicValues),
        import_parser: std::sync::Arc::new(apix_adapters::import::UnifiedImportParser),
        lifecycle_guard: None,
    })
}

#[tokio::test]
async fn tls_server_rejects_non_loopback_bind_addresses() {
    for addr in ["0.0.0.0:0", "192.0.2.1:443", "[::]:0"] {
        let error = apix_test_server::bind_tls(addr).await.err().unwrap();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput, "{addr}");
    }
}

#[tokio::test]
async fn untrusted_tls_certificate_fails_with_sanitized_tls_error() {
    let (addr, _handle) = apix_test_server::bind_tls("127.0.0.1:0").await.unwrap();
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let app = compose(workspace_root.clone()).unwrap();
    app.workspace_open().await.unwrap();

    let secret_url = format!(
        "https://127.0.0.1:{}/ok?token=secret-token-123&key=api-key-456",
        addr.port()
    );
    let mut request = draft("GET", &secret_url);
    request.headers = vec![
        KeyValue::enabled("Authorization", "Bearer top-secret-bearer"),
        KeyValue::enabled("Cookie", "session=secret-cookie"),
    ];
    let (execution_id, events) = execute_to_terminal(&app, request).await;

    // Only Started then Failed; no metadata/preview/completed, preview and body stay empty.
    assert_eq!(events.len(), 2, "unexpected events: {events:?}");
    assert!(matches!(events[0].kind, ExecutionEventKind::Started));
    let ExecutionEventKind::Failed { error, .. } = &events[1].kind else {
        panic!("expected failed terminal, got {:?}", events[1].kind);
    };
    assert_eq!(error.code, error_codes::TLS_ERROR);
    assert!(!error.retryable);
    assert_eq!(error.message, "TLS handshake failed");
    let dto_events: Vec<apix_core::contract::ExecutionEvent> =
        events.iter().cloned().map(Into::into).collect();
    let serialized_events = serde_json::to_string(&dto_events).unwrap();
    let debug_events = serialized_events;
    for secret in [
        "secret-token-123",
        "api-key-456",
        "top-secret-bearer",
        "secret-cookie",
        "UnknownIssuer",
        "certificate",
        "Unknown CA",
    ] {
        assert!(
            !debug_events.contains(secret),
            "execution events leaked {secret}: {debug_events}"
        );
    }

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
    assert_eq!(item.error_code.as_deref(), Some(error_codes::TLS_ERROR));
    assert_eq!(item.error_message.as_deref(), Some("TLS handshake failed"));
    assert_eq!(item.blob_ref, None);
    assert_eq!(item.body_size_bytes, 0);
    let history_dto: apix_core::contract::HistoryItem = item.clone().into();
    let serialized_item = serde_json::to_string(&history_dto).unwrap();
    for secret in [
        "secret-token-123",
        "api-key-456",
        "top-secret-bearer",
        "secret-cookie",
        "certificate",
        "UnknownIssuer",
    ] {
        assert!(
            !serialized_item.contains(secret),
            "history item leaked {secret}: {serialized_item}"
        );
    }
    assert!(item.request.url.contains("REDACTED"));

    let body_error = app
        .execution_read_body(&execution_id, 0, 64)
        .await
        .unwrap_err();
    assert_eq!(body_error.code, error_codes::BODY_NOT_AVAILABLE);

    let blob_dir = workspace_root
        .join(".apix")
        .join("blobs")
        .join("executions");
    let entries: Vec<_> = std::fs::read_dir(&blob_dir).unwrap().flatten().collect();
    assert!(
        entries.is_empty(),
        "TLS failure must not create blob files: {entries:?}"
    );
}

#[tokio::test]
async fn test_root_ca_seam_enables_https_streaming_and_paged_body_reads() {
    let (addr, _handle) = apix_test_server::bind_tls("127.0.0.1:0").await.unwrap();
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let transport = Arc::new(
        ReqwestTransport::with_test_root_certificate_der(apix_test_server::TEST_CA_CERT_DER)
            .unwrap(),
    );
    let app = app_with_transport(&workspace_root, transport);
    app.workspace_open().await.unwrap();

    let base = format!("https://127.0.0.1:{}", addr.port());
    let (execution_id, events) =
        execute_to_terminal(&app, draft("GET", &format!("{base}/ok"))).await;
    assert!(matches!(
        events.last().unwrap().kind,
        ExecutionEventKind::Completed {
            status_code: 200,
            ..
        }
    ));
    let item = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == execution_id)
        .unwrap();
    assert_eq!(item.status, ExecutionStatus::Success);
    assert_eq!(item.http_status, Some(200));
    assert!(item.blob_ref.is_some());
    let slice = app
        .execution_read_body(&execution_id, 0, 1024)
        .await
        .unwrap();
    assert!(String::from_utf8_lossy(&slice.data).contains("apix-test-server"));

    // Large HTTPS body: streaming persistence + bounded preview + paged blob reads.
    let (large_id, large_events) =
        execute_to_terminal(&app, draft("GET", &format!("{base}/large?bytes=200000"))).await;
    assert!(matches!(
        large_events.last().unwrap().kind,
        ExecutionEventKind::Completed {
            status_code: 200,
            body_size_bytes: 200_000,
            ..
        }
    ));
    let large_item = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == large_id)
        .unwrap();
    assert_eq!(large_item.status, ExecutionStatus::Success);
    assert_eq!(large_item.body_size_bytes, 200_000);
    assert!(large_item.blob_ref.is_some());
    let first = app.execution_read_body(&large_id, 0, 65_536).await.unwrap();
    assert_eq!(first.data.len(), 65_536);
    assert!(!first.eof);
    let second = app
        .execution_read_body(&large_id, 65_536, 65_536)
        .await
        .unwrap();
    assert_eq!(second.data.len(), 65_536);
    let last = app
        .execution_read_body(&large_id, 200_000 - 65_536, 65_536)
        .await
        .unwrap();
    assert_eq!(last.data.len(), 65_536);
    assert!(last.eof);
}

#[tokio::test]
async fn https_connection_refused_and_timeout_are_not_tls_errors() {
    // Reserve then drop a loopback port so a plain TCP connect is refused.
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let closed_addr = listener.local_addr().unwrap();
    drop(listener);

    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let app = compose(workspace_root).unwrap();
    app.workspace_open().await.unwrap();
    let (_, events) =
        execute_to_terminal(&app, draft("GET", &format!("https://{closed_addr}/ok"))).await;
    let ExecutionEventKind::Failed { error, .. } = &events.last().unwrap().kind else {
        panic!("expected failed terminal");
    };
    assert_eq!(error.code, error_codes::CONNECT_FAILED);

    // Trusted local TLS server that stalls headers: timeout stays TIMEOUT.
    let (addr, _handle) = apix_test_server::bind_tls("127.0.0.1:0").await.unwrap();
    let temp2 = TempDir::new().unwrap();
    let workspace_root2 = temp2.path().join("workspace");
    let transport = Arc::new(
        ReqwestTransport::with_test_root_certificate_der(apix_test_server::TEST_CA_CERT_DER)
            .unwrap(),
    );
    let app2 = app_with_transport(&workspace_root2, transport);
    app2.workspace_open().await.unwrap();
    let mut slow = draft(
        "GET",
        &format!("https://127.0.0.1:{}/hang-headers", addr.port()),
    );
    slow.timeout_ms = 250;
    let (_, slow_events) = execute_to_terminal(&app2, slow).await;
    let ExecutionEventKind::Failed { error, .. } = &slow_events.last().unwrap().kind else {
        panic!("expected failed terminal");
    };
    assert_eq!(error.code, error_codes::TIMEOUT);
    assert!(error.retryable);
}
