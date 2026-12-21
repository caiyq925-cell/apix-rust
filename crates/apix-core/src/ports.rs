//! Ports keep application use cases independent of desktop host and infrastructure.

use async_trait::async_trait;
use futures_util::stream::BoxStream;

use crate::domain::{
    AppError, BodySlice, ExecutionEvent, ExecutionId, ExecutionRecord, HistoryPage,
    RequestDefinition, RequestDraft, RequestId, Timestamp, WorkspaceView,
};

pub trait Clock: Send + Sync {
    fn now(&self) -> Timestamp;
}

pub trait IdGenerator: Send + Sync {
    fn next_id(&self, prefix: &str) -> String;
}

#[async_trait]
pub trait WorkspaceRepository: Send + Sync {
    async fn open(&self) -> Result<WorkspaceView, AppError>;
    async fn load_request(&self, id: &RequestId) -> Result<RequestDefinition, AppError>;
    async fn save_request(&self, draft: RequestDraft) -> Result<RequestDefinition, AppError>;
}

#[async_trait]
pub trait HistoryRepository: Send + Sync {
    async fn insert(&self, record: ExecutionRecord) -> Result<(), AppError>;
    async fn list(&self, cursor: Option<&str>, limit: u32) -> Result<HistoryPage, AppError>;
    async fn get(&self, execution_id: &ExecutionId) -> Result<Option<ExecutionRecord>, AppError>;
}

#[async_trait]
pub trait BlobWriter: Send {
    async fn write_chunk(&mut self, chunk: &[u8]) -> Result<(), AppError>;
    async fn finish(&mut self) -> Result<(), AppError>;
}

#[async_trait]
pub trait BlobStore: Send + Sync {
    /// Creates a new blob for the execution and returns its opaque reference and writer.
    async fn create_blob(
        &self,
        execution_id: &ExecutionId,
    ) -> Result<(String, Box<dyn BlobWriter>), AppError>;

    /// Returns `Ok(None)` when the referenced blob does not exist.
    async fn size(&self, blob_ref: &str) -> Result<Option<u64>, AppError>;

    async fn read_range(
        &self,
        blob_ref: &str,
        offset: u64,
        length: u64,
    ) -> Result<Option<Vec<u8>>, AppError>;

    /// Removes a blob file if present (used to discard failed half-products and for startup
    /// orphan cleanup). Removing a missing blob is not an error.
    async fn remove(&self, blob_ref: &str) -> Result<(), AppError>;
}

/// Opaque resource kept alive for the lifetime of the application service, such as a
/// process-level instance lock file handle. Dropping it releases the resource.
pub trait LifecycleGuard: Send + Sync {}

/// Wire-agnostic error produced by a transport adapter; message is sanitized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
}

impl TransportError {
    pub fn new(code: impl Into<String>, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

pub struct TransportResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: BoxStream<'static, Result<Vec<u8>, TransportError>>,
}

#[async_trait]
pub trait HttpTransport: Send + Sync {
    async fn send(&self, request: TransportRequest) -> Result<TransportResponse, TransportError>;
}

/// Receives domain events; a disconnected UI sink must not cancel the execution.
pub trait EventSink: Send + Sync {
    fn emit(&self, event: ExecutionEvent);
}

/// Convenience bundle of ports for constructing the application service.
pub struct ApplicationDeps {
    pub clock: std::sync::Arc<dyn Clock>,
    pub ids: std::sync::Arc<dyn IdGenerator>,
    pub workspace: std::sync::Arc<dyn WorkspaceRepository>,
    pub history: std::sync::Arc<dyn HistoryRepository>,
    pub blobs: std::sync::Arc<dyn BlobStore>,
    pub transport: std::sync::Arc<dyn HttpTransport>,
    pub lifecycle_guard: Option<std::sync::Arc<dyn LifecycleGuard>>,
}

/// Body slice type is re-exported for ports that return it in the future.
pub type BodySliceResult = Result<BodySlice, AppError>;
