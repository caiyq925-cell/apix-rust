//! Pure request, execution, history and error vocabulary.
//! This module has no dependency on Tauri, React, SQLite, reqwest or IPC DTOs.

use std::collections::BTreeMap;
use std::fmt;

use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};
use url::Url;

/// Bounded, explicit limits shared by application, adapters, UI and tests.
pub mod limits {
    pub const WORKSPACE_FORMAT_VERSION: u32 = 1;
    pub const PREVIEW_LIMIT_BYTES: usize = 64 * 1024;
    pub const PREVIEW_EVENT_MAX_BYTES: usize = 16 * 1024;
    pub const PROGRESS_STEP_BYTES: u64 = 32 * 1024;
    pub const PROGRESS_INTERVAL_MS: u64 = 100;
    pub const BODY_PAGE_MAX_BYTES: u64 = 64 * 1024;
    pub const DEFAULT_HISTORY_PAGE_SIZE: u32 = 20;
    pub const MAX_HISTORY_PAGE_SIZE: u32 = 50;
    pub const DEFAULT_TIMEOUT_MS: u64 = 30_000;
    pub const MIN_TIMEOUT_MS: u64 = 1;
    pub const MAX_TIMEOUT_MS: u64 = 300_000;
    pub const MAX_URL_BYTES: usize = 8 * 1024;
    pub const MAX_HEADERS: usize = 256;
    pub const MAX_METHOD_BYTES: usize = 16;
}

pub mod error_codes {
    pub const INVALID_INPUT: &str = "INVALID_INPUT";
    pub const SAVE_CONFLICT: &str = "SAVE_CONFLICT";
    pub const REQUEST_NOT_FOUND: &str = "REQUEST_NOT_FOUND";
    pub const EXECUTION_NOT_FOUND: &str = "EXECUTION_NOT_FOUND";
    pub const BODY_NOT_AVAILABLE: &str = "BODY_NOT_AVAILABLE";
    pub const RANGE_OUT_OF_BOUNDS: &str = "RANGE_OUT_OF_BOUNDS";
    pub const STORAGE_ERROR: &str = "STORAGE_ERROR";
    pub const UNSUPPORTED_FORMAT: &str = "UNSUPPORTED_FORMAT";
    pub const WORKSPACE_LOCKED: &str = "WORKSPACE_LOCKED";
    pub const TIMEOUT: &str = "TIMEOUT";
    pub const CONNECT_FAILED: &str = "CONNECT_FAILED";
    pub const TRANSPORT_ERROR: &str = "TRANSPORT_ERROR";
    pub const TLS_ERROR: &str = "TLS_ERROR";
    pub const CANCELLED: &str = "CANCELLED";
}

/// Stable object identity stored as text, never derived from a filesystem path.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RequestId(pub String);

impl RequestId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ExecutionId(pub String);

impl ExecutionId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Pipeline stages in their agreed order; no stage executes user scripts in M0.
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

/// A local file/object identifier must never be usable as a path traversal.
pub fn is_safe_local_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Unified domain time: always normalized to UTC and formatted as RFC 3339.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(OffsetDateTime);

impl Timestamp {
    pub fn from_utc(value: OffsetDateTime) -> Self {
        Self(value.to_offset(UtcOffset::UTC))
    }

    pub fn parse_rfc3339(raw: &str) -> Result<Self, TimestampError> {
        let parsed = OffsetDateTime::parse(raw, &Rfc3339).map_err(|_| TimestampError)?;
        Ok(Self::from_utc(parsed))
    }

    pub fn to_rfc3339(&self) -> String {
        self.0
            .format(&Rfc3339)
            .expect("a UTC offset datetime always formats as RFC 3339")
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_rfc3339())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimestampError;

impl fmt::Display for TimestampError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("timestamp must be a valid RFC 3339 date-time with an explicit offset")
    }
}

impl std::error::Error for TimestampError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    None,
    Json,
    Raw,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RequestHooks {
    pub pre_request: Option<String>,
    pub post_response: Option<String>,
}

/// Ordered key/value pair used for query and headers; duplicates and disabled rows survive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
    pub enabled: bool,
}

impl KeyValue {
    pub fn enabled(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestDraft {
    pub id: Option<RequestId>,
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    pub hooks: RequestHooks,
    pub timeout_ms: u64,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestDefinition {
    pub id: RequestId,
    pub revision: String,
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    pub hooks: RequestHooks,
    pub timeout_ms: u64,
}

impl RequestDefinition {
    pub fn summary(&self) -> RequestSummary {
        RequestSummary {
            id: self.id.clone(),
            method: self.method.clone(),
            url: self.url.clone(),
            revision: self.revision.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestSummary {
    pub id: RequestId,
    pub method: String,
    pub url: String,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub request_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceView {
    pub workspace_id: String,
    pub workspace_name: String,
    pub format_version: u32,
    pub collections: Vec<Collection>,
    pub requests: Vec<RequestSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldIssue {
    pub field: String,
    pub message: String,
}

impl FieldIssue {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

/// Application-facing error with no transport-specific fields and no secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub field_errors: Vec<FieldIssue>,
    pub details: BTreeMap<String, String>,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable,
            field_errors: Vec::new(),
            details: BTreeMap::new(),
        }
    }

    pub fn validation(message: impl Into<String>, field_errors: Vec<FieldIssue>) -> Self {
        Self {
            code: error_codes::INVALID_INPUT.to_owned(),
            message: message.into(),
            retryable: false,
            field_errors,
            details: BTreeMap::new(),
        }
    }

    pub fn conflict(current_revision: &str) -> Self {
        let mut details = BTreeMap::new();
        details.insert("currentRevision".to_owned(), current_revision.to_owned());
        Self {
            code: error_codes::SAVE_CONFLICT.to_owned(),
            message: "The request was changed after this draft was loaded".to_owned(),
            retryable: false,
            field_errors: Vec::new(),
            details,
        }
    }

    pub fn storage(message: impl Into<String>) -> Self {
        Self::new(error_codes::STORAGE_ERROR, message, false)
    }

    /// Another OS process currently holds the workspace write lock. The message is fixed and
    /// never contains filesystem paths or credentials.
    pub fn workspace_locked() -> Self {
        Self::new(
            error_codes::WORKSPACE_LOCKED,
            "Workspace is locked by another process",
            true,
        )
    }

    /// TLS negotiation failed. The message is fixed and never includes certificate chains,
    /// URLs/query strings, headers, cookies or internal error strings.
    pub fn tls_failed() -> Self {
        Self::new(error_codes::TLS_ERROR, "TLS handshake failed", false)
    }

    pub fn with_detail(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.details.insert(key.into(), value.into());
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionStatus {
    Success,
    HttpError,
    TransportFailed,
    Cancelled,
}

impl ExecutionStatus {
    pub fn as_wire_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::HttpError => "httpError",
            Self::TransportFailed => "transportFailed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse_wire(value: &str) -> Option<Self> {
        match value {
            "success" => Some(Self::Success),
            "httpError" => Some(Self::HttpError),
            "transportFailed" => Some(Self::TransportFailed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelOutcomeKind {
    Requested,
    AlreadyRequested,
    AlreadyFinished,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelResult {
    pub execution_id: ExecutionId,
    pub outcome: CancelOutcomeKind,
}

/// Redacted request digest persisted in history. Never contains a body or secret value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestDigest {
    pub method: String,
    pub url: String,
    pub headers: Vec<KeyValue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionRecord {
    pub execution_id: ExecutionId,
    pub request_id: Option<RequestId>,
    pub request: RequestDigest,
    pub status: ExecutionStatus,
    pub http_status: Option<u16>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub started_at: Timestamp,
    pub finished_at: Timestamp,
    pub duration_ms: u64,
    pub body_size_bytes: u64,
    pub blob_ref: Option<String>,
    pub preview_truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryPage {
    pub items: Vec<ExecutionRecord>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodySlice {
    pub execution_id: ExecutionId,
    pub offset: u64,
    pub data: Vec<u8>,
    pub total_bytes: u64,
    pub eof: bool,
    pub utf8_valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventEnvelope {
    pub execution_id: ExecutionId,
    pub sequence: u64,
    pub timestamp: Timestamp,
}

/// Domain event kind: the single discriminant that maps to the IPC tagged union.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionEventKind {
    Started,
    ResponseMetadata {
        status_code: u16,
        headers: Vec<KeyValue>,
    },
    Progress {
        received_bytes: u64,
    },
    Preview {
        text: String,
        truncated: bool,
        invalid_utf8: bool,
    },
    Completed {
        status_code: u16,
        duration_ms: u64,
        body_size_bytes: u64,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    },
    Failed {
        error: AppError,
        duration_ms: u64,
        body_size_bytes: u64,
        http_status: Option<u16>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    },
    Cancelled {
        duration_ms: u64,
        body_size_bytes: u64,
        http_status: Option<u16>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionEvent {
    pub envelope: EventEnvelope,
    pub kind: ExecutionEventKind,
}

/// True when a pair has a stable identity and a revision.
pub fn validate_request_content(draft: &RequestDraft) -> Vec<FieldIssue> {
    let mut issues = Vec::new();

    if draft.method.is_empty()
        || draft.method.len() > limits::MAX_METHOD_BYTES
        || !draft
            .method
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte == b'-')
    {
        issues.push(FieldIssue::new(
            "method",
            "Method must be 1-16 uppercase ASCII letters (for example GET or POST)",
        ));
    }

    validate_url(&draft.url, &mut issues);

    if draft.headers.len() > limits::MAX_HEADERS {
        issues.push(FieldIssue::new(
            "headers",
            format!("At most {} header rows are allowed", limits::MAX_HEADERS),
        ));
    }
    for (index, header) in draft.headers.iter().enumerate() {
        if !header.enabled {
            continue;
        }
        if !is_valid_header_name(&header.key) {
            issues.push(FieldIssue::new(
                format!("headers[{index}].key"),
                "Enabled header names must use valid HTTP token characters",
            ));
        }
        if !is_valid_header_value(&header.value) {
            issues.push(FieldIssue::new(
                format!("headers[{index}].value"),
                "Header values must not contain CR, LF or NUL",
            ));
        }
    }

    if draft.body_kind == BodyKind::Json {
        if let Err(error) = serde_json::from_str::<serde_json::Value>(&draft.body) {
            issues.push(FieldIssue::new(
                "body",
                format!("Body is not valid JSON: {error}"),
            ));
        }
    }

    if draft.timeout_ms < limits::MIN_TIMEOUT_MS || draft.timeout_ms > limits::MAX_TIMEOUT_MS {
        issues.push(FieldIssue::new(
            "timeoutMs",
            format!(
                "Timeout must be between {} and {} ms",
                limits::MIN_TIMEOUT_MS,
                limits::MAX_TIMEOUT_MS
            ),
        ));
    }

    issues
}

/// Save adds optimistic concurrency preconditions to content validation.
pub fn validate_save_draft(draft: &RequestDraft) -> Vec<FieldIssue> {
    let mut issues = validate_request_content(draft);
    match (&draft.id, &draft.base_revision) {
        (Some(id), _) => {
            if !is_safe_local_id(id.as_str()) || !id.as_str().starts_with("req-") {
                issues.push(FieldIssue::new(
                    "id",
                    "Request id must be a stable req- identifier containing only ASCII letters, digits, '-' or '_'",
                ));
            }
            if draft.base_revision.as_deref().is_none_or(str::is_empty) {
                issues.push(FieldIssue::new(
                    "baseRevision",
                    "baseRevision is required when saving an existing request",
                ));
            }
        }
        (None, Some(_)) => issues.push(FieldIssue::new(
            "baseRevision",
            "baseRevision must be absent when creating a new request",
        )),
        (None, None) => {}
    }
    issues
}

fn validate_url(raw: &str, issues: &mut Vec<FieldIssue>) {
    if raw.is_empty() {
        issues.push(FieldIssue::new("url", "URL is required"));
        return;
    }
    if raw.len() > limits::MAX_URL_BYTES {
        issues.push(FieldIssue::new(
            "url",
            format!("URL must be at most {} bytes", limits::MAX_URL_BYTES),
        ));
        return;
    }
    if raw.trim() != raw {
        issues.push(FieldIssue::new(
            "url",
            "URL must not contain leading or trailing whitespace",
        ));
        return;
    }
    match Url::parse(raw) {
        Ok(url)
            if matches!(url.scheme(), "http" | "https")
                && url.host_str().is_some_and(|h| !h.is_empty()) => {}
        _ => issues.push(FieldIssue::new(
            "url",
            "URL must be an absolute http:// or https:// URL with a host",
        )),
    }
}

fn is_valid_header_name(raw: &str) -> bool {
    !raw.is_empty()
        && raw.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(
                    byte,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

fn is_valid_header_value(raw: &str) -> bool {
    raw.bytes()
        .all(|byte| byte == b'\t' || (0x20..=0x7e).contains(&byte) || byte >= 0x80)
}

/// Unique URL + independent query merge rule:
/// parsed URL query pairs first (order and duplicates kept), then enabled independent
/// query rows appended in order. Disabled query rows are ignored for execution.
pub fn resolve_url(raw_url: &str, query: &[KeyValue]) -> Option<String> {
    let mut url = Url::parse(raw_url).ok()?;
    let mut pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    let mut appended = false;
    for item in query.iter().filter(|item| item.enabled) {
        pairs.push((item.key.clone(), item.value.clone()));
        appended = true;
    }
    if appended {
        let mut serializer = url.query_pairs_mut();
        serializer.clear();
        serializer.extend_pairs(pairs);
    }
    Some(url.to_string())
}

const SENSITIVE_HEADER_KEYS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "api-key",
    "apikey",
    "token",
    "password",
    "secret",
];

fn is_sensitive_header_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    SENSITIVE_HEADER_KEYS
        .iter()
        .any(|needle| lower == *needle || lower.contains("token") || lower.contains("secret"))
}

const SENSITIVE_QUERY_NEEDLES: &[&str] = &[
    "token",
    "key",
    "secret",
    "password",
    "passwd",
    "auth",
    "signature",
    "sig",
    "credential",
];

fn is_sensitive_query_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    SENSITIVE_QUERY_NEEDLES
        .iter()
        .any(|needle| lower.contains(needle))
}

pub fn redact_header(header: &KeyValue) -> KeyValue {
    if is_sensitive_header_name(&header.key) {
        KeyValue {
            key: header.key.clone(),
            value: "[REDACTED]".to_owned(),
            enabled: header.enabled,
        }
    } else {
        header.clone()
    }
}

pub fn redact_url(raw: &str) -> String {
    let Ok(mut url) = Url::parse(raw) else {
        return "[unparseable-url]".to_owned();
    };
    let _ = url.set_username("");
    let _ = url.set_password(None);
    if url.query().is_some() {
        let pairs: Vec<(String, String)> = url
            .query_pairs()
            .map(|(key, value)| {
                let owned_key = key.into_owned();
                let owned_value = if is_sensitive_query_key(&owned_key) {
                    "[REDACTED]".to_owned()
                } else {
                    value.into_owned()
                };
                (owned_key, owned_value)
            })
            .collect();
        let mut serializer = url.query_pairs_mut();
        serializer.clear();
        serializer.extend_pairs(pairs);
    }
    url.to_string()
}

pub fn request_digest(method: &str, resolved_url: &str, headers: &[KeyValue]) -> RequestDigest {
    RequestDigest {
        method: method.to_owned(),
        url: redact_url(resolved_url),
        headers: headers.iter().map(redact_header).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_draft() -> RequestDraft {
        RequestDraft {
            id: None,
            method: "POST".into(),
            url: "http://127.0.0.1:8787/echo".into(),
            query: vec![],
            headers: vec![KeyValue::enabled("Content-Type", "application/json")],
            body_kind: BodyKind::Json,
            body: "{\"a\":1}".into(),
            hooks: RequestHooks::default(),
            timeout_ms: 30_000,
            base_revision: None,
        }
    }

    #[test]
    fn timestamp_parses_offsets_to_utc_and_rejects_invalid() {
        let parsed = Timestamp::parse_rfc3339("2026-12-21T08:00:00+08:00").unwrap();
        assert_eq!(parsed.to_rfc3339(), "2026-12-21T00:00:00Z");
        assert!(Timestamp::parse_rfc3339("2026-12-21T00:00:00Z").is_ok());
        assert!(Timestamp::parse_rfc3339("2026-13-40T00:00:00Z").is_err());
        assert!(Timestamp::parse_rfc3339("2026-12-21 00:00:00").is_err());
        assert!(Timestamp::parse_rfc3339("not-a-time").is_err());
    }

    #[test]
    fn validation_accepts_minimal_post_and_rejects_bad_fields() {
        assert!(validate_request_content(&sample_draft()).is_empty());
        let mut bad = sample_draft();
        bad.method = "post".into();
        bad.url = "file:///etc/passwd".into();
        bad.body = "{broken".into();
        bad.timeout_ms = 0;
        bad.headers.push(KeyValue::enabled("bad header", "x\r\ny"));
        let issues = validate_request_content(&bad);
        let fields: Vec<&str> = issues.iter().map(|issue| issue.field.as_str()).collect();
        assert!(fields.contains(&"method"));
        assert!(fields.contains(&"url"));
        assert!(fields.contains(&"body"));
        assert!(fields.contains(&"timeoutMs"));
        assert!(fields.contains(&"headers[1].key"));
        assert!(fields.contains(&"headers[1].value"));
    }

    #[test]
    fn disabled_header_is_preserved_and_ignored_for_execution_validation() {
        let mut draft = sample_draft();
        draft.headers.push(KeyValue {
            key: "x disabled".into(),
            value: "a\r\nb".into(),
            enabled: false,
        });
        assert!(validate_request_content(&draft).is_empty());
    }

    #[test]
    fn save_requires_base_revision_for_existing_requests() {
        let mut draft = sample_draft();
        draft.id = Some(RequestId("req-abc".into()));
        let issues = validate_save_draft(&draft);
        assert!(issues.iter().any(|issue| issue.field == "baseRevision"));
        draft.base_revision = Some("rev-1".into());
        assert!(validate_save_draft(&draft).is_empty());

        let mut new_draft = sample_draft();
        new_draft.base_revision = Some("rev-1".into());
        assert!(validate_save_draft(&new_draft)
            .iter()
            .any(|issue| issue.field == "baseRevision"));
    }

    #[test]
    fn query_merge_rule_keeps_url_pairs_then_appends_enabled_rows() {
        let merged = resolve_url(
            "http://example.test/p?a=1&a=2",
            &[
                KeyValue::enabled("b", "3"),
                KeyValue {
                    key: "a".into(),
                    value: "4".into(),
                    enabled: false,
                },
                KeyValue::enabled("q", "a b"),
            ],
        )
        .unwrap();
        assert_eq!(merged, "http://example.test/p?a=1&a=2&b=3&q=a+b");
        let unchanged = resolve_url("http://example.test/p?a=1", &[]).unwrap();
        assert_eq!(unchanged, "http://example.test/p?a=1");
    }

    #[test]
    fn redaction_strips_credentials_and_secret_headers_but_keeps_structure() {
        let digest = request_digest(
            "POST",
            "http://alice:secret@example.test/api?token=abc&page=2",
            &[
                KeyValue::enabled("Authorization", "Bearer top-secret"),
                KeyValue::enabled("X-Custom", "visible"),
                KeyValue {
                    key: "Cookie".into(),
                    value: "sid=1".into(),
                    enabled: false,
                },
            ],
        );
        assert!(!digest.url.contains("alice"));
        assert!(!digest.url.contains("secret@"));
        assert!(digest.url.contains("page=2"));
        assert!(digest.url.contains("token=%5BREDACTED%5D"));
        assert_eq!(digest.headers[0].value, "[REDACTED]");
        assert_eq!(digest.headers[1].value, "visible");
        assert_eq!(digest.headers[2].value, "[REDACTED]");
        assert!(!digest.headers[2].enabled);
    }
}
