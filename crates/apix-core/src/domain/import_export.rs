//! Pure import/export domain vocabulary: formats, structured mapping reports, source identity,
//! input limits and plan/apply models. Adapters parse text into these types; application controls
//! sessions, validation and persistence; the domain never touches files or the network.

use std::collections::BTreeSet;

use ring::digest::{digest, SHA256};

use super::sanitize::{extract_template_name, has_forbidden_control};
use super::{
    error_codes, limits, AppError, FieldIssue, KeyValue, RequestDraft, RequestId, WorkspaceView,
};

pub mod limits_import {
    pub const MAX_IMPORT_TOTAL_BYTES: usize = 50 * 1024 * 1024;
    pub const MAX_IMPORT_FILES: usize = 1000;
    pub const MAX_IMPORT_ITEMS: usize = 10_000;
    pub const MAX_IMPORT_REF_DEPTH: usize = 32;
    pub const MAX_IMPORT_PLANS: usize = 4;
    pub const IMPORT_PLAN_TTL_SECONDS: u64 = 30 * 60;
    pub const MAX_IMPORT_DISPLAY_NAME_BYTES: usize = 128;
    pub const MAX_IMPORT_PATH_BYTES: usize = 1024;
    pub const MAX_IMPORT_SOURCE_KEY_BYTES: usize = 512;
    pub const MAX_IMPORT_MESSAGE_BYTES: usize = 512;
}

pub use self::limits_import as import_limits;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MappingCategory {
    Complete,
    Partial,
    Unsupported,
    LostScript,
    UnrecognizedAuth,
    VariableToConfirm,
    SourceConflict,
    TargetConstraint,
}

impl MappingCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Partial => "partial",
            Self::Unsupported => "unsupported",
            Self::LostScript => "lostScript",
            Self::UnrecognizedAuth => "unrecognizedAuth",
            Self::VariableToConfirm => "variableToConfirm",
            Self::SourceConflict => "sourceConflict",
            Self::TargetConstraint => "targetConstraint",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportFormat {
    Curl,
    Har,
    PostmanV21,
    PostmanV3,
    Openapi,
}

impl ImportFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Curl => "curl",
            Self::Har => "har",
            Self::PostmanV21 => "postmanV21",
            Self::PostmanV3 => "postmanV3",
            Self::Openapi => "openapi",
        }
    }

    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw {
            "curl" => Some(Self::Curl),
            "har" => Some(Self::Har),
            "postmanV21" => Some(Self::PostmanV21),
            "postmanV3" => Some(Self::PostmanV3),
            "openapi" => Some(Self::Openapi),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportKind {
    Auto,
    Curl,
    Har,
    PostmanV21,
    PostmanV3,
    Openapi,
}

impl ImportKind {
    pub fn format(self) -> Option<ImportFormat> {
        match self {
            Self::Auto => None,
            Self::Curl => Some(ImportFormat::Curl),
            Self::Har => Some(ImportFormat::Har),
            Self::PostmanV21 => Some(ImportFormat::PostmanV21),
            Self::PostmanV3 => Some(ImportFormat::PostmanV3),
            Self::Openapi => Some(ImportFormat::Openapi),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImportConflictPolicy {
    Skip,
    KeepBoth,
}

/// Stable import identity persisted as optional `importSource` on requests.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImportSource {
    pub kind: ImportFormat,
    pub key: String,
}

impl ImportSource {
    pub fn new(kind: ImportFormat, key: impl Into<String>) -> Self {
        Self {
            kind,
            key: truncate_utf8(key.into(), import_limits::MAX_IMPORT_SOURCE_KEY_BYTES),
        }
    }

    pub fn is_valid(&self) -> bool {
        !self.key.is_empty()
            && self.key.len() <= import_limits::MAX_IMPORT_SOURCE_KEY_BYTES
            && !self.key.chars().any(char::is_control)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportDiagnostic {
    pub category: MappingCategory,
    pub source_path: String,
    pub message: String,
    pub preserved: bool,
}

impl ImportDiagnostic {
    pub fn new(
        category: MappingCategory,
        source_path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            category,
            source_path: truncate_utf8(source_path.into(), 512),
            message: truncate_utf8(message.into(), import_limits::MAX_IMPORT_MESSAGE_BYTES),
            preserved: false,
        }
    }

    pub fn preserved(mut self, preserved: bool) -> Self {
        self.preserved = preserved;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MappingCounts {
    pub total: usize,
    pub complete: usize,
    pub partial: usize,
    pub unsupported: usize,
    pub lost_script: usize,
    pub unrecognized_auth: usize,
    pub variable_to_confirm: usize,
    pub source_conflict: usize,
    pub target_constraint: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MappingReport {
    pub entries: Vec<ImportDiagnostic>,
    pub summary: MappingCounts,
}

impl MappingReport {
    pub fn from_entries(entries: Vec<ImportDiagnostic>) -> Self {
        let mut report = Self {
            entries,
            summary: MappingCounts::default(),
        };
        report.recompute_summary();
        report
    }

    pub fn push(&mut self, entry: ImportDiagnostic) {
        self.entries.push(entry);
        self.recompute_summary();
    }

    pub fn recompute_summary(&mut self) {
        let mut summary = MappingCounts {
            total: self.entries.len(),
            ..MappingCounts::default()
        };
        for entry in &self.entries {
            match entry.category {
                MappingCategory::Complete => summary.complete += 1,
                MappingCategory::Partial => summary.partial += 1,
                MappingCategory::Unsupported => summary.unsupported += 1,
                MappingCategory::LostScript => summary.lost_script += 1,
                MappingCategory::UnrecognizedAuth => summary.unrecognized_auth += 1,
                MappingCategory::VariableToConfirm => summary.variable_to_confirm += 1,
                MappingCategory::SourceConflict => summary.source_conflict += 1,
                MappingCategory::TargetConstraint => summary.target_constraint += 1,
            }
        }
        self.summary = summary;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportVariableToConfirm {
    pub key: String,
    pub suggested_value: String,
    pub source_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedImportItem {
    pub item_id: String,
    pub source_path: String,
    pub name: String,
    pub method: String,
    pub preview_url: String,
    pub folder_path: Vec<String>,
    pub draft: Option<RequestDraft>,
    pub source: Option<ImportSource>,
    pub selected: bool,
    pub status: MappingCategory,
    pub diagnostics: Vec<ImportDiagnostic>,
}

impl ParsedImportItem {
    pub fn primary_status(
        draft_present: bool,
        diagnostics: &[ImportDiagnostic],
    ) -> MappingCategory {
        if !draft_present {
            return MappingCategory::Unsupported;
        }
        let has_issue = diagnostics
            .iter()
            .any(|item| item.category != MappingCategory::Complete);
        if has_issue {
            MappingCategory::Partial
        } else {
            MappingCategory::Complete
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedImport {
    pub format: ImportFormat,
    pub version: String,
    pub source_name: String,
    pub collection_name: String,
    pub items: Vec<ParsedImportItem>,
    pub collection_variables: Vec<KeyValue>,
    pub variables_to_confirm: Vec<ImportVariableToConfirm>,
    pub report: MappingReport,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportInputFile {
    pub path: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPlanInput {
    pub kind: ImportKind,
    pub display_name: Option<String>,
    pub text: Option<String>,
    pub files: Vec<ImportInputFile>,
}

impl ImportPlanInput {
    pub fn validate(&self) -> Result<(), AppError> {
        match (&self.text, self.files.is_empty()) {
            (Some(text), true) => {
                if text.trim().is_empty() {
                    return Err(import_invalid("Pasted import text is empty"));
                }
                if text.len() > import_limits::MAX_IMPORT_TOTAL_BYTES {
                    return Err(import_too_large("Import text exceeds the 50 MiB limit"));
                }
            }
            (None, false) => {
                if self.files.len() > import_limits::MAX_IMPORT_FILES {
                    return Err(import_too_large("Import exceeds the 1000-file limit"));
                }
                let mut seen = BTreeSet::new();
                let mut total = 0usize;
                for file in &self.files {
                    validate_import_file_path(&file.path)?;
                    if !seen.insert(file.path.as_str()) {
                        return Err(import_invalid("Import contains duplicate file paths"));
                    }
                    total = total.saturating_add(file.content.len());
                    if total > import_limits::MAX_IMPORT_TOTAL_BYTES {
                        return Err(import_too_large("Import content exceeds the 50 MiB limit"));
                    }
                }
            }
            _ => {
                return Err(import_invalid(
                    "Provide either pasted text or a file set, not both",
                ))
            }
        }
        if let Some(name) = &self.display_name {
            if name.len() > import_limits::MAX_IMPORT_DISPLAY_NAME_BYTES
                || name.chars().any(char::is_control)
            {
                return Err(import_invalid("Display name is invalid"));
            }
        }
        Ok(())
    }
}

pub fn import_invalid(message: impl Into<String>) -> AppError {
    AppError::new(error_codes::IMPORT_INVALID, message.into(), false)
}

pub fn import_unsupported(message: impl Into<String>) -> AppError {
    AppError::new(error_codes::IMPORT_UNSUPPORTED, message.into(), false)
}

pub fn import_too_large(message: impl Into<String>) -> AppError {
    AppError::new(error_codes::IMPORT_TOO_LARGE, message.into(), false)
}

pub fn import_plan_not_found() -> AppError {
    AppError::new(
        error_codes::IMPORT_PLAN_NOT_FOUND,
        "Import preview plan was not found",
        false,
    )
}

pub fn import_plan_expired() -> AppError {
    AppError::new(
        error_codes::IMPORT_PLAN_EXPIRED,
        "Import preview plan has expired",
        false,
    )
}

pub fn export_invalid(message: impl Into<String>) -> AppError {
    AppError::new(error_codes::EXPORT_INVALID, message.into(), false)
}

/// Relative path validation for user-provided file sets. Rejects absolute/drive/UNC paths,
/// traversal, backslashes, NUL/control characters and over-long names.
pub fn validate_import_file_path(path: &str) -> Result<(), AppError> {
    let invalid = || {
        let mut error = import_invalid("Import files validation failed");
        error.field_errors = vec![FieldIssue::new(
            "files.path",
            "File paths must be relative, use '/', and contain no traversal or control characters",
        )];
        error
    };
    if path.is_empty()
        || path.len() > import_limits::MAX_IMPORT_PATH_BYTES
        || has_forbidden_control(path)
        || path.trim() != path
        || path.contains('\\')
        || path.contains(':')
        || path.starts_with('/')
        || path.ends_with('/')
    {
        return Err(invalid());
    }
    for segment in path.split('/') {
        if segment.is_empty()
            || segment == "."
            || segment == ".."
            || segment.chars().any(char::is_control)
        {
            return Err(invalid());
        }
    }
    Ok(())
}

pub fn truncate_utf8(text: String, max_bytes: usize) -> String {
    if text.len() <= max_bytes {
        return text;
    }
    let mut end = 0usize;
    for (index, ch) in text.char_indices() {
        let next = index + ch.len_utf8();
        if next > max_bytes {
            break;
        }
        end = next;
    }
    text[..end].to_owned()
}

/// Produces a single-line safe display name from untrusted source data.
pub fn sanitize_import_name(raw: &str, fallback: &str, max_bytes: usize) -> String {
    let cleaned: String = raw
        .chars()
        .map(|ch| if ch.is_control() { ' ' } else { ch })
        .collect();
    let trimmed = cleaned.trim();
    let base = if trimmed.is_empty() {
        fallback
    } else {
        trimmed
    };
    let truncated = truncate_utf8(base.to_owned(), max_bytes);
    let final_trimmed = truncated.trim_end();
    if final_trimmed.is_empty() {
        truncate_utf8(fallback.to_owned(), max_bytes)
    } else {
        final_trimmed.to_owned()
    }
}

/// Stable collection name that does not collide with existing names by appending " (n)".
pub fn unique_collection_name(base: &str, existing: &[String]) -> String {
    let candidate = sanitize_import_name(
        base,
        "Imported Collection",
        limits::MAX_COLLECTION_NAME_BYTES,
    );
    if !existing.iter().any(|name| name == &candidate) {
        return candidate;
    }
    let mut suffix = 2usize;
    loop {
        let marker = format!(" ({suffix})");
        let budget = limits::MAX_COLLECTION_NAME_BYTES.saturating_sub(marker.len());
        let stem = truncate_utf8(candidate.clone(), budget);
        let next = format!("{}{marker}", stem.trim_end());
        if !existing.iter().any(|name| name == &next) {
            return next;
        }
        suffix += 1;
    }
}

/// SHA-256 hex digest used for stable source keys and digests without storing raw secrets.
pub fn stable_hash_hex(parts: &[&str]) -> String {
    let joined = parts.join("\u{001f}");
    let digest = digest(&SHA256, joined.as_bytes());
    let mut output = String::with_capacity(digest.as_ref().len() * 2);
    for byte in digest.as_ref() {
        use std::fmt::Write as _;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

/// Extracts `{{name}}` references (not `$dynamic`, not escaped) from a draft field.
pub fn extract_template_variables(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut output = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'\\' && bytes[index + 1..].starts_with(b"{{") {
            index += 3;
            continue;
        }
        if bytes[index..].starts_with(b"{{") {
            if let Some(relative_end) = text[index + 2..].find("}}") {
                let end = index + 2 + relative_end;
                let name = &text[index + 2..end];
                if extract_template_name(name).is_some() && !output.iter().any(|item| item == name)
                {
                    output.push(name.to_owned());
                }
                index = end + 2;
                continue;
            }
        }
        let ch = text[index..].chars().next().unwrap_or_default();
        index += ch.len_utf8();
    }
    output
}

/// Every non-dynamic `{{variable}}` referenced by request fields that participate in save/execute.
pub fn request_template_variables(draft: &RequestDraft) -> Vec<String> {
    let mut output = Vec::new();
    let push = |text: &str, output: &mut Vec<String>| {
        for name in extract_template_variables(text) {
            if !output.contains(&name) {
                output.push(name);
            }
        }
    };
    push(&draft.url, &mut output);
    for row in &draft.query {
        push(&row.key, &mut output);
        push(&row.value, &mut output);
    }
    for row in &draft.headers {
        push(&row.key, &mut output);
        push(&row.value, &mut output);
    }
    for row in &draft.path_params {
        push(&row.key, &mut output);
        push(&row.value, &mut output);
    }
    for row in &draft.form_fields {
        push(&row.key, &mut output);
        push(&row.value, &mut output);
    }
    match draft.body_kind {
        super::BodyKind::Json | super::BodyKind::Raw | super::BodyKind::Xml => {
            push(&draft.body, &mut output)
        }
        super::BodyKind::Graphql => {
            push(&draft.body, &mut output);
            push(&draft.graphql_variables, &mut output);
        }
        super::BodyKind::FormData => {
            for field in &draft.multipart_fields {
                push(&field.key, &mut output);
                if field.kind == super::MultipartFieldKind::Text {
                    push(&field.value, &mut output);
                }
            }
        }
        _ => {}
    }
    output
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExistingImportSource {
    pub request_id: RequestId,
    pub source: ImportSource,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportConflict {
    pub item_id: String,
    pub source_path: String,
    pub source_kind: ImportFormat,
    pub source_key: String,
    pub existing_request_id: RequestId,
    pub action: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportWriteItem {
    pub item_id: String,
    pub source_path: String,
    pub folder_path: Vec<String>,
    pub draft: RequestDraft,
    pub source: Option<ImportSource>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportApplyWrite {
    pub collection_name: String,
    pub collection_variables: Vec<KeyValue>,
    pub items: Vec<ImportWriteItem>,
    pub conflict_policy: ImportConflictPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportCreatedRequest {
    pub item_id: String,
    pub request_id: RequestId,
    pub name: String,
    pub source_path: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSkippedItem {
    pub item_id: String,
    pub source_path: String,
    pub reason: String,
    pub existing_request_id: Option<RequestId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportApplyWriteResult {
    pub collection_id: String,
    pub collection_name: String,
    pub created: Vec<ImportCreatedRequest>,
    pub skipped: Vec<ImportSkippedItem>,
    pub conflicts: Vec<ImportConflict>,
}

/// Preview conflict detection and apply-time conflict partition share this single policy.
/// `skip` skips matching items; `keepBoth` creates them and still reports the conflict.
pub fn partition_import_items(
    existing: &[ExistingImportSource],
    items: &[ImportWriteItem],
    policy: ImportConflictPolicy,
) -> (Vec<usize>, Vec<ImportSkippedItem>, Vec<ImportConflict>) {
    let mut known: Vec<ExistingImportSource> = existing.to_vec();
    let mut create_indices = Vec::new();
    let mut skipped = Vec::new();
    let mut conflicts = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if let Some(source) = &item.source {
            if let Some(existing_source) = known.iter().find(|candidate| {
                candidate.source.kind == source.kind && candidate.source.key == source.key
            }) {
                conflicts.push(ImportConflict {
                    item_id: item.item_id.clone(),
                    source_path: item.source_path.clone(),
                    source_kind: source.kind,
                    source_key: source.key.clone(),
                    existing_request_id: existing_source.request_id.clone(),
                    action: match policy {
                        ImportConflictPolicy::Skip => "skip".to_owned(),
                        ImportConflictPolicy::KeepBoth => "keepBoth".to_owned(),
                    },
                });
                if policy == ImportConflictPolicy::Skip {
                    skipped.push(ImportSkippedItem {
                        item_id: item.item_id.clone(),
                        source_path: item.source_path.clone(),
                        reason: "sourceConflict".to_owned(),
                        existing_request_id: Some(existing_source.request_id.clone()),
                    });
                    continue;
                }
            }
            known.push(ExistingImportSource {
                request_id: RequestId(format!("in-plan:{}", item.item_id)),
                source: source.clone(),
            });
        }
        create_indices.push(index);
    }
    (create_indices, skipped, conflicts)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPlanItemView {
    pub item_id: String,
    pub source_path: String,
    pub folder_path: Vec<String>,
    pub name: String,
    pub method: String,
    pub url: String,
    pub selected: bool,
    pub status: MappingCategory,
    pub diagnostics: Vec<ImportDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportPlanView {
    pub plan_id: String,
    pub format: ImportFormat,
    pub version: String,
    pub source_name: String,
    pub collection_name: String,
    pub collection_name_exists: bool,
    pub items: Vec<ImportPlanItemView>,
    pub collection_variables: Vec<KeyValue>,
    pub variables_to_confirm: Vec<ImportVariableToConfirm>,
    pub report: MappingReport,
    pub conflicts: Vec<ImportConflict>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportApplyResult {
    pub collection_id: String,
    pub collection_name: String,
    pub created: Vec<ImportCreatedRequest>,
    pub skipped: Vec<ImportSkippedItem>,
    pub conflicts: Vec<ImportConflict>,
    pub report: MappingReport,
    pub workspace: WorkspaceView,
}

#[cfg(test)]
#[path = "import_export_tests.rs"]
mod tests;
