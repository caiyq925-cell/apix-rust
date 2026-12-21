//! Application use cases: workspace, save, execute, cancel, history and body reads.
//! This layer works only with domain models and ports; it never touches IPC DTOs,
//! Tauri, SQLite or reqwest directly.

use std::collections::HashMap;
use std::sync::Arc;

use futures_util::StreamExt;
use tokio::sync::{watch, Mutex};
use tokio::time::Instant;

use crate::domain::limits;
use crate::domain::{
    self, error_codes, AppError, BodySlice, CancelOutcomeKind, CancelResult, ExecutionEvent,
    ExecutionEventKind, ExecutionId, ExecutionRecord, ExecutionStatus, FieldIssue, HistoryPage,
    KeyValue, RequestDefinition, RequestDraft, RequestId, Timestamp, WorkspaceView,
};
use crate::execution::{prepare_snapshot, ExecutionSnapshot, PreviewState};
use crate::ports::{
    ApplicationDeps, BlobWriter, Clock, EventSink, TransportError, TransportRequest,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Health {
    pub timestamp: Timestamp,
}

pub fn health(clock: &impl Clock) -> Health {
    Health {
        timestamp: clock.now(),
    }
}

#[derive(Clone)]
pub struct Application {
    inner: Arc<Inner>,
}

struct Inner {
    deps: ApplicationDeps,
    registry: Mutex<Registry>,
}

#[derive(Default)]
struct Registry {
    entries: HashMap<String, ActiveExecution>,
}

struct ActiveExecution {
    cancel: CancelFlag,
    state: ActiveState,
    blob_ref: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveState {
    Running,
    Cancelling,
    Finished,
}

#[derive(Clone)]
struct CancelFlag {
    sender: Arc<watch::Sender<bool>>,
}

impl CancelFlag {
    fn pair() -> (Self, watch::Receiver<bool>) {
        let (sender, receiver) = watch::channel(false);
        (
            Self {
                sender: Arc::new(sender),
            },
            receiver,
        )
    }

    fn cancel(&self) {
        let _ = self.sender.send(true);
    }
}

async fn wait_cancel(mut receiver: watch::Receiver<bool>) {
    if *receiver.borrow() {
        return;
    }
    loop {
        if receiver.changed().await.is_err() {
            return;
        }
        if *receiver.borrow() {
            return;
        }
    }
}

impl Application {
    pub fn new(deps: ApplicationDeps) -> Self {
        Self {
            inner: Arc::new(Inner {
                deps,
                registry: Mutex::new(Registry::default()),
            }),
        }
    }

    pub async fn workspace_open(&self) -> Result<WorkspaceView, AppError> {
        self.inner.deps.workspace.open().await
    }

    pub async fn request_load(&self, id: &str) -> Result<RequestDefinition, AppError> {
        if !domain::is_safe_local_id(id) || !id.starts_with("req-") {
            return Err(AppError::validation(
                "Invalid request id",
                vec![FieldIssue::new("requestId", "Invalid request identifier")],
            ));
        }
        self.inner
            .deps
            .workspace
            .load_request(&RequestId(id.to_owned()))
            .await
    }

    pub async fn request_save(&self, draft: RequestDraft) -> Result<RequestDefinition, AppError> {
        let issues = domain::validate_save_draft(&draft);
        if !issues.is_empty() {
            return Err(AppError::validation("Request validation failed", issues));
        }
        self.inner.deps.workspace.save_request(draft).await
    }

    /// Validates and snapshots synchronously, registers cancellation, then returns immediately.
    pub async fn request_execute(
        &self,
        draft: RequestDraft,
        sink: Arc<dyn EventSink>,
    ) -> Result<ExecutionId, AppError> {
        let execution_id = ExecutionId(self.inner.deps.ids.next_id("exec"));
        let created_at = self.inner.deps.clock.now();
        let snapshot = prepare_snapshot(&draft, execution_id.clone(), created_at)?;
        let (flag, receiver) = CancelFlag::pair();
        {
            let mut registry = self.inner.registry.lock().await;
            registry.entries.insert(
                execution_id.as_str().to_owned(),
                ActiveExecution {
                    cancel: flag,
                    state: ActiveState::Running,
                    blob_ref: None,
                },
            );
        }
        let application = self.clone();
        tokio::spawn(async move {
            application.run_execution(snapshot, sink, receiver).await;
        });
        Ok(execution_id)
    }

    pub async fn request_cancel(
        &self,
        execution_id: &ExecutionId,
    ) -> Result<CancelResult, AppError> {
        if !domain::is_safe_local_id(execution_id.as_str()) {
            return Err(AppError::validation(
                "Invalid execution id",
                vec![FieldIssue::new(
                    "executionId",
                    "Invalid execution identifier",
                )],
            ));
        }
        {
            let mut registry = self.inner.registry.lock().await;
            if let Some(entry) = registry.entries.get_mut(execution_id.as_str()) {
                let outcome = match entry.state {
                    ActiveState::Running => {
                        entry.state = ActiveState::Cancelling;
                        entry.cancel.cancel();
                        CancelOutcomeKind::Requested
                    }
                    ActiveState::Cancelling => CancelOutcomeKind::AlreadyRequested,
                    ActiveState::Finished => CancelOutcomeKind::AlreadyFinished,
                };
                return Ok(CancelResult {
                    execution_id: execution_id.clone(),
                    outcome,
                });
            }
        }
        match self.inner.deps.history.get(execution_id).await? {
            Some(_) => Ok(CancelResult {
                execution_id: execution_id.clone(),
                outcome: CancelOutcomeKind::AlreadyFinished,
            }),
            None => Err(AppError::new(
                error_codes::EXECUTION_NOT_FOUND,
                "Execution was not found",
                false,
            )),
        }
    }

    pub async fn execution_read_body(
        &self,
        execution_id: &ExecutionId,
        offset: u64,
        length: u64,
    ) -> Result<BodySlice, AppError> {
        if !domain::is_safe_local_id(execution_id.as_str())
            || !execution_id.as_str().starts_with("exec-")
        {
            return Err(AppError::validation(
                "Invalid execution id",
                vec![FieldIssue::new(
                    "executionId",
                    "Invalid execution identifier",
                )],
            ));
        }
        if length == 0 || length > limits::BODY_PAGE_MAX_BYTES {
            return Err(AppError::validation(
                "Invalid body page length",
                vec![FieldIssue::new(
                    "length",
                    format!(
                        "length must be between 1 and {}",
                        limits::BODY_PAGE_MAX_BYTES
                    ),
                )],
            ));
        }

        let active_blob = {
            let registry = self.inner.registry.lock().await;
            registry
                .entries
                .get(execution_id.as_str())
                .map(|entry| entry.blob_ref.clone())
        };
        let blob_ref = match active_blob {
            Some(Some(blob_ref)) => blob_ref,
            Some(None) => {
                return Err(AppError::new(
                    error_codes::BODY_NOT_AVAILABLE,
                    "Response body is not available yet",
                    true,
                ));
            }
            None => match self.inner.deps.history.get(execution_id).await? {
                Some(record) => match record.blob_ref {
                    Some(blob_ref) => blob_ref,
                    None => {
                        return Err(AppError::new(
                            error_codes::BODY_NOT_AVAILABLE,
                            "Execution has no persisted body",
                            false,
                        ));
                    }
                },
                None => {
                    return Err(AppError::new(
                        error_codes::EXECUTION_NOT_FOUND,
                        "Execution was not found",
                        false,
                    ));
                }
            },
        };

        let total = match self.inner.deps.blobs.size(&blob_ref).await? {
            Some(size) => size,
            None => {
                return Err(AppError::new(
                    error_codes::BODY_NOT_AVAILABLE,
                    "Response body is not available",
                    false,
                ));
            }
        };
        if offset > total {
            return Err(AppError::new(
                error_codes::RANGE_OUT_OF_BOUNDS,
                "Requested offset is beyond the response body",
                false,
            )
            .with_detail("totalBytes", total.to_string()));
        }
        let available = total - offset;
        let to_read = length.min(available);
        let data = if to_read == 0 {
            Vec::new()
        } else {
            match self
                .inner
                .deps
                .blobs
                .read_range(&blob_ref, offset, to_read)
                .await?
            {
                Some(data) => data,
                None => {
                    return Err(AppError::new(
                        error_codes::BODY_NOT_AVAILABLE,
                        "Response body is not available",
                        false,
                    ));
                }
            }
        };
        let returned = data.len() as u64;
        let eof = offset.saturating_add(returned) >= total;
        let utf8_valid = std::str::from_utf8(&data).is_ok();
        Ok(BodySlice {
            execution_id: execution_id.clone(),
            offset,
            data,
            total_bytes: total,
            eof,
            utf8_valid,
        })
    }

    pub async fn history_list(
        &self,
        cursor: Option<String>,
        limit: Option<u32>,
    ) -> Result<HistoryPage, AppError> {
        let limit = limit.unwrap_or(limits::DEFAULT_HISTORY_PAGE_SIZE);
        if limit == 0 || limit > limits::MAX_HISTORY_PAGE_SIZE {
            return Err(AppError::validation(
                "History page size is out of range",
                vec![FieldIssue::new(
                    "limit",
                    format!(
                        "limit must be between 1 and {}",
                        limits::MAX_HISTORY_PAGE_SIZE
                    ),
                )],
            ));
        }
        self.inner.deps.history.list(cursor.as_deref(), limit).await
    }

    async fn run_execution(
        &self,
        snapshot: ExecutionSnapshot,
        sink: Arc<dyn EventSink>,
        cancel_receiver: watch::Receiver<bool>,
    ) {
        let start = Instant::now();
        let deadline = start + snapshot.timeout();
        let mut emitter = Emitter {
            sink,
            clock: self.inner.deps.clock.clone(),
            execution_id: snapshot.execution_id().clone(),
            sequence: 0,
        };
        emitter.emit(ExecutionEventKind::Started);
        // Pre-hook is reserved and disabled: script text is never interpreted or executed.
        debug_assert!(!snapshot.pre_hook().enabled());

        let transport_request = TransportRequest {
            method: snapshot.method().to_owned(),
            url: snapshot.url().to_owned(),
            headers: snapshot
                .headers()
                .iter()
                .map(|header| (header.key.clone(), header.value.clone()))
                .collect(),
            body: snapshot.body().map(<[u8]>::to_vec),
        };

        let response = {
            let send = self.inner.deps.transport.send(transport_request);
            tokio::pin!(send);
            tokio::select! {
                biased;
                _ = wait_cancel(cancel_receiver.clone()) => {
                    let outcome = RunOutcome::cancelled(elapsed_ms(start), None, 0, None, false, false);
                    self.finish_execution(&snapshot, &mut emitter, outcome).await;
                    return;
                }
                _ = tokio::time::sleep_until(deadline) => {
                    let error = AppError::new(error_codes::TIMEOUT, "Request timed out", true);
                    let outcome = RunOutcome::failed(elapsed_ms(start), None, 0, None, false, false, error);
                    self.finish_execution(&snapshot, &mut emitter, outcome).await;
                    return;
                }
                result = &mut send => match result {
                    Ok(response) => response,
                    Err(error) => {
                        let app_error = AppError::new(error.code, error.message, error.retryable);
                        let outcome = RunOutcome::failed(
                            elapsed_ms(start), None, 0, None, false, false, app_error,
                        );
                        self.finish_execution(&snapshot, &mut emitter, outcome).await;
                        return;
                    }
                }
            }
        };

        let status_code = response.status;
        let response_headers: Vec<KeyValue> = response
            .headers
            .iter()
            .map(|(key, value)| KeyValue::enabled(key.clone(), value.clone()))
            .collect();
        emitter.emit(ExecutionEventKind::ResponseMetadata {
            status_code,
            headers: response_headers,
        });

        let mut blob = match self
            .inner
            .deps
            .blobs
            .create_blob(snapshot.execution_id())
            .await
        {
            Ok((blob_ref, writer)) => {
                let mut registry = self.inner.registry.lock().await;
                if let Some(entry) = registry.entries.get_mut(snapshot.execution_id().as_str()) {
                    entry.blob_ref = Some(blob_ref.clone());
                }
                BlobHandle {
                    writer,
                    blob_ref,
                    size: 0,
                }
            }
            Err(_) => {
                let error = AppError::storage("Failed to create response body storage");
                let outcome = RunOutcome::failed(
                    elapsed_ms(start),
                    Some(status_code),
                    0,
                    None,
                    false,
                    false,
                    error,
                );
                self.finish_execution(&snapshot, &mut emitter, outcome)
                    .await;
                return;
            }
        };

        let mut preview =
            PreviewState::new(limits::PREVIEW_LIMIT_BYTES, limits::PREVIEW_EVENT_MAX_BYTES);
        let mut last_progress_bytes: u64 = 0;
        let mut last_progress_at = Instant::now();
        let mut body_stream = response.body;
        let mut stop = loop {
            let next = tokio::select! {
                biased;
                _ = wait_cancel(cancel_receiver.clone()) => {
                    break LoopStop::Cancelled;
                }
                _ = tokio::time::sleep_until(deadline) => {
                    break LoopStop::Timeout;
                }
                item = body_stream.next() => item,
            };
            match next {
                None => break LoopStop::Completed,
                Some(Ok(chunk)) => {
                    if chunk.is_empty() {
                        continue;
                    }
                    if blob.writer.write_chunk(&chunk).await.is_err() {
                        break LoopStop::StorageError;
                    }
                    blob.size = blob.size.saturating_add(chunk.len() as u64);
                    for update in preview.push_chunk(&chunk) {
                        emitter.emit(ExecutionEventKind::Preview {
                            text: update.text,
                            truncated: update.truncated,
                            invalid_utf8: update.invalid_utf8,
                        });
                    }
                    let now = Instant::now();
                    let elapsed_since_progress =
                        u64::try_from(now.duration_since(last_progress_at).as_millis())
                            .unwrap_or(u64::MAX);
                    if blob.size.saturating_sub(last_progress_bytes) >= limits::PROGRESS_STEP_BYTES
                        || elapsed_since_progress >= limits::PROGRESS_INTERVAL_MS
                    {
                        emitter.emit(ExecutionEventKind::Progress {
                            received_bytes: blob.size,
                        });
                        last_progress_bytes = blob.size;
                        last_progress_at = now;
                    }
                }
                Some(Err(error)) => break LoopStop::TransportError(error),
            }
        };

        let preview_updates = if matches!(stop, LoopStop::Cancelled) {
            preview.abandon_pending()
        } else {
            preview.finish()
        };
        for update in preview_updates {
            emitter.emit(ExecutionEventKind::Preview {
                text: update.text,
                truncated: update.truncated,
                invalid_utf8: update.invalid_utf8,
            });
        }

        let blob_finish_failed = blob.writer.finish().await.is_err();
        if blob_finish_failed {
            // Any storage-stage failure (including finish on an otherwise cancelled/timeout
            // stream) is terminal `failed`/`STORAGE_ERROR`; it must never be reported as
            // completed/cancelled with an unreadable blob reference.
            stop = LoopStop::StorageError;
        }
        // Post-hook is reserved and disabled: no script execution after the stream.
        debug_assert!(!snapshot.post_hook().enabled());

        let duration_ms = elapsed_ms(start);
        let preview_truncated = preview.truncated();
        let preview_invalid_utf8 = preview.invalid_utf8();
        let outcome = if matches!(stop, LoopStop::StorageError) {
            // Discard the half-product blob and clear any active reference so no consumer can
            // observe a dangling or partial blob after a storage failure.
            {
                let mut registry = self.inner.registry.lock().await;
                if let Some(entry) = registry.entries.get_mut(snapshot.execution_id().as_str()) {
                    entry.blob_ref = None;
                }
            }
            let BlobHandle {
                writer,
                blob_ref,
                size: _,
            } = blob;
            drop(writer);
            let _ = self.inner.deps.blobs.remove(&blob_ref).await;
            let error = AppError::storage("Failed to persist response body");
            RunOutcome::failed(
                duration_ms,
                Some(status_code),
                0,
                None,
                preview_truncated,
                preview_invalid_utf8,
                error,
            )
        } else {
            let body_size_bytes = blob.size;
            let blob_ref = Some(blob.blob_ref.clone());
            match stop {
                LoopStop::Completed => {
                    let status = if (200..300).contains(&status_code) {
                        ExecutionStatus::Success
                    } else {
                        ExecutionStatus::HttpError
                    };
                    RunOutcome::completed(
                        status,
                        Some(status_code),
                        duration_ms,
                        body_size_bytes,
                        blob_ref,
                        preview_truncated,
                        preview_invalid_utf8,
                    )
                }
                LoopStop::Cancelled => RunOutcome::cancelled(
                    duration_ms,
                    Some(status_code),
                    body_size_bytes,
                    blob_ref,
                    preview_truncated,
                    preview_invalid_utf8,
                ),
                LoopStop::Timeout => {
                    let error = AppError::new(error_codes::TIMEOUT, "Request timed out", true);
                    RunOutcome::failed(
                        duration_ms,
                        Some(status_code),
                        body_size_bytes,
                        blob_ref,
                        preview_truncated,
                        preview_invalid_utf8,
                        error,
                    )
                }
                LoopStop::TransportError(error) => {
                    let app_error = AppError::new(error.code, error.message, error.retryable);
                    RunOutcome::failed(
                        duration_ms,
                        Some(status_code),
                        body_size_bytes,
                        blob_ref,
                        preview_truncated,
                        preview_invalid_utf8,
                        app_error,
                    )
                }
                LoopStop::StorageError => unreachable!("storage failure handled above"),
            }
        };
        self.finish_execution(&snapshot, &mut emitter, outcome)
            .await;
    }

    async fn finish_execution(
        &self,
        snapshot: &ExecutionSnapshot,
        emitter: &mut Emitter,
        outcome: RunOutcome,
    ) {
        let execution_id = snapshot.execution_id();
        {
            let mut registry = self.inner.registry.lock().await;
            if let Some(entry) = registry.entries.get_mut(execution_id.as_str()) {
                entry.state = ActiveState::Finished;
                entry.blob_ref = outcome.blob_ref.clone();
            }
        }

        let digest = domain::request_digest(snapshot.method(), snapshot.url(), snapshot.headers());
        let record = ExecutionRecord {
            execution_id: execution_id.clone(),
            request_id: snapshot.request_id().cloned(),
            request: digest,
            status: outcome.status,
            http_status: outcome.http_status,
            error_code: outcome.error_code.clone(),
            error_message: outcome.error_message.clone(),
            started_at: snapshot.created_at(),
            finished_at: self.inner.deps.clock.now(),
            duration_ms: outcome.duration_ms,
            body_size_bytes: outcome.body_size_bytes,
            blob_ref: outcome.blob_ref.clone(),
            preview_truncated: outcome.preview_truncated,
        };

        let history_result = self.inner.deps.history.insert(record).await;
        let terminal_kind = match history_result {
            Ok(()) => outcome.into_event_kind(),
            Err(_) => ExecutionEventKind::Failed {
                // No durable history row (and therefore no readable body) exists: the terminal
                // event must not claim a persisted body size. The completed blob is left for
                // startup orphan cleanup (B2).
                error: AppError::storage("Failed to persist execution metadata"),
                duration_ms: outcome.duration_ms,
                body_size_bytes: 0,
                http_status: outcome.http_status,
                preview_truncated: outcome.preview_truncated,
                preview_invalid_utf8: outcome.preview_invalid_utf8,
            },
        };
        emitter.emit(terminal_kind);
        self.inner
            .registry
            .lock()
            .await
            .entries
            .remove(execution_id.as_str());
    }
}

struct Emitter {
    sink: Arc<dyn EventSink>,
    clock: Arc<dyn Clock>,
    execution_id: ExecutionId,
    sequence: u64,
}

impl Emitter {
    fn emit(&mut self, kind: ExecutionEventKind) {
        self.sequence += 1;
        let event = ExecutionEvent {
            envelope: domain::EventEnvelope {
                execution_id: self.execution_id.clone(),
                sequence: self.sequence,
                timestamp: self.clock.now(),
            },
            kind,
        };
        self.sink.emit(event);
    }
}

struct BlobHandle {
    writer: Box<dyn BlobWriter>,
    blob_ref: String,
    size: u64,
}

enum LoopStop {
    Completed,
    Cancelled,
    Timeout,
    TransportError(TransportError),
    StorageError,
}

enum TerminalData {
    Completed { status_code: u16 },
    Failed { error: AppError },
    Cancelled,
}

struct RunOutcome {
    status: ExecutionStatus,
    http_status: Option<u16>,
    error_code: Option<String>,
    error_message: Option<String>,
    duration_ms: u64,
    body_size_bytes: u64,
    blob_ref: Option<String>,
    preview_truncated: bool,
    preview_invalid_utf8: bool,
    terminal: TerminalData,
}

impl RunOutcome {
    #[allow(clippy::too_many_arguments)]
    fn completed(
        status: ExecutionStatus,
        http_status: Option<u16>,
        duration_ms: u64,
        body_size_bytes: u64,
        blob_ref: Option<String>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    ) -> Self {
        Self {
            status,
            http_status,
            error_code: None,
            error_message: None,
            duration_ms,
            body_size_bytes,
            blob_ref,
            preview_truncated,
            preview_invalid_utf8,
            terminal: TerminalData::Completed {
                status_code: http_status.unwrap_or(0),
            },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn failed(
        duration_ms: u64,
        http_status: Option<u16>,
        body_size_bytes: u64,
        blob_ref: Option<String>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
        error: AppError,
    ) -> Self {
        Self {
            status: ExecutionStatus::TransportFailed,
            http_status,
            error_code: Some(error.code.clone()),
            error_message: Some(error.message.clone()),
            duration_ms,
            body_size_bytes,
            blob_ref,
            preview_truncated,
            preview_invalid_utf8,
            terminal: TerminalData::Failed { error },
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn cancelled(
        duration_ms: u64,
        http_status: Option<u16>,
        body_size_bytes: u64,
        blob_ref: Option<String>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    ) -> Self {
        Self {
            status: ExecutionStatus::Cancelled,
            http_status,
            error_code: Some(error_codes::CANCELLED.to_owned()),
            error_message: Some("Execution cancelled".to_owned()),
            duration_ms,
            body_size_bytes,
            blob_ref,
            preview_truncated,
            preview_invalid_utf8,
            terminal: TerminalData::Cancelled,
        }
    }

    fn into_event_kind(self) -> ExecutionEventKind {
        match self.terminal {
            TerminalData::Completed { status_code } => ExecutionEventKind::Completed {
                status_code,
                duration_ms: self.duration_ms,
                body_size_bytes: self.body_size_bytes,
                preview_truncated: self.preview_truncated,
                preview_invalid_utf8: self.preview_invalid_utf8,
            },
            TerminalData::Failed { error } => ExecutionEventKind::Failed {
                error,
                duration_ms: self.duration_ms,
                body_size_bytes: self.body_size_bytes,
                http_status: self.http_status,
                preview_truncated: self.preview_truncated,
                preview_invalid_utf8: self.preview_invalid_utf8,
            },
            TerminalData::Cancelled => ExecutionEventKind::Cancelled {
                duration_ms: self.duration_ms,
                body_size_bytes: self.body_size_bytes,
                http_status: self.http_status,
                preview_truncated: self.preview_truncated,
                preview_invalid_utf8: self.preview_invalid_utf8,
            },
        }
    }
}

fn elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FixedClock;

    impl Clock for FixedClock {
        fn now(&self) -> Timestamp {
            Timestamp::parse_rfc3339("2026-12-21T00:00:00Z").unwrap()
        }
    }

    #[test]
    fn health_uses_injected_clock_not_desktop_host() {
        let health = health(&FixedClock);
        assert_eq!(health.timestamp.to_rfc3339(), "2026-12-21T00:00:00Z");
    }
}
