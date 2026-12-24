//! Ports keep application use cases independent of desktop host and infrastructure.

use async_trait::async_trait;
use futures_util::stream::BoxStream;

use crate::domain::{
    AppError, AuthConfig, AuthConfigCreate, AuthConfigDraft, AuthId, BodySlice, Collection,
    CookieJar, DynamicValueProvider, Environment, EnvironmentDraft, EnvironmentId, EnvironmentList,
    EnvironmentVariable, ExecutionEvent, ExecutionId, ExecutionRecord, ExistingImportSource,
    HistoryPage, ImportApplyWrite, ImportApplyWriteResult, ImportPlanInput, KeyValue, KeychainPort,
    NetworkScope, NetworkSettings, ParsedImport, PlainVariableScope, RequestDefinition,
    RequestDraft, RequestId, RequestPlacement, SavedExample, SavedExampleDraft, SavedExampleList,
    SecretCleanupRecord, Timestamp, TreeAuthUpdate, WorkspaceView,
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
    async fn save_request_with_placement(
        &self,
        draft: RequestDraft,
        placement: Option<RequestPlacement>,
    ) -> Result<RequestDefinition, AppError>;
    async fn delete_request(&self, id: &RequestId) -> Result<WorkspaceView, AppError>;

    async fn create_collection(&self, name: String) -> Result<WorkspaceView, AppError>;
    async fn update_collection(
        &self,
        collection_id: &str,
        name: String,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError>;
    async fn delete_collection(&self, collection_id: &str) -> Result<WorkspaceView, AppError>;

    async fn create_folder(
        &self,
        collection_id: &str,
        parent_folder_id: Option<String>,
        name: String,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError>;
    async fn update_folder(
        &self,
        collection_id: &str,
        folder_id: &str,
        name: String,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError>;
    async fn delete_folder(
        &self,
        collection_id: &str,
        folder_id: &str,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError>;
    async fn move_tree_node(
        &self,
        collection_id: &str,
        node_kind: &str,
        node_id: &str,
        target_parent_folder_id: Option<String>,
        target_index: usize,
        base_revision: Option<String>,
    ) -> Result<WorkspaceView, AppError>;

    async fn list_environments(&self) -> Result<EnvironmentList, AppError>;
    async fn create_environment(&self, name: String) -> Result<EnvironmentList, AppError>;
    async fn update_environment(
        &self,
        draft: EnvironmentDraft,
    ) -> Result<EnvironmentList, AppError>;
    async fn delete_environment(&self, id: &EnvironmentId) -> Result<EnvironmentList, AppError>;
    async fn set_active_environment(&self, id: &EnvironmentId)
        -> Result<EnvironmentList, AppError>;
    /// Read-only lookup used by save validation and execution resolution. Missing workspace
    /// files yield an empty variable list so the persistence path can still initialize.
    async fn active_environment_variables(&self) -> Result<Vec<EnvironmentVariable>, AppError>;
    /// Read-only lookup for one environment (used by secret set/clear and cascade cleanup).
    async fn load_environment(&self, id: &EnvironmentId) -> Result<Environment, AppError>;

    async fn list_auth_configs(&self) -> Result<Vec<AuthConfig>, AppError>;
    async fn load_auth_config(&self, id: &AuthId) -> Result<AuthConfig, AppError>;
    async fn create_auth_config(&self, create: AuthConfigCreate) -> Result<AuthConfig, AppError>;
    async fn update_auth_config(&self, draft: AuthConfigDraft) -> Result<AuthConfig, AppError>;
    /// Removes the configuration and returns it so the application can clean up its secrets.
    async fn delete_auth_config(&self, id: &AuthId) -> Result<AuthConfig, AppError>;
    async fn load_secret_cleanup(&self) -> Result<SecretCleanupRecord, AppError>;
    async fn save_secret_cleanup(&self, record: &SecretCleanupRecord) -> Result<(), AppError>;

    async fn list_examples(&self, request_id: &RequestId) -> Result<SavedExampleList, AppError>;
    async fn load_example(
        &self,
        request_id: &RequestId,
        example_id: &str,
    ) -> Result<SavedExample, AppError>;
    async fn save_example(&self, draft: SavedExampleDraft) -> Result<SavedExample, AppError>;
    async fn delete_example(
        &self,
        request_id: &RequestId,
        example_id: &str,
    ) -> Result<SavedExampleList, AppError>;

    async fn load_globals(&self) -> Result<PlainVariableScope, AppError>;
    async fn update_globals(
        &self,
        variables: Vec<KeyValue>,
        base_revision: Option<String>,
    ) -> Result<PlainVariableScope, AppError>;
    async fn load_collection_variables(
        &self,
        collection_id: &str,
    ) -> Result<PlainVariableScope, AppError>;
    async fn update_collection_variables(
        &self,
        collection_id: &str,
        variables: Vec<KeyValue>,
        base_revision: Option<String>,
    ) -> Result<PlainVariableScope, AppError>;
    /// Read-only lookup used by save/execute scope assembly for existing requests.
    async fn request_collection_id(&self, request_id: &RequestId) -> Result<String, AppError>;
    /// Read-only collection lookup used by auth inheritance resolution.
    async fn load_collection(&self, collection_id: &str) -> Result<Collection, AppError>;
    /// Updates collection/folder authentication settings with optimistic concurrency.
    async fn update_tree_auth(&self, update: TreeAuthUpdate) -> Result<WorkspaceView, AppError>;
    /// First collection id for new requests/executions; `None` before workspace initialization.
    async fn default_collection_id(&self) -> Result<Option<String>, AppError>;
    async fn load_network(&self) -> Result<NetworkScope, AppError>;
    async fn update_network(
        &self,
        settings: NetworkSettings,
        base_revision: Option<String>,
    ) -> Result<NetworkScope, AppError>;
    /// Read-only list of persisted import sources used for conflict preview/apply.
    async fn existing_import_sources(&self) -> Result<Vec<ExistingImportSource>, AppError>;
    /// Read-only list of existing collection names (does not initialize the workspace).
    async fn existing_collection_names(&self) -> Result<Vec<String>, AppError>;
    /// Atomically creates a new collection, optional variables file and requests.
    async fn apply_import(
        &self,
        write: ImportApplyWrite,
    ) -> Result<ImportApplyWriteResult, AppError>;
}

/// Parses untrusted import text/file sets into domain plans without touching files or network.
pub trait ImportParser: Send + Sync {
    fn parse(&self, input: &ImportPlanInput) -> Result<ParsedImport, AppError>;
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

/// Effective transport networking settings, session-bound certificates and shared Cookie Jar.
#[derive(Clone)]
pub struct TransportNetwork {
    pub settings: NetworkSettings,
    pub ca_pem: Option<String>,
    pub client_identity_pem: Option<String>,
    pub cookie_jar: Option<std::sync::Arc<std::sync::Mutex<CookieJar>>>,
    pub now: Timestamp,
}

impl std::fmt::Debug for TransportNetwork {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TransportNetwork")
            .field("settings", &self.settings)
            .field("ca_configured", &self.ca_pem.is_some())
            .field(
                "client_identity_configured",
                &self.client_identity_pem.is_some(),
            )
            .field("cookie_jar", &self.cookie_jar.is_some())
            .field("now", &self.now)
            .finish()
    }
}

#[derive(Clone, Debug)]
pub struct TransportRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    pub network: TransportNetwork,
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
    pub keychain: std::sync::Arc<dyn KeychainPort>,
    pub dynamic: std::sync::Arc<dyn DynamicValueProvider>,
    pub import_parser: std::sync::Arc<dyn ImportParser>,
    pub lifecycle_guard: Option<std::sync::Arc<dyn LifecycleGuard>>,
}

/// Body slice type is re-exported for ports that return it in the future.
pub type BodySliceResult = Result<BodySlice, AppError>;
