//! B1: storage-stage fault injection for blob/history persistence and frozen invariants.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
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
    error_codes, AppError, BodyKind, CancelOutcomeKind, ExecutionEvent, ExecutionEventKind,
    ExecutionId, ExecutionRecord, ExecutionStatus, HistoryPage, RequestDraft, RequestHooks,
};
use apix_core::ports::{
    ApplicationDeps, BlobStore, BlobWriter, EventSink, HistoryRepository, IdGenerator,
};
use async_trait::async_trait;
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

async fn start_test_server() -> String {
    let (addr, _handle) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
    format!("http://{addr}")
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

/// Deterministic ids so a test can predict the next execution blob path.
struct SeqIds {
    counter: AtomicUsize,
}

impl SeqIds {
    fn new() -> Self {
        Self {
            counter: AtomicUsize::new(0),
        }
    }
}

impl IdGenerator for SeqIds {
    fn next_id(&self, prefix: &str) -> String {
        let value = self.counter.fetch_add(1, Ordering::SeqCst);
        format!("{prefix}-{value:032x}")
    }
}

#[derive(Clone, Copy)]
enum BlobFault {
    Create,
    WriteAfterPartial,
    Finish,
}

struct FaultyBlobStore {
    inner: FileBlobStore,
    fault: BlobFault,
}

struct FaultyBlobWriter {
    inner: Box<dyn BlobWriter>,
    write_fault: bool,
    finish_fault: bool,
    wrote_partial: bool,
}

#[async_trait]
impl BlobWriter for FaultyBlobWriter {
    async fn write_chunk(&mut self, chunk: &[u8]) -> Result<(), AppError> {
        if self.write_fault {
            if !self.wrote_partial {
                self.wrote_partial = true;
                if !chunk.is_empty() {
                    self.inner.write_chunk(&chunk[..1]).await?;
                }
            }
            return Err(AppError::storage("Injected blob write failure"));
        }
        self.inner.write_chunk(chunk).await
    }

    async fn finish(&mut self) -> Result<(), AppError> {
        if self.finish_fault {
            return Err(AppError::storage("Injected blob finish failure"));
        }
        self.inner.finish().await
    }
}

#[async_trait]
impl BlobStore for FaultyBlobStore {
    async fn create_blob(
        &self,
        execution_id: &ExecutionId,
    ) -> Result<(String, Box<dyn BlobWriter>), AppError> {
        if matches!(self.fault, BlobFault::Create) {
            return Err(AppError::storage("Injected blob create failure"));
        }
        let (blob_ref, writer) = self.inner.create_blob(execution_id).await?;
        Ok((
            blob_ref,
            Box::new(FaultyBlobWriter {
                inner: writer,
                write_fault: matches!(self.fault, BlobFault::WriteAfterPartial),
                finish_fault: matches!(self.fault, BlobFault::Finish),
                wrote_partial: false,
            }),
        ))
    }

    async fn size(&self, blob_ref: &str) -> Result<Option<u64>, AppError> {
        self.inner.size(blob_ref).await
    }

    async fn read_range(
        &self,
        blob_ref: &str,
        offset: u64,
        length: u64,
    ) -> Result<Option<Vec<u8>>, AppError> {
        self.inner.read_range(blob_ref, offset, length).await
    }

    async fn remove(&self, blob_ref: &str) -> Result<(), AppError> {
        self.inner.remove(blob_ref).await
    }
}

struct FaultyHistory {
    inner: SqliteHistoryRepository,
    fail_insert: bool,
}

#[async_trait]
impl HistoryRepository for FaultyHistory {
    async fn insert(&self, record: ExecutionRecord) -> Result<(), AppError> {
        if self.fail_insert {
            return Err(AppError::storage("Injected history insert failure"));
        }
        self.inner.insert(record).await
    }

    async fn list(&self, cursor: Option<&str>, limit: u32) -> Result<HistoryPage, AppError> {
        self.inner.list(cursor, limit).await
    }

    async fn get(&self, execution_id: &ExecutionId) -> Result<Option<ExecutionRecord>, AppError> {
        self.inner.get(execution_id).await
    }
}

fn blob_files(workspace_root: &Path) -> Vec<PathBuf> {
    let dir = workspace_root
        .join(".apix")
        .join("blobs")
        .join("executions");
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.file_name().to_string_lossy().ends_with(".bin"))
                .map(|entry| entry.path())
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

fn build_app(
    workspace_root: &Path,
    blobs: Arc<dyn BlobStore>,
    history: Arc<dyn HistoryRepository>,
) -> Application {
    let ids: Arc<dyn IdGenerator> = Arc::new(UuidGenerator);
    let workspace = Arc::new(FileWorkspaceRepository::new(
        workspace_root.to_path_buf(),
        Arc::clone(&ids),
    ));
    Application::new(ApplicationDeps {
        clock: Arc::new(SystemClock),
        ids,
        workspace,
        history,
        blobs,
        transport: Arc::new(ReqwestTransport::new().unwrap()),
        keychain: Arc::new(apix_adapters::keychain::MemoryKeychain::new()),
        dynamic: std::sync::Arc::new(apix_adapters::dynamic::SystemDynamicValues),
        import_parser: std::sync::Arc::new(apix_adapters::import::UnifiedImportParser),
        lifecycle_guard: None,
    })
}

async fn assert_storage_failure_invariants(
    app: &Application,
    workspace_root: &Path,
    execution_id: &ExecutionId,
    events: &[ExecutionEvent],
) {
    assert!(
        !events
            .iter()
            .any(|event| matches!(event.kind, ExecutionEventKind::Completed { .. })),
        "storage failure must never emit completed: {events:?}"
    );
    let ExecutionEventKind::Failed {
        error,
        body_size_bytes,
        ..
    } = &events.last().unwrap().kind
    else {
        panic!(
            "expected failed terminal, got {:?}",
            events.last().unwrap().kind
        );
    };
    assert_eq!(error.code, error_codes::STORAGE_ERROR);
    assert_eq!(*body_size_bytes, 0);

    let item = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| &item.execution_id == execution_id)
        .expect("history record for storage failure");
    assert_eq!(item.status, ExecutionStatus::TransportFailed);
    assert_eq!(item.error_code.as_deref(), Some(error_codes::STORAGE_ERROR));
    assert_eq!(item.blob_ref, None);
    assert_eq!(item.body_size_bytes, 0);
    assert!(item.error_message.is_some());

    let body_error = app
        .execution_read_body(execution_id, 0, 64)
        .await
        .unwrap_err();
    assert_eq!(body_error.code, error_codes::BODY_NOT_AVAILABLE);

    // Registry entry is cleaned up: repeated cancel is deterministically alreadyFinished.
    assert_eq!(
        app.request_cancel(execution_id).await.unwrap().outcome,
        CancelOutcomeKind::AlreadyFinished
    );
    assert_eq!(
        app.request_cancel(execution_id).await.unwrap().outcome,
        CancelOutcomeKind::AlreadyFinished
    );
    assert!(
        blob_files(workspace_root).is_empty(),
        "half-product blob files must be removed: {:?}",
        blob_files(workspace_root)
    );
}

#[tokio::test]
async fn blob_create_failure_has_single_failed_terminal_and_no_blob_reference() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let state_root = workspace_root.join(".apix");
    let history = Arc::new(SqliteHistoryRepository::open(state_root.join("apix.sqlite3")).unwrap());
    let blobs = Arc::new(FaultyBlobStore {
        inner: FileBlobStore::new(state_root.join("blobs")).unwrap(),
        fault: BlobFault::Create,
    });
    let app = build_app(&workspace_root, blobs, history);
    app.workspace_open().await.unwrap();

    let (execution_id, events) =
        execute_to_terminal(&app, draft("GET", &format!("{base}/ok"))).await;
    assert_storage_failure_invariants(&app, &workspace_root, &execution_id, &events).await;
    // Response metadata was emitted before storage failed; preview stays empty.
    let preview: String = events
        .iter()
        .filter_map(|event| match &event.kind {
            ExecutionEventKind::Preview { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(preview.is_empty());
}

#[tokio::test]
async fn blob_write_chunk_failure_discards_partial_blob_and_records_failed() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let state_root = workspace_root.join(".apix");
    let history = Arc::new(SqliteHistoryRepository::open(state_root.join("apix.sqlite3")).unwrap());
    let blobs = Arc::new(FaultyBlobStore {
        inner: FileBlobStore::new(state_root.join("blobs")).unwrap(),
        fault: BlobFault::WriteAfterPartial,
    });
    let app = build_app(&workspace_root, blobs, history);
    app.workspace_open().await.unwrap();

    let (execution_id, events) =
        execute_to_terminal(&app, draft("GET", &format!("{base}/ok"))).await;
    assert_storage_failure_invariants(&app, &workspace_root, &execution_id, &events).await;
}

#[tokio::test]
async fn blob_finish_failure_discards_blob_and_records_failed() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let state_root = workspace_root.join(".apix");
    let history = Arc::new(SqliteHistoryRepository::open(state_root.join("apix.sqlite3")).unwrap());
    let blobs = Arc::new(FaultyBlobStore {
        inner: FileBlobStore::new(state_root.join("blobs")).unwrap(),
        fault: BlobFault::Finish,
    });
    let app = build_app(&workspace_root, blobs, history);
    app.workspace_open().await.unwrap();

    let (execution_id, events) =
        execute_to_terminal(&app, draft("GET", &format!("{base}/ok"))).await;
    assert_storage_failure_invariants(&app, &workspace_root, &execution_id, &events).await;
}

#[tokio::test]
async fn history_insert_failure_reports_failed_leaves_orphan_blob_and_no_history_row() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let state_root = workspace_root.join(".apix");
    let history = Arc::new(FaultyHistory {
        inner: SqliteHistoryRepository::open(state_root.join("apix.sqlite3")).unwrap(),
        fail_insert: true,
    });
    let blobs = Arc::new(FileBlobStore::new(state_root.join("blobs")).unwrap());
    let app = build_app(&workspace_root, blobs, history);
    app.workspace_open().await.unwrap();

    let (execution_id, events) =
        execute_to_terminal(&app, draft("GET", &format!("{base}/ok"))).await;
    assert!(!events
        .iter()
        .any(|event| matches!(event.kind, ExecutionEventKind::Completed { .. })));
    let ExecutionEventKind::Failed { error, .. } = &events.last().unwrap().kind else {
        panic!("expected failed terminal");
    };
    assert_eq!(error.code, error_codes::STORAGE_ERROR);
    let item = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == execution_id);
    assert!(item.is_none(), "SQLite must not contain a record");
    // Registry was cleaned up and no history row exists: deterministic not-found behavior.
    assert_eq!(
        app.request_cancel(&execution_id).await.unwrap_err().code,
        error_codes::EXECUTION_NOT_FOUND
    );
    assert_eq!(
        app.execution_read_body(&execution_id, 0, 16)
            .await
            .unwrap_err()
            .code,
        error_codes::EXECUTION_NOT_FOUND
    );
    // The complete blob remains as an orphan for B2 startup cleanup to collect.
    let orphans = blob_files(&workspace_root);
    assert_eq!(orphans.len(), 1, "orphan blob should remain: {orphans:?}");
    assert!(fs::metadata(&orphans[0]).unwrap().len() > 0);
    assert_eq!(
        app.request_cancel(&execution_id).await.unwrap_err().code,
        error_codes::EXECUTION_NOT_FOUND
    );
}

#[tokio::test]
async fn real_file_blob_store_create_failure_when_target_path_is_a_directory() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let state_root = workspace_root.join(".apix");
    let history = Arc::new(SqliteHistoryRepository::open(state_root.join("apix.sqlite3")).unwrap());
    let blobs = Arc::new(FileBlobStore::new(state_root.join("blobs")).unwrap());
    let workspace_ids: Arc<dyn IdGenerator> = Arc::new(UuidGenerator);
    let workspace = Arc::new(FileWorkspaceRepository::new(
        workspace_root.clone(),
        workspace_ids,
    ));
    // Application-only ids are deterministic: the first execution id is exec-000...000.
    let app_ids: Arc<dyn IdGenerator> = Arc::new(SeqIds::new());
    let app = Application::new(ApplicationDeps {
        clock: Arc::new(SystemClock),
        ids: app_ids,
        workspace,
        history,
        blobs,
        transport: Arc::new(ReqwestTransport::new().unwrap()),
        keychain: Arc::new(apix_adapters::keychain::MemoryKeychain::new()),
        dynamic: std::sync::Arc::new(apix_adapters::dynamic::SystemDynamicValues),
        import_parser: std::sync::Arc::new(apix_adapters::import::UnifiedImportParser),
        lifecycle_guard: None,
    });
    app.workspace_open().await.unwrap();
    let blocked_path = state_root
        .join("blobs")
        .join("executions")
        .join("exec-00000000000000000000000000000000.bin");
    fs::create_dir_all(&blocked_path).unwrap();
    fs::write(blocked_path.join("not-a-blob.txt"), b"occupied").unwrap();

    let (execution_id, events) =
        execute_to_terminal(&app, draft("GET", &format!("{base}/ok"))).await;
    assert_eq!(execution_id.0, "exec-00000000000000000000000000000000");
    assert!(!events
        .iter()
        .any(|event| matches!(event.kind, ExecutionEventKind::Completed { .. })));
    let ExecutionEventKind::Failed {
        error,
        body_size_bytes,
        ..
    } = &events.last().unwrap().kind
    else {
        panic!("expected failed terminal");
    };
    assert_eq!(error.code, error_codes::STORAGE_ERROR);
    assert_eq!(*body_size_bytes, 0);
    let item = app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .into_iter()
        .find(|item| item.execution_id == execution_id)
        .unwrap();
    assert_eq!(item.status, ExecutionStatus::TransportFailed);
    assert_eq!(item.error_code.as_deref(), Some(error_codes::STORAGE_ERROR));
    assert_eq!(item.blob_ref, None);
    assert_eq!(item.body_size_bytes, 0);
    assert_eq!(
        app.execution_read_body(&execution_id, 0, 16)
            .await
            .unwrap_err()
            .code,
        error_codes::BODY_NOT_AVAILABLE
    );
    // The occupying directory is not ours and must not be deleted on create failure.
    assert!(blocked_path.is_dir());
    assert!(blocked_path.join("not-a-blob.txt").exists());
}

#[tokio::test]
async fn real_sqlite_insert_failure_via_trigger_leaves_no_row_and_orphan_blob() {
    let base = start_test_server().await;
    let temp = TempDir::new().unwrap();
    let workspace_root = temp.path().join("workspace");
    let state_root = workspace_root.join(".apix");
    let app = compose(workspace_root.clone()).unwrap();
    app.workspace_open().await.unwrap();

    // Force the real SQLite adapter insert to fail using a trigger on the real database.
    let db_path = state_root.join("apix.sqlite3");
    let blocker = rusqlite::Connection::open(&db_path).unwrap();
    blocker
        .execute_batch(
            "CREATE TRIGGER fail_history_insert BEFORE INSERT ON executions \
             BEGIN SELECT RAISE(ABORT, 'injected history insert failure'); END;",
        )
        .unwrap();

    let (execution_id, events) =
        execute_to_terminal(&app, draft("GET", &format!("{base}/ok"))).await;
    assert!(!events
        .iter()
        .any(|event| matches!(event.kind, ExecutionEventKind::Completed { .. })));
    let ExecutionEventKind::Failed {
        error,
        body_size_bytes,
        ..
    } = &events.last().unwrap().kind
    else {
        panic!("expected failed terminal");
    };
    assert_eq!(error.code, error_codes::STORAGE_ERROR);
    assert_eq!(*body_size_bytes, 0);
    assert!(app
        .history_list(None, Some(10))
        .await
        .unwrap()
        .items
        .iter()
        .all(|item| item.execution_id != execution_id));
    assert_eq!(
        app.request_cancel(&execution_id).await.unwrap_err().code,
        error_codes::EXECUTION_NOT_FOUND
    );
    assert_eq!(
        app.execution_read_body(&execution_id, 0, 16)
            .await
            .unwrap_err()
            .code,
        error_codes::EXECUTION_NOT_FOUND
    );
    let orphans = blob_files(&workspace_root);
    assert_eq!(orphans.len(), 1, "orphan blob should remain: {orphans:?}");
    drop(blocker);
}
