//! IPC contract. Rust owns the wire shape; TypeScript is generated from these types.
//! Wire rules: u64 values are canonical decimal strings, times are UTC RFC 3339 strings,
//! events use a single internally tagged union, and domain/contract conversion is explicit.

use std::collections::BTreeMap;
use std::fmt;

use base64::Engine as _;
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use ts_rs::{Config, TS};

use crate::application::Health;
use crate::domain;
use crate::domain::limits;

pub const IPC_CONTRACT_VERSION: &str = "2";
pub use crate::domain::limits::WORKSPACE_FORMAT_VERSION;

pub const HEALTH_CHECK_COMMAND: &str = "health_check";
pub const WORKSPACE_OPEN_COMMAND: &str = "workspace_open";
pub const REQUEST_LOAD_COMMAND: &str = "request_load";
pub const REQUEST_SAVE_COMMAND: &str = "request_save";
pub const REQUEST_EXECUTE_COMMAND: &str = "request_execute";
pub const REQUEST_CANCEL_COMMAND: &str = "request_cancel";
pub const HISTORY_LIST_COMMAND: &str = "history_list";
pub const EXECUTION_READ_BODY_COMMAND: &str = "execution_read_body";

pub const PREVIEW_LIMIT_BYTES: u64 = limits::PREVIEW_LIMIT_BYTES as u64;
pub const PREVIEW_EVENT_MAX_BYTES: u64 = limits::PREVIEW_EVENT_MAX_BYTES as u64;
pub const BODY_PAGE_MAX_BYTES: u64 = limits::BODY_PAGE_MAX_BYTES;

/// Error codes that clients may special-case in addition to the M0-002 vocabulary. They are
/// carried in `ApiError.code` (a plain string) and do not alter the frozen DTO shape.
pub const WORKSPACE_LOCKED_ERROR_CODE: &str = domain::error_codes::WORKSPACE_LOCKED;
pub const TLS_ERROR_CODE: &str = domain::error_codes::TLS_ERROR;

/// Rust u64 encoded as a canonical decimal string; rejects overflow, signs, floats and integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[ts(type = "string")]
pub struct DecimalU64(pub u64);

impl DecimalU64 {
    pub fn get(self) -> u64 {
        self.0
    }
}

impl From<u64> for DecimalU64 {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl fmt::Display for DecimalU64 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalU64Error {
    Empty,
    NonDigit,
    LeadingZero,
    Overflow,
}

impl fmt::Display for DecimalU64Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Empty => "decimal u64 string is empty",
            Self::NonDigit => "decimal u64 string contains a non-digit or sign",
            Self::LeadingZero => "decimal u64 string has a leading zero",
            Self::Overflow => "decimal u64 string exceeds u64::MAX",
        };
        formatter.write_str(text)
    }
}

impl std::error::Error for DecimalU64Error {}

pub fn parse_decimal_u64(raw: &str) -> Result<DecimalU64, DecimalU64Error> {
    if raw.is_empty() {
        return Err(DecimalU64Error::Empty);
    }
    if !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(DecimalU64Error::NonDigit);
    }
    if raw.len() > 1 && raw.starts_with('0') {
        return Err(DecimalU64Error::LeadingZero);
    }
    raw.parse::<u64>()
        .map(DecimalU64)
        .map_err(|_| DecimalU64Error::Overflow)
}

impl Serialize for DecimalU64 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for DecimalU64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DecimalVisitor;

        impl Visitor<'_> for DecimalVisitor {
            type Value = DecimalU64;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a canonical decimal u64 encoded as a JSON string")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                parse_decimal_u64(value).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(DecimalVisitor)
    }
}

/// UTC RFC 3339 timestamp. Infallible conversion means parsing is done at the wire boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, TS)]
#[ts(type = "string")]
pub struct UtcTimestamp(domain::Timestamp);

impl UtcTimestamp {
    pub fn parse_rfc3339(raw: &str) -> Result<Self, domain::TimestampError> {
        Ok(Self(domain::Timestamp::parse_rfc3339(raw)?))
    }

    pub fn to_rfc3339(&self) -> String {
        self.0.to_rfc3339()
    }
}

impl From<domain::Timestamp> for UtcTimestamp {
    fn from(value: domain::Timestamp) -> Self {
        Self(value)
    }
}

impl From<UtcTimestamp> for domain::Timestamp {
    fn from(value: UtcTimestamp) -> Self {
        value.0
    }
}

impl Serialize for UtcTimestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_rfc3339())
    }
}

impl<'de> Deserialize<'de> for UtcTimestamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TimestampVisitor;

        impl Visitor<'_> for TimestampVisitor {
            type Value = UtcTimestamp;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an RFC 3339 timestamp string with an explicit offset")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                UtcTimestamp::parse_rfc3339(value).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(TimestampVisitor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct ExecutionId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyValue {
    pub key: String,
    pub value: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BodyKind {
    None,
    Json,
    Raw,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestDraft {
    pub id: Option<String>,
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    pub pre_request_script: Option<String>,
    pub post_response_script: Option<String>,
    pub timeout_ms: DecimalU64,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestDefinition {
    pub format_version: u32,
    pub id: String,
    pub revision: String,
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    pub pre_request_script: Option<String>,
    pub post_response_script: Option<String>,
    pub timeout_ms: DecimalU64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestSummary {
    pub id: String,
    pub method: String,
    pub url: String,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CollectionSummary {
    pub id: String,
    pub name: String,
    pub request_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceOpenResponse {
    pub workspace_id: String,
    pub workspace_name: String,
    pub format_version: u32,
    pub collections: Vec<CollectionSummary>,
    pub requests: Vec<RequestSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestLoadParams {
    pub request_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestSaveParams {
    pub draft: RequestDraft,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestExecuteParams {
    pub draft: RequestDraft,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteResponse {
    pub execution_id: ExecutionId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestCancelParams {
    pub execution_id: ExecutionId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CancelOutcome {
    Requested,
    AlreadyRequested,
    AlreadyFinished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CancelResponse {
    pub execution_id: ExecutionId,
    pub outcome: CancelOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ExecutionStatus {
    Success,
    HttpError,
    TransportFailed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryListParams {
    pub cursor: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub execution_id: ExecutionId,
    pub request_id: Option<String>,
    pub method: String,
    pub url: String,
    pub headers: Vec<KeyValue>,
    pub status: ExecutionStatus,
    pub http_status: Option<u16>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub started_at: UtcTimestamp,
    pub finished_at: UtcTimestamp,
    pub duration_ms: DecimalU64,
    pub body_size_bytes: DecimalU64,
    pub preview_truncated: bool,
    pub has_body: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPage {
    pub items: Vec<HistoryItem>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReadBodyParams {
    pub execution_id: ExecutionId,
    pub offset: DecimalU64,
    pub length: DecimalU64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BodySlice {
    pub execution_id: ExecutionId,
    pub offset: DecimalU64,
    pub returned_bytes: DecimalU64,
    pub total_bytes: DecimalU64,
    pub eof: bool,
    pub utf8_valid: bool,
    pub data_base64: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

/// Non-secret structured diagnostics; no raw request or credential fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub field_errors: Vec<FieldError>,
    pub details: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HealthStatus {
    Ready,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub status: HealthStatus,
    pub contract_version: String,
    pub timestamp: UtcTimestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionEventEnvelope {
    pub execution_id: ExecutionId,
    pub sequence: DecimalU64,
    pub timestamp: UtcTimestamp,
}

/// Single tagged union: `type` both discriminates the variant and owns its data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ExecutionEvent {
    Started {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
    },
    ResponseMetadata {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
        status_code: u16,
        headers: Vec<KeyValue>,
    },
    Progress {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
        received_bytes: DecimalU64,
    },
    Preview {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
        text: String,
        truncated: bool,
        invalid_utf8: bool,
    },
    Completed {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
        status_code: u16,
        duration_ms: DecimalU64,
        body_size_bytes: DecimalU64,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    },
    Failed {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
        error: ApiError,
        duration_ms: DecimalU64,
        body_size_bytes: DecimalU64,
        http_status: Option<u16>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    },
    Cancelled {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
        duration_ms: DecimalU64,
        body_size_bytes: DecimalU64,
        http_status: Option<u16>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    },
}

// ---------------------------------------------------------------------------
// Explicit domain <-> contract conversions
// ---------------------------------------------------------------------------

impl From<domain::KeyValue> for KeyValue {
    fn from(value: domain::KeyValue) -> Self {
        Self {
            key: value.key,
            value: value.value,
            enabled: value.enabled,
        }
    }
}

impl From<KeyValue> for domain::KeyValue {
    fn from(value: KeyValue) -> Self {
        Self {
            key: value.key,
            value: value.value,
            enabled: value.enabled,
        }
    }
}

impl From<domain::BodyKind> for BodyKind {
    fn from(value: domain::BodyKind) -> Self {
        match value {
            domain::BodyKind::None => Self::None,
            domain::BodyKind::Json => Self::Json,
            domain::BodyKind::Raw => Self::Raw,
        }
    }
}

impl From<BodyKind> for domain::BodyKind {
    fn from(value: BodyKind) -> Self {
        match value {
            BodyKind::None => Self::None,
            BodyKind::Json => Self::Json,
            BodyKind::Raw => Self::Raw,
        }
    }
}

impl From<RequestDraft> for domain::RequestDraft {
    fn from(value: RequestDraft) -> Self {
        Self {
            id: value.id.map(domain::RequestId),
            method: value.method,
            url: value.url,
            query: value.query.into_iter().map(Into::into).collect(),
            headers: value.headers.into_iter().map(Into::into).collect(),
            body_kind: value.body_kind.into(),
            body: value.body,
            hooks: domain::RequestHooks {
                pre_request: value.pre_request_script,
                post_response: value.post_response_script,
            },
            timeout_ms: value.timeout_ms.get(),
            base_revision: value.base_revision,
        }
    }
}

impl From<domain::RequestDraft> for RequestDraft {
    fn from(value: domain::RequestDraft) -> Self {
        Self {
            id: value.id.map(|id| id.0),
            method: value.method,
            url: value.url,
            query: value.query.into_iter().map(Into::into).collect(),
            headers: value.headers.into_iter().map(Into::into).collect(),
            body_kind: value.body_kind.into(),
            body: value.body,
            pre_request_script: value.hooks.pre_request,
            post_response_script: value.hooks.post_response,
            timeout_ms: DecimalU64(value.timeout_ms),
            base_revision: value.base_revision,
        }
    }
}

impl From<domain::RequestDefinition> for RequestDefinition {
    fn from(value: domain::RequestDefinition) -> Self {
        Self {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: value.id.0,
            revision: value.revision,
            method: value.method,
            url: value.url,
            query: value.query.into_iter().map(Into::into).collect(),
            headers: value.headers.into_iter().map(Into::into).collect(),
            body_kind: value.body_kind.into(),
            body: value.body,
            pre_request_script: value.hooks.pre_request,
            post_response_script: value.hooks.post_response,
            timeout_ms: DecimalU64(value.timeout_ms),
        }
    }
}

impl From<domain::RequestSummary> for RequestSummary {
    fn from(value: domain::RequestSummary) -> Self {
        Self {
            id: value.id.0,
            method: value.method,
            url: value.url,
            revision: value.revision,
        }
    }
}

impl From<domain::Collection> for CollectionSummary {
    fn from(value: domain::Collection) -> Self {
        Self {
            id: value.id,
            name: value.name,
            request_ids: value.request_ids,
        }
    }
}

impl From<domain::WorkspaceView> for WorkspaceOpenResponse {
    fn from(value: domain::WorkspaceView) -> Self {
        Self {
            workspace_id: value.workspace_id,
            workspace_name: value.workspace_name,
            format_version: value.format_version,
            collections: value.collections.into_iter().map(Into::into).collect(),
            requests: value.requests.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<domain::AppError> for ApiError {
    fn from(value: domain::AppError) -> Self {
        Self {
            code: value.code,
            message: value.message,
            retryable: value.retryable,
            field_errors: value
                .field_errors
                .into_iter()
                .map(|issue| FieldError {
                    field: issue.field,
                    message: issue.message,
                })
                .collect(),
            details: if value.details.is_empty() {
                None
            } else {
                Some(value.details)
            },
        }
    }
}

impl From<domain::ExecutionStatus> for ExecutionStatus {
    fn from(value: domain::ExecutionStatus) -> Self {
        match value {
            domain::ExecutionStatus::Success => Self::Success,
            domain::ExecutionStatus::HttpError => Self::HttpError,
            domain::ExecutionStatus::TransportFailed => Self::TransportFailed,
            domain::ExecutionStatus::Cancelled => Self::Cancelled,
        }
    }
}

impl From<ExecutionStatus> for domain::ExecutionStatus {
    fn from(value: ExecutionStatus) -> Self {
        match value {
            ExecutionStatus::Success => Self::Success,
            ExecutionStatus::HttpError => Self::HttpError,
            ExecutionStatus::TransportFailed => Self::TransportFailed,
            ExecutionStatus::Cancelled => Self::Cancelled,
        }
    }
}

impl From<domain::CancelOutcomeKind> for CancelOutcome {
    fn from(value: domain::CancelOutcomeKind) -> Self {
        match value {
            domain::CancelOutcomeKind::Requested => Self::Requested,
            domain::CancelOutcomeKind::AlreadyRequested => Self::AlreadyRequested,
            domain::CancelOutcomeKind::AlreadyFinished => Self::AlreadyFinished,
        }
    }
}

impl From<domain::CancelResult> for CancelResponse {
    fn from(value: domain::CancelResult) -> Self {
        Self {
            execution_id: ExecutionId(value.execution_id.0),
            outcome: value.outcome.into(),
        }
    }
}

impl From<domain::ExecutionRecord> for HistoryItem {
    fn from(value: domain::ExecutionRecord) -> Self {
        let has_body = value.blob_ref.is_some();
        Self {
            execution_id: ExecutionId(value.execution_id.0),
            request_id: value.request_id.map(|id| id.0),
            method: value.request.method,
            url: value.request.url,
            headers: value.request.headers.into_iter().map(Into::into).collect(),
            status: value.status.into(),
            http_status: value.http_status,
            error_code: value.error_code,
            error_message: value.error_message,
            started_at: UtcTimestamp::from(value.started_at),
            finished_at: UtcTimestamp::from(value.finished_at),
            duration_ms: DecimalU64(value.duration_ms),
            body_size_bytes: DecimalU64(value.body_size_bytes),
            preview_truncated: value.preview_truncated,
            has_body,
        }
    }
}

impl From<domain::HistoryPage> for HistoryPage {
    fn from(value: domain::HistoryPage) -> Self {
        Self {
            items: value.items.into_iter().map(Into::into).collect(),
            next_cursor: value.next_cursor,
        }
    }
}

impl From<domain::BodySlice> for BodySlice {
    fn from(value: domain::BodySlice) -> Self {
        let returned_bytes = value.data.len() as u64;
        Self {
            execution_id: ExecutionId(value.execution_id.0),
            offset: DecimalU64(value.offset),
            returned_bytes: DecimalU64(returned_bytes),
            total_bytes: DecimalU64(value.total_bytes),
            eof: value.eof,
            utf8_valid: value.utf8_valid,
            data_base64: base64::engine::general_purpose::STANDARD.encode(value.data),
        }
    }
}

impl From<Health> for HealthResponse {
    fn from(value: Health) -> Self {
        Self {
            status: HealthStatus::Ready,
            contract_version: IPC_CONTRACT_VERSION.to_owned(),
            timestamp: UtcTimestamp::from(value.timestamp),
        }
    }
}

impl From<domain::ExecutionEvent> for ExecutionEvent {
    fn from(value: domain::ExecutionEvent) -> Self {
        let envelope = ExecutionEventEnvelope {
            execution_id: ExecutionId(value.envelope.execution_id.0),
            sequence: DecimalU64(value.envelope.sequence),
            timestamp: UtcTimestamp::from(value.envelope.timestamp),
        };
        match value.kind {
            domain::ExecutionEventKind::Started => Self::Started { envelope },
            domain::ExecutionEventKind::ResponseMetadata {
                status_code,
                headers,
            } => Self::ResponseMetadata {
                envelope,
                status_code,
                headers: headers.into_iter().map(Into::into).collect(),
            },
            domain::ExecutionEventKind::Progress { received_bytes } => Self::Progress {
                envelope,
                received_bytes: DecimalU64(received_bytes),
            },
            domain::ExecutionEventKind::Preview {
                text,
                truncated,
                invalid_utf8,
            } => Self::Preview {
                envelope,
                text,
                truncated,
                invalid_utf8,
            },
            domain::ExecutionEventKind::Completed {
                status_code,
                duration_ms,
                body_size_bytes,
                preview_truncated,
                preview_invalid_utf8,
            } => Self::Completed {
                envelope,
                status_code,
                duration_ms: DecimalU64(duration_ms),
                body_size_bytes: DecimalU64(body_size_bytes),
                preview_truncated,
                preview_invalid_utf8,
            },
            domain::ExecutionEventKind::Failed {
                error,
                duration_ms,
                body_size_bytes,
                http_status,
                preview_truncated,
                preview_invalid_utf8,
            } => Self::Failed {
                envelope,
                error: error.into(),
                duration_ms: DecimalU64(duration_ms),
                body_size_bytes: DecimalU64(body_size_bytes),
                http_status,
                preview_truncated,
                preview_invalid_utf8,
            },
            domain::ExecutionEventKind::Cancelled {
                duration_ms,
                body_size_bytes,
                http_status,
                preview_truncated,
                preview_invalid_utf8,
            } => Self::Cancelled {
                envelope,
                duration_ms: DecimalU64(duration_ms),
                body_size_bytes: DecimalU64(body_size_bytes),
                http_status,
                preview_truncated,
                preview_invalid_utf8,
            },
        }
    }
}

fn api_error_to_domain(value: ApiError) -> domain::AppError {
    domain::AppError {
        code: value.code,
        message: value.message,
        retryable: value.retryable,
        field_errors: value
            .field_errors
            .into_iter()
            .map(|issue| domain::FieldIssue {
                field: issue.field,
                message: issue.message,
            })
            .collect(),
        details: value.details.unwrap_or_default(),
    }
}

impl From<ExecutionEvent> for domain::ExecutionEvent {
    fn from(value: ExecutionEvent) -> Self {
        let (envelope, kind) = match value {
            ExecutionEvent::Started { envelope } => (envelope, domain::ExecutionEventKind::Started),
            ExecutionEvent::ResponseMetadata {
                envelope,
                status_code,
                headers,
            } => (
                envelope,
                domain::ExecutionEventKind::ResponseMetadata {
                    status_code,
                    headers: headers.into_iter().map(Into::into).collect(),
                },
            ),
            ExecutionEvent::Progress {
                envelope,
                received_bytes,
            } => (
                envelope,
                domain::ExecutionEventKind::Progress {
                    received_bytes: received_bytes.get(),
                },
            ),
            ExecutionEvent::Preview {
                envelope,
                text,
                truncated,
                invalid_utf8,
            } => (
                envelope,
                domain::ExecutionEventKind::Preview {
                    text,
                    truncated,
                    invalid_utf8,
                },
            ),
            ExecutionEvent::Completed {
                envelope,
                status_code,
                duration_ms,
                body_size_bytes,
                preview_truncated,
                preview_invalid_utf8,
            } => (
                envelope,
                domain::ExecutionEventKind::Completed {
                    status_code,
                    duration_ms: duration_ms.get(),
                    body_size_bytes: body_size_bytes.get(),
                    preview_truncated,
                    preview_invalid_utf8,
                },
            ),
            ExecutionEvent::Failed {
                envelope,
                error,
                duration_ms,
                body_size_bytes,
                http_status,
                preview_truncated,
                preview_invalid_utf8,
            } => (
                envelope,
                domain::ExecutionEventKind::Failed {
                    error: api_error_to_domain(error),
                    duration_ms: duration_ms.get(),
                    body_size_bytes: body_size_bytes.get(),
                    http_status,
                    preview_truncated,
                    preview_invalid_utf8,
                },
            ),
            ExecutionEvent::Cancelled {
                envelope,
                duration_ms,
                body_size_bytes,
                http_status,
                preview_truncated,
                preview_invalid_utf8,
            } => (
                envelope,
                domain::ExecutionEventKind::Cancelled {
                    duration_ms: duration_ms.get(),
                    body_size_bytes: body_size_bytes.get(),
                    http_status,
                    preview_truncated,
                    preview_invalid_utf8,
                },
            ),
        };
        domain::ExecutionEvent {
            envelope: domain::EventEnvelope {
                execution_id: domain::ExecutionId(envelope.execution_id.0),
                sequence: envelope.sequence.get(),
                timestamp: envelope.timestamp.into(),
            },
            kind,
        }
    }
}

/// Deterministic single-file generator output; never hand-edited.
pub fn typescript_bindings() -> String {
    let config = Config::default();
    let declarations = [
        DecimalU64::decl(&config),
        UtcTimestamp::decl(&config),
        ExecutionId::decl(&config),
        KeyValue::decl(&config),
        BodyKind::decl(&config),
        RequestDraft::decl(&config),
        RequestDefinition::decl(&config),
        RequestSummary::decl(&config),
        CollectionSummary::decl(&config),
        WorkspaceOpenResponse::decl(&config),
        RequestLoadParams::decl(&config),
        RequestSaveParams::decl(&config),
        RequestExecuteParams::decl(&config),
        ExecuteResponse::decl(&config),
        RequestCancelParams::decl(&config),
        CancelOutcome::decl(&config),
        CancelResponse::decl(&config),
        ExecutionStatus::decl(&config),
        HistoryListParams::decl(&config),
        HistoryItem::decl(&config),
        HistoryPage::decl(&config),
        ReadBodyParams::decl(&config),
        BodySlice::decl(&config),
        FieldError::decl(&config),
        ApiError::decl(&config),
        HealthStatus::decl(&config),
        HealthResponse::decl(&config),
        ExecutionEventEnvelope::decl(&config),
        ExecutionEvent::decl(&config),
    ];
    let mut output = String::from(
        "// Generated by cargo run -p apix-core --bin generate-contract. DO NOT EDIT.\n",
    );
    for declaration in declarations {
        output.push_str("export ");
        output.push_str(&declaration);
        output.push('\n');
    }
    output.push('\n');
    for (name, value) in [
        ("HEALTH_CHECK_COMMAND", HEALTH_CHECK_COMMAND),
        ("WORKSPACE_OPEN_COMMAND", WORKSPACE_OPEN_COMMAND),
        ("REQUEST_LOAD_COMMAND", REQUEST_LOAD_COMMAND),
        ("REQUEST_SAVE_COMMAND", REQUEST_SAVE_COMMAND),
        ("REQUEST_EXECUTE_COMMAND", REQUEST_EXECUTE_COMMAND),
        ("REQUEST_CANCEL_COMMAND", REQUEST_CANCEL_COMMAND),
        ("HISTORY_LIST_COMMAND", HISTORY_LIST_COMMAND),
        ("EXECUTION_READ_BODY_COMMAND", EXECUTION_READ_BODY_COMMAND),
        ("IPC_CONTRACT_VERSION", IPC_CONTRACT_VERSION),
    ] {
        output.push_str(&format!("export const {name} = '{value}' as const;\n"));
    }
    output.push_str(&format!(
        "export const WORKSPACE_FORMAT_VERSION = {WORKSPACE_FORMAT_VERSION} as const;\n"
    ));
    for (name, value) in [
        ("PREVIEW_LIMIT_BYTES", PREVIEW_LIMIT_BYTES),
        ("PREVIEW_EVENT_MAX_BYTES", PREVIEW_EVENT_MAX_BYTES),
        ("BODY_PAGE_MAX_BYTES", BODY_PAGE_MAX_BYTES),
    ] {
        output.push_str(&format!("export const {name} = {value} as const;\n"));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json, to_value};

    fn envelope(execution_id: &str, sequence: u64) -> ExecutionEventEnvelope {
        ExecutionEventEnvelope {
            execution_id: ExecutionId(execution_id.into()),
            sequence: DecimalU64(sequence),
            timestamp: UtcTimestamp::parse_rfc3339("2026-12-21T00:00:00Z").unwrap(),
        }
    }

    #[test]
    fn versions_are_independent() {
        assert_eq!(WORKSPACE_FORMAT_VERSION, 1);
        assert_eq!(IPC_CONTRACT_VERSION, "2");
        let workspace = WorkspaceOpenResponse {
            workspace_id: "ws-1".into(),
            workspace_name: "Local".into(),
            format_version: 1,
            collections: vec![],
            requests: vec![],
        };
        assert_eq!(to_value(&workspace).unwrap()["formatVersion"], 1);
    }

    #[test]
    fn decimal_u64_roundtrips_above_js_safe_integer_and_max() {
        for value in [
            0_u64,
            9_007_199_254_740_991,
            9_007_199_254_740_993,
            u64::MAX,
        ] {
            let encoded = DecimalU64(value);
            let wire = to_value(encoded).unwrap();
            assert!(wire.is_string(), "u64 must be a JSON string");
            assert_eq!(wire.as_str().unwrap(), value.to_string());
            assert_eq!(from_value::<DecimalU64>(wire).unwrap(), encoded);
        }
    }

    #[test]
    fn decimal_u64_rejects_overflow_signs_floats_leading_zero_and_numbers() {
        for bad in [
            json!("18446744073709551616"),
            json!("-1"),
            json!("+1"),
            json!("01"),
            json!(""),
            json!(" 1"),
            json!("1 "),
            json!("12a"),
            json!("1.0"),
            json!(1),
            json!(9007199254740993_u64),
            json!(1.5),
            json!(-1),
            json!(null),
            json!(true),
        ] {
            assert!(
                from_value::<DecimalU64>(bad.clone()).is_err(),
                "expected rejection for {bad}"
            );
        }
    }

    #[test]
    fn utc_timestamp_normalizes_and_rejects_invalid_strings() {
        let parsed = UtcTimestamp::parse_rfc3339("2026-12-21T08:00:00+08:00").unwrap();
        assert_eq!(to_value(parsed).unwrap(), json!("2026-12-21T00:00:00Z"));
        let wire = json!({
            "status": "ready",
            "contractVersion": "2",
            "timestamp": "2026-12-21T00:00:00Z"
        });
        let health: HealthResponse = from_value(wire).unwrap();
        assert_eq!(health.timestamp.to_rfc3339(), "2026-12-21T00:00:00Z");

        for bad in [
            "not-a-time",
            "2026-12-21 00:00:00",
            "2026-12-21T00:00:00",
            "2026-13-40T00:00:00Z",
            "2026-12-21T25:00:00Z",
            "",
        ] {
            let payload = json!({
                "status": "ready",
                "contractVersion": "2",
                "timestamp": bad
            });
            assert!(
                from_value::<HealthResponse>(payload).is_err(),
                "expected rejection for {bad}"
            );
        }
    }

    #[test]
    fn execution_event_uses_single_tag_and_decimal_string_u64_fields() {
        let event = ExecutionEvent::Progress {
            envelope: envelope("exec-1", 9_007_199_254_740_993),
            received_bytes: DecimalU64(9_007_199_254_740_995),
        };
        let wire = to_value(&event).unwrap();
        assert_eq!(wire["type"], "progress");
        assert_eq!(wire["executionId"], "exec-1");
        assert_eq!(wire["sequence"], "9007199254740993");
        assert_eq!(wire["timestamp"], "2026-12-21T00:00:00Z");
        assert_eq!(wire["receivedBytes"], "9007199254740995");
        assert!(wire.get("payload").is_none());
        assert!(wire.get("kind").is_none());
        assert_eq!(from_value::<ExecutionEvent>(wire).unwrap(), event);

        let completed = ExecutionEvent::Completed {
            envelope: envelope("exec-1", 3),
            status_code: 200,
            duration_ms: DecimalU64(9_007_199_254_740_997),
            body_size_bytes: DecimalU64(u64::MAX),
            preview_truncated: true,
            preview_invalid_utf8: false,
        };
        let wire = to_value(&completed).unwrap();
        assert_eq!(wire["type"], "completed");
        assert_eq!(wire["durationMs"], "9007199254740997");
        assert_eq!(wire["bodySizeBytes"], u64::MAX.to_string());
        assert_eq!(from_value::<ExecutionEvent>(wire).unwrap(), completed);
    }

    #[test]
    fn execution_event_tag_is_the_only_discriminant_and_mismatch_fails() {
        let valid = to_value(ExecutionEvent::Preview {
            envelope: envelope("exec-2", 2),
            text: "hello".into(),
            truncated: false,
            invalid_utf8: false,
        })
        .unwrap();
        let mut missing_text = valid.clone();
        missing_text.as_object_mut().unwrap().remove("text");
        assert!(from_value::<ExecutionEvent>(missing_text).is_err());

        let mut unknown_tag = valid.clone();
        unknown_tag["type"] = json!("responseMetadata");
        assert!(from_value::<ExecutionEvent>(unknown_tag).is_err());

        let mut missing_envelope_field = valid.clone();
        missing_envelope_field
            .as_object_mut()
            .unwrap()
            .remove("executionId");
        assert!(from_value::<ExecutionEvent>(missing_envelope_field).is_err());

        let started = to_value(ExecutionEvent::Started {
            envelope: envelope("exec-2", 1),
        })
        .unwrap();
        assert_eq!(started["type"], "started");
        assert!(started.get("payload").is_none());
    }

    #[test]
    fn failed_event_carries_five_field_api_error_without_dual_discriminant() {
        let event = ExecutionEvent::Failed {
            envelope: envelope("exec-3", 4),
            error: ApiError {
                code: "TIMEOUT".into(),
                message: "Request timed out".into(),
                retryable: true,
                field_errors: vec![],
                details: None,
            },
            duration_ms: DecimalU64(200),
            body_size_bytes: DecimalU64(0),
            http_status: None,
            preview_truncated: false,
            preview_invalid_utf8: false,
        };
        let wire = to_value(&event).unwrap();
        assert_eq!(wire["type"], "failed");
        assert_eq!(wire["error"]["code"], "TIMEOUT");
        assert_eq!(wire["error"]["retryable"], serde_json::Value::Bool(true));
        assert!(wire["error"].get("fieldErrors").is_some());
        assert!(wire.get("payload").is_none());
        assert_eq!(from_value::<ExecutionEvent>(wire).unwrap(), event);
    }

    #[test]
    fn errors_have_five_required_non_secret_fields() {
        let error: ApiError = domain::AppError::validation(
            "Invalid input",
            vec![domain::FieldIssue::new("url", "Required")],
        )
        .into();
        let wire = to_value(error).unwrap();
        assert!(wire.get("code").is_some());
        assert!(wire.get("message").is_some());
        assert!(wire.get("retryable").is_some());
        assert_eq!(wire["fieldErrors"][0]["field"], "url");
        assert_eq!(wire["details"], json!(null));
    }

    #[test]
    fn explicit_contract_domain_conversions_preserve_order_duplicates_and_hooks() {
        let dto = RequestDraft {
            id: None,
            method: "POST".into(),
            url: "http://example.test/x".into(),
            query: vec![KeyValue {
                key: "a".into(),
                value: String::new(),
                enabled: true,
            }],
            headers: vec![
                KeyValue {
                    key: "X-Dup".into(),
                    value: "1".into(),
                    enabled: true,
                },
                KeyValue {
                    key: "X-Dup".into(),
                    value: "2".into(),
                    enabled: false,
                },
            ],
            body_kind: BodyKind::Json,
            body: "{\"a\": 1}".into(),
            pre_request_script: Some("pre".into()),
            post_response_script: Some("post".into()),
            timeout_ms: DecimalU64(12_345),
            base_revision: None,
        };
        let domain_draft: domain::RequestDraft = dto.clone().into();
        assert_eq!(domain_draft.headers.len(), 2);
        assert!(!domain_draft.headers[1].enabled);
        assert_eq!(domain_draft.hooks.pre_request.as_deref(), Some("pre"));
        assert_eq!(domain_draft.timeout_ms, 12_345);
        let roundtrip: RequestDraft = domain_draft.into();
        assert_eq!(roundtrip, dto);

        let definition = domain::RequestDefinition {
            id: domain::RequestId("req-1".into()),
            revision: "rev-1".into(),
            method: "GET".into(),
            url: "http://example.test/".into(),
            query: vec![],
            headers: vec![],
            body_kind: domain::BodyKind::None,
            body: String::new(),
            hooks: domain::RequestHooks::default(),
            timeout_ms: 30_000,
        };
        let definition_dto: RequestDefinition = definition.into();
        assert_eq!(definition_dto.format_version, WORKSPACE_FORMAT_VERSION);
        assert_eq!(to_value(&definition_dto).unwrap()["timeoutMs"], "30000");
    }

    #[test]
    fn domain_event_converts_to_wire_and_back() {
        let event = domain::ExecutionEvent {
            envelope: domain::EventEnvelope {
                execution_id: domain::ExecutionId("exec-9".into()),
                sequence: 5,
                timestamp: domain::Timestamp::parse_rfc3339("2026-12-21T08:00:00+08:00").unwrap(),
            },
            kind: domain::ExecutionEventKind::ResponseMetadata {
                status_code: 404,
                headers: vec![domain::KeyValue::enabled("X-A", "1")],
            },
        };
        let wire: ExecutionEvent = event.clone().into();
        let value = to_value(&wire).unwrap();
        assert_eq!(value["type"], "responseMetadata");
        assert_eq!(value["sequence"], "5");
        assert_eq!(value["statusCode"], 404);
        let back: domain::ExecutionEvent = from_value::<ExecutionEvent>(value).unwrap().into();
        assert_eq!(back, event);
    }

    #[test]
    fn body_slice_encodes_exact_bytes_base64() {
        let slice = domain::BodySlice {
            execution_id: domain::ExecutionId("exec-1".into()),
            offset: 2,
            data: vec![0xff, 0x00, b'a'],
            total_bytes: 5,
            eof: true,
            utf8_valid: false,
        };
        let dto: BodySlice = slice.into();
        assert_eq!(dto.returned_bytes, DecimalU64(3));
        assert!(!dto.utf8_valid);
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(dto.data_base64)
                .unwrap(),
            vec![0xff, 0x00, b'a']
        );
    }

    #[test]
    fn generated_contract_has_single_tag_union_and_command_constants() {
        let generated = typescript_bindings();
        for name in [
            "DecimalU64",
            "UtcTimestamp",
            "WorkspaceOpenResponse",
            "RequestDraft",
            "RequestDefinition",
            "RequestSummary",
            "HistoryPage",
            "HistoryItem",
            "BodySlice",
            "ExecutionEvent",
            "ExecutionEventEnvelope",
            "ApiError",
            "HealthResponse",
        ] {
            assert!(
                generated.contains(&format!("export type {name}")),
                "missing {name}"
            );
        }
        assert!(generated.contains("export const HEALTH_CHECK_COMMAND = 'health_check'"));
        assert!(generated.contains("export const WORKSPACE_OPEN_COMMAND = 'workspace_open'"));
        assert!(generated.contains("export const REQUEST_SAVE_COMMAND = 'request_save'"));
        assert!(generated.contains("export const PREVIEW_LIMIT_BYTES = 65536"));
        assert!(generated.contains("export const BODY_PAGE_MAX_BYTES = 65536"));
        assert!(!generated.contains("ExecutionEventType"));
        assert!(!generated.contains("ExecutionPayload"));
        assert!(!generated.contains("\"kind\""));
    }

    #[test]
    fn workspace_locked_and_tls_error_codes_keep_frozen_api_error_shape() {
        let locked: ApiError = domain::AppError::workspace_locked().into();
        assert_eq!(locked.code, WORKSPACE_LOCKED_ERROR_CODE);
        assert_eq!(locked.code, "WORKSPACE_LOCKED");
        assert!(locked.retryable);
        assert_eq!(locked.message, "Workspace is locked by another process");
        assert!(locked.field_errors.is_empty());
        assert!(locked.details.is_none());
        let locked_wire = to_value(&locked).unwrap();
        let keys: std::collections::BTreeSet<&str> = locked_wire
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            std::collections::BTreeSet::from([
                "code",
                "message",
                "retryable",
                "fieldErrors",
                "details"
            ])
        );

        let tls: ApiError = domain::AppError::tls_failed().into();
        assert_eq!(tls.code, TLS_ERROR_CODE);
        assert_eq!(tls.code, "TLS_ERROR");
        assert!(!tls.retryable);
        assert_eq!(tls.message, "TLS handshake failed");
        assert!(!tls.message.contains("certificate"));
        assert!(!tls.message.contains("://"));
        assert!(tls.field_errors.is_empty());
        assert!(tls.details.is_none());

        // Contract version, format version and command set stay frozen.
        assert_eq!(IPC_CONTRACT_VERSION, "2");
        assert_eq!(WORKSPACE_FORMAT_VERSION, 1);
        let generated = typescript_bindings();
        assert!(!generated.contains("WORKSPACE_LOCKED"));
        assert!(!generated.contains("TLS_ERROR"));
    }
}
