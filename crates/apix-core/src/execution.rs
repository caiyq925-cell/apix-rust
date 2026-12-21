//! Unified execution pipeline: validation, immutable snapshot, disabled hooks and
//! bounded preview state. No transport or persistence implementation lives here.

use std::time::Duration;

use crate::domain::{
    self, AppError, BodyKind, ExecutionId, ExecutionStage, FieldIssue, KeyValue, RequestDraft,
    RequestHooks, RequestId, Timestamp,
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
#[derive(Debug, Clone)]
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

/// Validate, resolve and freeze a request into an immutable execution snapshot.
pub fn prepare_snapshot(
    draft: &RequestDraft,
    execution_id: ExecutionId,
    created_at: Timestamp,
) -> Result<ExecutionSnapshot, AppError> {
    let issues = domain::validate_request_content(draft);
    if !issues.is_empty() {
        return Err(AppError::validation("Request validation failed", issues));
    }

    let url = domain::resolve_url(&draft.url, &draft.query).ok_or_else(|| {
        AppError::validation(
            "Request validation failed",
            vec![FieldIssue::new("url", "Invalid URL")],
        )
    })?;

    let mut headers: Vec<KeyValue> = draft
        .headers
        .iter()
        .filter(|header| header.enabled)
        .cloned()
        .collect();
    if draft.body_kind == BodyKind::Json
        && !headers
            .iter()
            .any(|header| header.key.eq_ignore_ascii_case("content-type"))
    {
        headers.push(KeyValue::enabled("Content-Type", "application/json"));
    }

    let body = match draft.body_kind {
        BodyKind::None => None,
        BodyKind::Json | BodyKind::Raw => Some(draft.body.as_bytes().to_vec()),
    };

    let hooks: &RequestHooks = &draft.hooks;
    Ok(ExecutionSnapshot {
        execution_id,
        request_id: draft.id.clone(),
        method: draft.method.clone(),
        url,
        headers,
        body,
        timeout: Duration::from_millis(draft.timeout_ms),
        pre_hook: DisabledHook::new(HookStage::PreRequest, hooks.pre_request.clone()),
        post_hook: DisabledHook::new(HookStage::PostResponse, hooks.post_response.clone()),
        created_at,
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
    use crate::domain::{limits, BodyKind, KeyValue, RequestHooks};

    fn draft() -> RequestDraft {
        RequestDraft {
            id: None,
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
            hooks: RequestHooks {
                pre_request: Some("throw new Error('must not run')".into()),
                post_response: Some("console.log('must not run')".into()),
            },
            timeout_ms: 30_000,
            base_revision: None,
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
}
