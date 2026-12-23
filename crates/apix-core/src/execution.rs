//! Unified execution pipeline: validation, immutable snapshot, disabled hooks and
//! bounded preview state. No transport or persistence implementation lives here.

use std::fmt;
use std::time::Duration;

use crate::domain::{
    self, ApiKeyLocation, AppError, AuthConfig, AuthParams, BodyKind, EnvironmentVariable,
    ExecutionId, ExecutionStage, FieldIssue, KeyValue, KeychainPort, RequestDraft, RequestHooks,
    RequestId, Timestamp,
};

pub const PIPELINE_STAGES: [ExecutionStage; 9] = [
    ExecutionStage::Validate,
    ExecutionStage::Resolve,
    ExecutionStage::Policy,
    ExecutionStage::Snapshot,
    ExecutionStage::PreHookDisabled,
    ExecutionStage::Transport,
    ExecutionStage::StreamAndPersist,
    ExecutionStage::PostHookDisabled,
    ExecutionStage::Result,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HookStage {
    PreRequest,
    PostResponse,
}

/// Hook slot is reserved in the snapshot, retains any script text, and is always disabled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisabledHook {
    stage: HookStage,
    script: Option<String>,
}

impl DisabledHook {
    pub fn new(stage: HookStage, script: Option<String>) -> Self {
        Self { stage, script }
    }

    pub fn stage(&self) -> HookStage {
        self.stage
    }

    pub fn script(&self) -> Option<&str> {
        self.script.as_deref()
    }

    /// Frozen for M0: no JavaScript engine or script execution is wired.
    pub fn enabled(&self) -> bool {
        false
    }
}

/// Immutable snapshot created before transport starts. Fields are read-only from outside.
#[derive(Clone)]
pub struct ExecutionSnapshot {
    execution_id: ExecutionId,
    request_id: Option<RequestId>,
    method: String,
    url: String,
    headers: Vec<KeyValue>,
    body: Option<Vec<u8>>,
    timeout: Duration,
    pre_hook: DisabledHook,
    post_hook: DisabledHook,
    created_at: Timestamp,
    /// Header names injected by auth whose values must always be redacted in history/debug.
    sensitive_headers: Vec<String>,
    /// Query parameter names injected by auth whose values must always be redacted.
    sensitive_queries: Vec<String>,
    /// Resolved secret plaintexts (env secret variables and auth secrets) collected for this
    /// execution only. Never printed by `Debug`; used to replace values in history/debug output.
    sensitive_values: Vec<String>,
}

impl fmt::Debug for ExecutionSnapshot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let headers: Vec<KeyValue> = self
            .headers
            .iter()
            .map(|header| {
                domain::redact_header_with_forced_and_values(
                    header,
                    &self.sensitive_headers,
                    &self.sensitive_values,
                )
            })
            .collect();
        formatter
            .debug_struct("ExecutionSnapshot")
            .field("execution_id", &self.execution_id)
            .field("request_id", &self.request_id)
            .field("method", &self.method)
            .field(
                "url",
                &domain::redact_url_with_forced_and_values(
                    &self.url,
                    &self.sensitive_queries,
                    &self.sensitive_values,
                ),
            )
            .field("headers", &headers)
            .field("body_bytes", &self.body.as_ref().map(Vec::len))
            .field("timeout", &self.timeout)
            .field("pre_hook", &self.pre_hook)
            .field("post_hook", &self.post_hook)
            .field("created_at", &self.created_at)
            .finish()
    }
}

/// Authentication material resolved for snapshot preparation. The keychain is queried inside
/// `prepare_snapshot` after variable interpolation and before URL resolution.
#[derive(Clone, Copy)]
pub struct ExecutionAuth<'a> {
    pub config: &'a AuthConfig,
    pub keychain: &'a dyn KeychainPort,
}

impl ExecutionSnapshot {
    pub fn execution_id(&self) -> &ExecutionId {
        &self.execution_id
    }

    pub fn request_id(&self) -> Option<&RequestId> {
        self.request_id.as_ref()
    }

    pub fn method(&self) -> &str {
        &self.method
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    pub fn headers(&self) -> &[KeyValue] {
        &self.headers
    }

    pub fn body(&self) -> Option<&[u8]> {
        self.body.as_deref()
    }

    pub fn timeout(&self) -> Duration {
        self.timeout
    }

    pub fn timeout_ms(&self) -> u64 {
        self.timeout.as_millis().try_into().unwrap_or(u64::MAX)
    }

    pub fn sensitive_header_names(&self) -> &[String] {
        &self.sensitive_headers
    }

    pub fn sensitive_query_names(&self) -> &[String] {
        &self.sensitive_queries
    }

    /// Resolved secret plaintexts for this execution; callers must only use it for redaction.
    pub fn sensitive_values(&self) -> &[String] {
        &self.sensitive_values
    }

    pub fn pre_hook(&self) -> &DisabledHook {
        &self.pre_hook
    }

    pub fn post_hook(&self) -> &DisabledHook {
        &self.post_hook
    }

    pub fn created_at(&self) -> Timestamp {
        self.created_at
    }
}

fn invalid_auth_secret() -> AppError {
    AppError::validation(
        "Request validation failed",
        vec![FieldIssue::new(
            "authRef",
            "Authentication secret cannot be used in this request",
        )],
    )
}

/// Validate, resolve and freeze a request into an immutable execution snapshot.
/// Order: variable interpolation -> content validation -> auth conflict check and secret lookup
/// -> URL query merge -> header/body construction. Auth secrets never leave this function except
/// in the transport-bound snapshot headers/query and are marked for deterministic redaction.
pub fn prepare_snapshot(
    draft: &RequestDraft,
    execution_id: ExecutionId,
    created_at: Timestamp,
    variables: &[EnvironmentVariable],
    auth: Option<ExecutionAuth<'_>>,
    keychain: &dyn KeychainPort,
) -> Result<ExecutionSnapshot, AppError> {
    let resolved_request = domain::resolve_request_draft_variables(draft, variables, keychain)?;
    let mut sensitive_values = resolved_request.secret_values;
    let mut resolved = resolved_request.draft;
    resolved.method = domain::normalize_method(&resolved.method);
    let issues = domain::validate_request_content(&resolved);
    if !issues.is_empty() {
        return Err(AppError::validation("Request validation failed", issues));
    }

    let mut sensitive_headers: Vec<String> = Vec::new();
    let mut sensitive_queries: Vec<String> = Vec::new();
    let mut injected_header: Option<KeyValue> = None;
    let mut injected_query: Option<KeyValue> = None;
    if let Some(auth) = auth {
        let conflicts = domain::validate_auth_header_conflict(&resolved.headers, auth.config);
        if !conflicts.is_empty() {
            return Err(AppError::validation("Request validation failed", conflicts));
        }
        let secret = auth
            .keychain
            .get_secret(auth.config.secret_ref().account())
            .map_err(domain::keychain_error_to_app)?;
        if !secret.is_empty() && !sensitive_values.contains(&secret) {
            sensitive_values.push(secret.clone());
        }
        match &auth.config.params {
            AuthParams::Bearer { .. } => {
                let value = format!("Bearer {secret}");
                if !domain::is_valid_header_value(&value) {
                    return Err(invalid_auth_secret());
                }
                sensitive_headers.push("Authorization".to_owned());
                injected_header = Some(KeyValue::enabled("Authorization", value));
            }
            AuthParams::Basic { username, .. } => {
                use base64::Engine as _;
                let encoded = base64::engine::general_purpose::STANDARD
                    .encode(format!("{username}:{secret}").as_bytes());
                sensitive_headers.push("Authorization".to_owned());
                injected_header = Some(KeyValue::enabled(
                    "Authorization",
                    format!("Basic {encoded}"),
                ));
            }
            AuthParams::ApiKey {
                api_key_name,
                api_key_location,
                ..
            } => match api_key_location {
                ApiKeyLocation::Header => {
                    if !domain::is_valid_header_name(api_key_name)
                        || !domain::is_valid_header_value(&secret)
                    {
                        return Err(invalid_auth_secret());
                    }
                    sensitive_headers.push(api_key_name.clone());
                    injected_header = Some(KeyValue::enabled(api_key_name.clone(), secret));
                }
                ApiKeyLocation::Query => {
                    if !domain::is_valid_api_key_name(api_key_name, ApiKeyLocation::Query) {
                        return Err(invalid_auth_secret());
                    }
                    sensitive_queries.push(api_key_name.clone());
                    injected_query = Some(KeyValue::enabled(api_key_name.clone(), secret));
                }
            },
        }
    }

    if let Some(query) = injected_query {
        resolved.query.push(query);
    }
    let path_resolved_url = domain::replace_path_placeholders(&resolved.url, &resolved.path_params)
        .map_err(|issues| AppError::validation("Request validation failed", issues))?;
    let url = domain::resolve_url(&path_resolved_url, &resolved.query).ok_or_else(|| {
        AppError::validation(
            "Request validation failed",
            vec![FieldIssue::new("url", "Invalid URL")],
        )
    })?;

    let mut generated_content_type: Option<String> = None;
    let body = match resolved.body_kind {
        BodyKind::None => None,
        BodyKind::Json | BodyKind::Raw | BodyKind::Xml => Some(resolved.body.as_bytes().to_vec()),
        BodyKind::FormUrlEncoded => {
            Some(domain::encode_form_fields(&resolved.form_fields).into_bytes())
        }
        BodyKind::Binary => {
            Some(domain::decode_base64_strict(&resolved.body).ok_or_else(|| {
                AppError::validation(
                    "Request validation failed",
                    vec![FieldIssue::new("body", "Binary body must be valid base64")],
                )
            })?)
        }
        BodyKind::Graphql => {
            let envelope = domain::build_graphql_body(
                &resolved.body,
                &resolved.graphql_variables,
                resolved.graphql_operation_name.as_deref(),
            )
            .map_err(|issue| AppError::validation("Request validation failed", vec![issue]))?;
            Some(envelope)
        }
        BodyKind::FormData => {
            let seed = format!("{}:{}", execution_id.as_str(), created_at.to_rfc3339());
            let (bytes, content_type) =
                domain::build_multipart_payload(&resolved.multipart_fields, &seed).map_err(
                    |issue| AppError::validation("Request validation failed", vec![issue]),
                )?;
            generated_content_type = Some(content_type);
            Some(bytes)
        }
    };

    let mut headers: Vec<KeyValue> = resolved
        .headers
        .iter()
        .filter(|header| header.enabled)
        .cloned()
        .collect();
    if let Some(header) = injected_header {
        headers.push(header);
    }
    let has_content_type = headers
        .iter()
        .any(|header| header.key.eq_ignore_ascii_case("content-type"));
    match resolved.body_kind {
        BodyKind::FormData => {
            headers.retain(|header| !header.key.eq_ignore_ascii_case("content-type"));
            if let Some(content_type) = generated_content_type {
                headers.push(KeyValue::enabled("Content-Type", content_type));
            }
        }
        BodyKind::Json | BodyKind::Graphql if !has_content_type => {
            headers.push(KeyValue::enabled("Content-Type", domain::JSON_MEDIA_TYPE));
        }
        BodyKind::FormUrlEncoded if !has_content_type => {
            headers.push(KeyValue::enabled(
                "Content-Type",
                domain::FORM_URLENCODED_MEDIA_TYPE,
            ));
        }
        BodyKind::Xml if !has_content_type => {
            headers.push(KeyValue::enabled("Content-Type", domain::XML_MEDIA_TYPE));
        }
        BodyKind::Binary if !has_content_type => {
            headers.push(KeyValue::enabled("Content-Type", domain::BINARY_MEDIA_TYPE));
        }
        _ => {}
    }

    let hooks: &RequestHooks = &draft.hooks;
    Ok(ExecutionSnapshot {
        execution_id,
        request_id: draft.id.clone(),
        method: resolved.method,
        url,
        headers,
        body,
        timeout: Duration::from_millis(resolved.timeout_ms),
        pre_hook: DisabledHook::new(HookStage::PreRequest, hooks.pre_request.clone()),
        post_hook: DisabledHook::new(HookStage::PostResponse, hooks.post_response.clone()),
        created_at,
        sensitive_headers,
        sensitive_queries,
        sensitive_values,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewUpdate {
    pub text: String,
    pub truncated: bool,
    pub invalid_utf8: bool,
}

/// Incremental, memory-bounded preview collector for one response body.
/// Keeps at most `limit` raw bytes, emits UTF-8 chunks no larger than `event_max` bytes,
/// preserves multi-byte characters across network chunks and replaces invalid sequences.
#[derive(Debug, Clone)]
pub struct PreviewState {
    limit: usize,
    event_max: usize,
    accepted_bytes: usize,
    truncated: bool,
    truncated_reported: bool,
    invalid_utf8: bool,
    pending: Vec<u8>,
    decoded: String,
}

impl PreviewState {
    pub fn new(limit: usize, event_max: usize) -> Self {
        Self {
            limit,
            event_max: event_max.max(1),
            accepted_bytes: 0,
            truncated: false,
            truncated_reported: false,
            invalid_utf8: false,
            pending: Vec::new(),
            decoded: String::new(),
        }
    }

    pub fn push_chunk(&mut self, chunk: &[u8]) -> Vec<PreviewUpdate> {
        let remaining = self.limit.saturating_sub(self.accepted_bytes);
        let take = remaining.min(chunk.len());
        if take < chunk.len() {
            self.truncated = true;
        }
        if take > 0 {
            self.accepted_bytes += take;
            self.pending.extend_from_slice(&chunk[..take]);
            self.decode_pending(false);
        }
        self.drain_events()
    }

    pub fn finish(&mut self) -> Vec<PreviewUpdate> {
        self.decode_pending(true);
        self.drain_events()
    }

    /// Cancellation stops reading: discard any trailing incomplete sequence.
    pub fn abandon_pending(&mut self) -> Vec<PreviewUpdate> {
        self.pending.clear();
        self.drain_events()
    }

    pub fn truncated(&self) -> bool {
        self.truncated
    }

    pub fn invalid_utf8(&self) -> bool {
        self.invalid_utf8
    }

    fn decode_pending(&mut self, finalize: bool) {
        loop {
            if self.pending.is_empty() {
                break;
            }
            let state = match std::str::from_utf8(&self.pending) {
                Ok(_) => Ok(()),
                Err(error) => Err((error.valid_up_to(), error.error_len())),
            };
            match state {
                Ok(()) => {
                    let text = String::from_utf8_lossy(&self.pending).into_owned();
                    self.decoded.push_str(&text);
                    self.pending.clear();
                    break;
                }
                Err((valid, error_len)) => {
                    if valid > 0 {
                        if let Ok(text) = std::str::from_utf8(&self.pending[..valid]) {
                            self.decoded.push_str(text);
                        }
                        self.pending.drain(..valid);
                        continue;
                    }
                    match error_len {
                        Some(invalid_len) => {
                            self.invalid_utf8 = true;
                            self.decoded.push('\u{FFFD}');
                            let drain_len = invalid_len.min(self.pending.len());
                            self.pending.drain(..drain_len);
                        }
                        None => {
                            if finalize {
                                self.invalid_utf8 = true;
                                self.decoded.push('\u{FFFD}');
                                self.pending.clear();
                            }
                            break;
                        }
                    }
                }
            }
        }
    }

    fn drain_events(&mut self) -> Vec<PreviewUpdate> {
        let mut updates = Vec::new();
        while !self.decoded.is_empty() {
            let mut split = self.event_max.min(self.decoded.len());
            while split > 0 && !self.decoded.is_char_boundary(split) {
                split -= 1;
            }
            if split == 0 {
                split = self.decoded.len();
            }
            let text: String = self.decoded.drain(..split).collect();
            let truncated = self.truncated;
            if truncated {
                self.truncated_reported = true;
            }
            updates.push(PreviewUpdate {
                text,
                truncated,
                invalid_utf8: self.invalid_utf8,
            });
        }
        if self.truncated && !self.truncated_reported {
            self.truncated_reported = true;
            updates.push(PreviewUpdate {
                text: String::new(),
                truncated: true,
                invalid_utf8: self.invalid_utf8,
            });
        }
        updates
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        limits, BodyKind, EnvironmentVariable, KeyValue, KeychainError, RequestHooks,
    };

    struct NoopKeychain;

    impl KeychainPort for NoopKeychain {
        fn set_secret(&self, _account: &str, _value: &str) -> Result<(), KeychainError> {
            Err(KeychainError::Unavailable)
        }

        fn get_secret(&self, _account: &str) -> Result<String, KeychainError> {
            Err(KeychainError::NotFound)
        }

        fn delete_secret(&self, _account: &str) -> Result<(), KeychainError> {
            Err(KeychainError::Unavailable)
        }

        fn list_accounts(&self) -> Result<Vec<String>, KeychainError> {
            Err(KeychainError::Unavailable)
        }
    }

    fn draft() -> RequestDraft {
        RequestDraft {
            id: None,
            name: None,
            method: "POST".into(),
            url: "http://127.0.0.1:8787/echo".into(),
            query: vec![KeyValue::enabled("x", "1")],
            headers: vec![
                KeyValue {
                    key: "X-One".into(),
                    value: "1".into(),
                    enabled: true,
                },
                KeyValue {
                    key: "X-One".into(),
                    value: "2".into(),
                    enabled: true,
                },
                KeyValue {
                    key: "X-Off".into(),
                    value: "no".into(),
                    enabled: false,
                },
            ],
            body_kind: BodyKind::Json,
            body: "{\"ok\":true}".into(),
            form_fields: vec![],
            hooks: RequestHooks {
                pre_request: Some("throw new Error('must not run')".into()),
                post_response: Some("console.log('must not run')".into()),
            },
            timeout_ms: 30_000,
            base_revision: None,
            auth_ref: None,
            path_params: vec![],
            multipart_fields: vec![],
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
        }
    }

    #[test]
    fn hooks_are_reserved_disabled_and_policy_precedes_transport() {
        let policy = PIPELINE_STAGES
            .iter()
            .position(|stage| *stage == domain::ExecutionStage::Policy)
            .unwrap();
        let transport = PIPELINE_STAGES
            .iter()
            .position(|stage| *stage == domain::ExecutionStage::Transport)
            .unwrap();
        assert!(policy < transport);
        let snapshot = prepare_snapshot(
            &draft(),
            ExecutionId("exec-test".into()),
            Timestamp::parse_rfc3339("2026-12-21T00:00:00Z").unwrap(),
            &[],
            None,
            &NoopKeychain,
        )
        .unwrap();
        assert!(!snapshot.pre_hook().enabled());
        assert!(!snapshot.post_hook().enabled());
        assert_eq!(
            snapshot.pre_hook().script(),
            Some("throw new Error('must not run')")
        );
        assert_eq!(
            snapshot.post_hook().script(),
            Some("console.log('must not run')")
        );
    }

    #[test]
    fn snapshot_is_resolved_ordered_and_adds_json_content_type() {
        let snapshot = prepare_snapshot(
            &draft(),
            ExecutionId("exec-test".into()),
            Timestamp::parse_rfc3339("2026-12-21T00:00:00Z").unwrap(),
            &[],
            None,
            &NoopKeychain,
        )
        .unwrap();
        assert_eq!(snapshot.method(), "POST");
        assert_eq!(snapshot.url(), "http://127.0.0.1:8787/echo?x=1");
        assert_eq!(snapshot.headers().len(), 3);
        assert_eq!(snapshot.headers()[0].value, "1");
        assert_eq!(snapshot.headers()[1].value, "2");
        assert_eq!(snapshot.headers()[2].key, "Content-Type");
        assert_eq!(snapshot.headers()[2].value, "application/json");
        assert_eq!(snapshot.body(), Some(&b"{\"ok\":true}"[..]));
        assert_eq!(snapshot.timeout_ms(), 30_000);
    }

    #[test]
    fn snapshot_normalizes_method_case_and_accepts_seven_methods() {
        for method in ["GET", "POST", "PUT", "DELETE", "PATCH", "HEAD", "OPTIONS"] {
            let mut input = draft();
            input.method = method.to_ascii_lowercase();
            let snapshot = prepare_snapshot(
                &input,
                ExecutionId("exec-method".into()),
                Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
                &[],
                None,
                &NoopKeychain,
            )
            .unwrap();
            assert_eq!(snapshot.method(), method);
        }
    }

    #[test]
    fn snapshot_form_urlencoded_encodes_special_chars_skips_disabled_and_adds_content_type() {
        let mut input = draft();
        input.method = "post".into();
        input.body_kind = BodyKind::FormUrlEncoded;
        input.body = "ignored because form rows are authoritative".into();
        input.form_fields = vec![
            KeyValue::enabled("na me&=", "a b&c=d中文+%"),
            KeyValue {
                key: "off".into(),
                value: "x".into(),
                enabled: false,
            },
            KeyValue::enabled("tag", "1"),
            KeyValue::enabled("tag", "2"),
        ];
        let snapshot = prepare_snapshot(
            &input,
            ExecutionId("exec-form".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &[],
            None,
            &NoopKeychain,
        )
        .unwrap();
        assert_eq!(snapshot.method(), "POST");
        assert_eq!(
            snapshot.body(),
            Some(&b"na+me%26%3D=a+b%26c%3Dd%E4%B8%AD%E6%96%87%2B%25&tag=1&tag=2"[..])
        );
        let content_types: Vec<&str> = snapshot
            .headers()
            .iter()
            .filter(|header| header.key.eq_ignore_ascii_case("content-type"))
            .map(|header| header.value.as_str())
            .collect();
        assert_eq!(content_types, vec!["application/x-www-form-urlencoded"]);
    }

    #[test]
    fn snapshot_form_urlencoded_handles_empty_and_respects_compatible_or_disabled_content_type() {
        let mut empty = draft();
        empty.body_kind = BodyKind::FormUrlEncoded;
        empty.body = String::new();
        empty.form_fields = vec![
            KeyValue {
                key: "off".into(),
                value: "x".into(),
                enabled: false,
            },
            KeyValue {
                key: "also-off".into(),
                value: "y".into(),
                enabled: false,
            },
        ];
        empty.headers = vec![KeyValue {
            key: "Content-Type".into(),
            value: "application/json".into(),
            enabled: false,
        }];
        let snapshot = prepare_snapshot(
            &empty,
            ExecutionId("exec-empty-form".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &[],
            None,
            &NoopKeychain,
        )
        .unwrap();
        assert_eq!(snapshot.body(), Some(&b""[..]));
        let content_types: Vec<&str> = snapshot
            .headers()
            .iter()
            .filter(|header| header.key.eq_ignore_ascii_case("content-type"))
            .map(|header| header.value.as_str())
            .collect();
        assert_eq!(content_types, vec!["application/x-www-form-urlencoded"]);

        let mut compatible = draft();
        compatible.body_kind = BodyKind::FormUrlEncoded;
        compatible.form_fields = vec![KeyValue::enabled("a", "b")];
        compatible.headers = vec![KeyValue::enabled(
            "content-type",
            "application/x-www-form-urlencoded; charset=utf-8",
        )];
        let snapshot = prepare_snapshot(
            &compatible,
            ExecutionId("exec-form-compatible".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &[],
            None,
            &NoopKeychain,
        )
        .unwrap();
        let content_types: Vec<&str> = snapshot
            .headers()
            .iter()
            .filter(|header| header.key.eq_ignore_ascii_case("content-type"))
            .map(|header| header.value.as_str())
            .collect();
        assert_eq!(
            content_types,
            vec!["application/x-www-form-urlencoded; charset=utf-8"]
        );

        let mut conflicting = compatible;
        conflicting.headers = vec![KeyValue::enabled("Content-Type", "application/json")];
        let error = prepare_snapshot(
            &conflicting,
            ExecutionId("exec-form-conflict".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &[],
            None,
            &NoopKeychain,
        )
        .unwrap_err();
        assert_eq!(error.code, crate::domain::error_codes::INVALID_INPUT);
        assert!(error
            .field_errors
            .iter()
            .any(|issue| issue.field == "headers[0].value"));
    }

    #[test]
    fn preview_bounds_bytes_handles_split_utf8_and_reports_truncation() {
        let mut state = PreviewState::new(16, 4);
        let text = "你好世界abcdEFGH".as_bytes();
        let mut updates = Vec::new();
        // Split a multi-byte character across chunks.
        for chunk in text.chunks(2) {
            updates.extend(state.push_chunk(chunk));
        }
        updates.extend(state.finish());
        let combined: String = updates.iter().map(|update| update.text.as_str()).collect();
        assert_eq!(combined, "你好世界abcd");
        assert!(updates.iter().all(|update| update.text.len() <= 4));
        assert!(updates.iter().any(|update| update.truncated));
        assert!(state.truncated());
        assert!(!state.invalid_utf8());
        assert_eq!(state.accepted_bytes, 16);
    }

    #[test]
    fn preview_replaces_invalid_utf8_and_marks_flag() {
        let mut state = PreviewState::new(limits::PREVIEW_LIMIT_BYTES, 8);
        let mut updates = state.push_chunk(&[b'o', b'k', 0xff, 0xfe, b'!']);
        updates.extend(state.finish());
        let combined: String = updates.iter().map(|update| update.text.as_str()).collect();
        assert!(combined.starts_with("ok"));
        assert!(combined.contains('\u{FFFD}'));
        assert!(updates.last().unwrap().invalid_utf8);
        assert!(state.invalid_utf8());
    }

    #[test]
    fn preview_truncation_of_exact_limit_is_false() {
        let mut state = PreviewState::new(4, 4);
        let mut updates = state.push_chunk(b"abcd");
        updates.extend(state.finish());
        assert!(!state.truncated());
        assert!(updates.iter().all(|update| !update.truncated));
    }

    #[test]
    fn snapshot_interpolates_url_query_headers_body_and_escapes_without_recursing() {
        let mut input = draft();
        input.method = "post".into();
        input.url = r"http://{{host}}:{{port}}/echo?fromUrl={{from_url}}&keep=\{{literal}}".into();
        input.query = vec![
            KeyValue::enabled("q", "{{from_query}}"),
            KeyValue::enabled("{{query_key}}", "{{nested}}"),
        ];
        input.headers = vec![
            KeyValue::enabled("X-Env", "{{header_value}}"),
            KeyValue::enabled("{{header_name}}", "{{host}}"),
        ];
        input.body_kind = BodyKind::Raw;
        input.body = "body={{body_value}} escaped=\\{{body_value}} nested={{nested}}".into();
        let vars = vec![
            EnvironmentVariable::plain("host", "127.0.0.1", true),
            EnvironmentVariable::plain("port", "8787", true),
            EnvironmentVariable::plain("from_url", "a b", true),
            EnvironmentVariable::plain("from_query", "qv", true),
            EnvironmentVariable::plain("query_key", "qk", true),
            EnvironmentVariable::plain("header_value", "hv", true),
            EnvironmentVariable::plain("header_name", "X-Dynamic", true),
            EnvironmentVariable::plain("body_value", "bv", true),
            EnvironmentVariable::plain("nested", "{{host}}", true),
        ];
        let snapshot = prepare_snapshot(
            &input,
            ExecutionId("exec-vars".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &vars,
            None,
            &NoopKeychain,
        )
        .unwrap();
        assert_eq!(snapshot.method(), "POST");
        assert_eq!(
            snapshot.url(),
            "http://127.0.0.1:8787/echo?fromUrl=a+b&keep=%7B%7Bliteral%7D%7D&q=qv&qk=%7B%7Bhost%7D%7D"
        );
        assert_eq!(snapshot.headers()[0].key, "X-Env");
        assert_eq!(snapshot.headers()[0].value, "hv");
        assert_eq!(snapshot.headers()[1].key, "X-Dynamic");
        assert_eq!(snapshot.headers()[1].value, "127.0.0.1");
        assert_eq!(snapshot.headers().len(), 2);
        assert_eq!(
            snapshot.body(),
            Some(&b"body=bv escaped={{body_value}} nested={{host}}"[..])
        );
    }

    #[test]
    fn snapshot_blocks_unresolved_invalid_unclosed_and_invalid_result_url() {
        let mut input = draft();
        input.url = "http://{{missing}}/x".into();
        input.body_kind = BodyKind::None;
        input.body = String::new();
        let error = prepare_snapshot(
            &input,
            ExecutionId("exec-missing".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &[],
            None,
            &NoopKeychain,
        )
        .unwrap_err();
        assert_eq!(error.code, domain::error_codes::VARIABLE_UNRESOLVED);
        assert!(!error.retryable);
        assert_eq!(error.field_errors[0].field, "url");
        assert_eq!(
            error.field_errors[0].message,
            "Unresolved variable: missing"
        );

        input.url = "http://{{bad-name}}/x".into();
        let error = prepare_snapshot(
            &input,
            ExecutionId("exec-badname".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &[],
            None,
            &NoopKeychain,
        )
        .unwrap_err();
        assert_eq!(error.code, domain::error_codes::VARIABLE_UNRESOLVED);

        input.url = "http://{{unclosed/x".into();
        let error = prepare_snapshot(
            &input,
            ExecutionId("exec-unclosed".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &[],
            None,
            &NoopKeychain,
        )
        .unwrap_err();
        assert_eq!(error.code, domain::error_codes::VARIABLE_UNRESOLVED);

        input.url = "{{scheme}}://{{host}}/x".into();
        let vars = vec![
            EnvironmentVariable::plain("scheme", "ftp", true),
            EnvironmentVariable::plain("host", "example.test", true),
        ];
        let error = prepare_snapshot(
            &input,
            ExecutionId("exec-invalid-url".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &vars,
            None,
            &NoopKeychain,
        )
        .unwrap_err();
        assert_eq!(error.code, domain::error_codes::INVALID_INPUT);
        assert!(error.field_errors.iter().any(|issue| issue.field == "url"));
    }

    const AUTH_ID: &str = "auth-0123456789abcdef0123456789abcdef";

    struct TestKeychain {
        entries: std::sync::Mutex<std::collections::BTreeMap<String, String>>,
        failure: Option<KeychainError>,
    }

    impl TestKeychain {
        fn with_secret(account: &str, value: &str) -> Self {
            let mut entries = std::collections::BTreeMap::new();
            entries.insert(account.to_owned(), value.to_owned());
            Self {
                entries: std::sync::Mutex::new(entries),
                failure: None,
            }
        }

        fn failing(error: KeychainError) -> Self {
            Self {
                entries: std::sync::Mutex::new(std::collections::BTreeMap::new()),
                failure: Some(error),
            }
        }
    }

    impl KeychainPort for TestKeychain {
        fn set_secret(&self, account: &str, value: &str) -> Result<(), KeychainError> {
            if let Some(error) = self.failure {
                return Err(error);
            }
            self.entries
                .lock()
                .unwrap()
                .insert(account.to_owned(), value.to_owned());
            Ok(())
        }

        fn get_secret(&self, account: &str) -> Result<String, KeychainError> {
            if let Some(error) = self.failure {
                return Err(error);
            }
            self.entries
                .lock()
                .unwrap()
                .get(account)
                .cloned()
                .ok_or(KeychainError::NotFound)
        }

        fn delete_secret(&self, account: &str) -> Result<(), KeychainError> {
            if let Some(error) = self.failure {
                return Err(error);
            }
            match self.entries.lock().unwrap().remove(account) {
                Some(_) => Ok(()),
                None => Err(KeychainError::NotFound),
            }
        }

        fn list_accounts(&self) -> Result<Vec<String>, KeychainError> {
            if let Some(error) = self.failure {
                return Err(error);
            }
            Ok(self.entries.lock().unwrap().keys().cloned().collect())
        }
    }

    fn auth_config(spec: crate::domain::AuthConfigSpec) -> AuthConfig {
        crate::domain::build_auth_config(
            crate::domain::AuthId(AUTH_ID.to_owned()),
            "Auth".into(),
            "rev-1".into(),
            &spec,
        )
        .unwrap()
    }

    fn bearer_config() -> AuthConfig {
        auth_config(crate::domain::AuthConfigSpec::bearer())
    }

    fn prepared_with_auth(
        input: &RequestDraft,
        variables: &[EnvironmentVariable],
        config: &AuthConfig,
        keychain: &TestKeychain,
    ) -> Result<ExecutionSnapshot, AppError> {
        prepare_snapshot(
            input,
            ExecutionId("exec-auth".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            variables,
            Some(ExecutionAuth { config, keychain }),
            keychain,
        )
    }

    #[test]
    fn bearer_auth_injects_standard_header_after_variable_interpolation_and_redacts_debug() {
        let secret = "synthetic-bearer-value-123";
        let config = bearer_config();
        let keychain = TestKeychain::with_secret(config.secret_ref().account(), secret);
        let mut input = draft();
        input.method = "GET".into();
        input.url = "http://{{host}}/echo".into();
        input.headers = vec![KeyValue::enabled("X-Env", "{{region}}")];
        input.body_kind = BodyKind::None;
        let variables = vec![
            EnvironmentVariable::plain("host", "example.test", true),
            EnvironmentVariable::plain("region", "eu-west", true),
        ];
        let snapshot = prepared_with_auth(&input, &variables, &config, &keychain).unwrap();
        assert_eq!(snapshot.url(), "http://example.test/echo?x=1");
        let header = snapshot
            .headers()
            .iter()
            .find(|header| header.key == "Authorization")
            .unwrap();
        assert_eq!(header.value, format!("Bearer {secret}"));
        assert!(snapshot
            .headers()
            .iter()
            .any(|header| header.key == "X-Env" && header.value == "eu-west"));
        assert_eq!(
            snapshot.sensitive_header_names(),
            ["Authorization".to_owned()]
        );
        assert!(snapshot.sensitive_query_names().is_empty());

        let debug = format!("{snapshot:?}");
        assert!(!debug.contains(secret));
        assert!(debug.contains("[REDACTED]"));
    }

    #[test]
    fn basic_auth_injects_base64_encoded_username_and_password() {
        use base64::Engine as _;
        let password = "synthetic-basic-password-456";
        let config = auth_config(crate::domain::AuthConfigSpec {
            auth_type: crate::domain::AuthType::Basic,
            username: Some("alice".into()),
            api_key_name: None,
            api_key_location: None,
        });
        let keychain = TestKeychain::with_secret(config.secret_ref().account(), password);
        let mut input = draft();
        input.method = "GET".into();
        input.body_kind = BodyKind::None;
        let snapshot = prepared_with_auth(&input, &[], &config, &keychain).unwrap();
        let header = snapshot
            .headers()
            .iter()
            .find(|header| header.key == "Authorization")
            .unwrap();
        let expected =
            base64::engine::general_purpose::STANDARD.encode("alice:synthetic-basic-password-456");
        assert_eq!(header.value, format!("Basic {expected}"));
        let debug = format!("{snapshot:?}");
        assert!(!debug.contains(password));
        assert!(!debug.contains(&expected));
        assert!(debug.contains("[REDACTED]"));
    }

    #[test]
    fn api_key_header_and_query_injections_are_marked_sensitive() {
        let value = "synthetic key&value";
        let header_config = auth_config(crate::domain::AuthConfigSpec {
            auth_type: crate::domain::AuthType::ApiKey,
            username: None,
            api_key_name: Some("X-Custom-Key".into()),
            api_key_location: Some(ApiKeyLocation::Header),
        });
        let keychain = TestKeychain::with_secret(header_config.secret_ref().account(), value);
        let mut input = draft();
        input.method = "GET".into();
        input.body_kind = BodyKind::None;
        let snapshot = prepared_with_auth(&input, &[], &header_config, &keychain).unwrap();
        assert!(snapshot
            .headers()
            .iter()
            .any(|header| header.key == "X-Custom-Key" && header.value == value));
        assert_eq!(
            snapshot.sensitive_header_names(),
            ["X-Custom-Key".to_owned()]
        );
        let debug = format!("{snapshot:?}");
        assert!(!debug.contains(value));
        assert!(debug.contains("[REDACTED]"));

        let query_config = auth_config(crate::domain::AuthConfigSpec {
            auth_type: crate::domain::AuthType::ApiKey,
            username: None,
            api_key_name: Some("api_key".into()),
            api_key_location: Some(ApiKeyLocation::Query),
        });
        let keychain = TestKeychain::with_secret(query_config.secret_ref().account(), value);
        let mut query_input = draft();
        query_input.method = "GET".into();
        query_input.body_kind = BodyKind::None;
        query_input.url = "http://127.0.0.1:8787/echo?first=1".into();
        query_input.query = vec![
            KeyValue::enabled("second", "a b"),
            KeyValue {
                key: "x".into(),
                value: "disabled".into(),
                enabled: false,
            },
        ];
        let snapshot = prepared_with_auth(&query_input, &[], &query_config, &keychain).unwrap();
        assert_eq!(
            snapshot.url(),
            "http://127.0.0.1:8787/echo?first=1&second=a+b&api_key=synthetic+key%26value"
        );
        assert!(snapshot.sensitive_query_names() == ["api_key".to_owned()]);
        assert!(snapshot.sensitive_header_names().is_empty());
        let debug = format!("{snapshot:?}");
        assert!(!debug.contains("synthetic"));
        assert!(!debug.contains("key%26value"));
        assert!(debug.contains("REDACTED"));
    }

    #[test]
    fn missing_or_unavailable_auth_secret_fails_before_snapshot_is_created() {
        let config = bearer_config();
        let empty = TestKeychain::failing(KeychainError::NotFound);
        let error = prepared_with_auth(&draft(), &[], &config, &empty).unwrap_err();
        assert_eq!(error.code, domain::error_codes::SECRET_NOT_FOUND);
        assert!(!error.retryable);
        assert_eq!(error.message, "Secret was not found");
        assert!(!format!("{error:?}").contains(config.secret_ref().account()));

        let unavailable = TestKeychain::failing(KeychainError::Unavailable);
        let error = prepared_with_auth(&draft(), &[], &config, &unavailable).unwrap_err();
        assert_eq!(error.code, domain::error_codes::KEYCHAIN_UNAVAILABLE);
        assert!(!error.retryable);
        assert_eq!(error.message, "OS keychain is unavailable");

        let io = TestKeychain::failing(KeychainError::Io);
        let error = prepared_with_auth(&draft(), &[], &config, &io).unwrap_err();
        assert_eq!(error.code, domain::error_codes::STORAGE_ERROR);
        assert_eq!(error.message, "Keychain operation failed");
    }

    #[test]
    fn auth_header_conflict_blocks_snapshot_before_keychain_access() {
        let config = bearer_config();
        // Empty keychain: seeing INVALID_INPUT (not SECRET_NOT_FOUND) proves the conflict check
        // runs before secret lookup.
        let keychain = TestKeychain::failing(KeychainError::NotFound);
        let mut input = draft();
        input.method = "GET".into();
        input.body_kind = BodyKind::None;
        input.headers = vec![
            KeyValue::enabled("Accept", "*/*"),
            KeyValue::enabled("Authorization", "Bearer manual"),
        ];
        let error = prepared_with_auth(&input, &[], &config, &keychain).unwrap_err();
        assert_eq!(error.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(error.field_errors.len(), 1);
        assert_eq!(error.field_errors[0].field, "headers[1].value");
        assert_eq!(
            error.field_errors[0].message,
            crate::domain::AUTH_HEADER_CONFLICT_MESSAGE
        );
        assert!(!format!("{error:?}").contains("manual"));

        input.headers[1].enabled = false;
        let snapshot = prepared_with_auth(
            &input,
            &[],
            &config,
            &TestKeychain::with_secret(
                config.secret_ref().account(),
                "synthetic-disabled-conflict",
            ),
        )
        .unwrap();
        assert!(snapshot
            .headers()
            .iter()
            .any(|header| header.key == "Authorization"
                && header.value == "Bearer synthetic-disabled-conflict"));

        let api_key = auth_config(crate::domain::AuthConfigSpec {
            auth_type: crate::domain::AuthType::ApiKey,
            username: None,
            api_key_name: Some("X-Api-Key".into()),
            api_key_location: Some(ApiKeyLocation::Header),
        });
        input.headers = vec![KeyValue::enabled("x-api-key", "manual")];
        let error = prepared_with_auth(
            &input,
            &[],
            &api_key,
            &TestKeychain::with_secret(api_key.secret_ref().account(), "synthetic-api-key"),
        )
        .unwrap_err();
        assert_eq!(error.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(error.field_errors[0].field, "headers[0].value");
    }

    #[test]
    fn invalid_secret_values_cannot_inject_header_breaks_or_empty_values() {
        let config = bearer_config();
        let keychain = TestKeychain::with_secret(config.secret_ref().account(), "line\nbreak");
        let mut input = draft();
        input.method = "GET".into();
        input.body_kind = BodyKind::None;
        let error = prepared_with_auth(&input, &[], &config, &keychain).unwrap_err();
        assert_eq!(error.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(error.field_errors[0].field, "authRef");
    }

    #[test]
    fn snapshot_resolves_secret_variables_and_redacts_debug_and_digest() {
        let env_id = crate::domain::EnvironmentId("env-0123456789abcdef0123456789abcdef".into());
        let secret_ref = domain::build_secret_ref(&env_id, "api_token").unwrap();
        let secret = "synthetic-exec-secret&value";
        let keychain = TestKeychain::with_secret(secret_ref.account(), secret);
        let mut input = draft();
        input.method = "POST".into();
        input.url = "http://127.0.0.1:8787/echo?token={{api_token}}".into();
        input.query = vec![KeyValue::enabled("q", "{{api_token}}")];
        input.headers = vec![KeyValue::enabled("X-Token", "{{api_token}}")];
        input.body_kind = BodyKind::Raw;
        input.body = "token={{api_token}}".into();
        let variables = vec![EnvironmentVariable::secret("api_token", secret_ref, true)];
        let snapshot = prepare_snapshot(
            &input,
            ExecutionId("exec-secret".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &variables,
            None,
            &keychain,
        )
        .unwrap();
        assert!(snapshot.url().contains("synthetic-exec-secret"));
        assert_eq!(
            snapshot
                .headers()
                .iter()
                .find(|header| header.key == "X-Token")
                .unwrap()
                .value,
            secret
        );
        assert_eq!(snapshot.body(), Some(format!("token={secret}").as_bytes()));
        assert_eq!(snapshot.sensitive_values(), [secret.to_owned()]);

        let debug = format!("{snapshot:?}");
        assert!(!debug.contains("synthetic-exec-secret"));
        assert!(!debug.contains("&value"), "debug was {debug}");
        assert!(debug.contains("[REDACTED]"));

        let digest = domain::request_digest_with_redactions(
            snapshot.method(),
            snapshot.url(),
            snapshot.headers(),
            snapshot.sensitive_header_names(),
            snapshot.sensitive_query_names(),
            snapshot.sensitive_values(),
        );
        assert!(!digest.url.contains("synthetic"));
        assert!(digest.url.contains("REDACTED"));
        assert!(digest
            .headers
            .iter()
            .all(|header| !header.value.contains("synthetic")));
    }

    #[test]
    fn snapshot_blocks_missing_unavailable_and_invalid_secret_resolved_urls() {
        let env_id = crate::domain::EnvironmentId("env-0123456789abcdef0123456789abcdef".into());
        let token_ref = domain::build_secret_ref(&env_id, "api_token").unwrap();
        let variables = vec![EnvironmentVariable::secret("api_token", token_ref, true)];
        let mut input = draft();
        input.url = "http://127.0.0.1:8787/{{api_token}}".into();

        let missing = TestKeychain::failing(KeychainError::NotFound);
        let error = prepare_snapshot(
            &input,
            ExecutionId("exec-missing-env-secret".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &variables,
            None,
            &missing,
        )
        .unwrap_err();
        assert_eq!(error.code, domain::error_codes::SECRET_NOT_FOUND);
        assert!(!error.retryable);
        assert_eq!(error.message, "Secret was not found");

        let unavailable = TestKeychain::failing(KeychainError::Unavailable);
        let error = prepare_snapshot(
            &input,
            ExecutionId("exec-unavailable-env-secret".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &variables,
            None,
            &unavailable,
        )
        .unwrap_err();
        assert_eq!(error.code, domain::error_codes::KEYCHAIN_UNAVAILABLE);
        assert!(!error.retryable);

        // Secret-resolution result is re-validated as a URL; the error carries no URL.
        let scheme_ref = domain::build_secret_ref(&env_id, "scheme").unwrap();
        let bad_scheme = TestKeychain::with_secret(scheme_ref.account(), "file");
        input.url = "{{scheme}}://127.0.0.1:8787/x".into();
        let scheme_vars = vec![EnvironmentVariable::secret("scheme", scheme_ref, true)];
        let error = prepare_snapshot(
            &input,
            ExecutionId("exec-secret-bad-url".into()),
            Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
            &scheme_vars,
            None,
            &bad_scheme,
        )
        .unwrap_err();
        assert_eq!(error.code, domain::error_codes::INVALID_INPUT);
        assert!(error.field_errors.iter().any(|issue| issue.field == "url"));
        assert!(!format!("{error:?}").contains("file://"));
    }
}
