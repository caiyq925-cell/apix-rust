//! Pure request and execution vocabulary; no host or transport dependency.

/// Stable identity in persisted definitions is represented as text, not a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestId(pub String);

/// Drafts may not yet have an identity or a base revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestDraft {
    pub id: Option<RequestId>,
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body: Option<String>,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
    pub enabled: bool,
}

/// A saved request has a stable ID and a revision used for future conflict checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestDefinition {
    pub id: RequestId,
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body: Option<String>,
    pub revision: String,
}

/// An execution is identified independently of the request definition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionId(pub String);

/// Pipeline shape only: no HTTP, persistence, or cancellation is implemented in M0-001.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionStage {
    Validate,
    Resolve,
    Policy,
    Snapshot,
    PreHookDisabled,
    Transport,
    StreamAndPersist,
    PostHookDisabled,
    Result,
}
