//! Unified import adapters: format detection and pure text/file-set parsers.
//! Adapters never touch the filesystem, network, keychain or workspace.

mod curl;
mod har;
mod openapi;
mod openapi_support;
mod postman_v21;
mod postman_v21_support;
mod postman_v3;
mod postman_v3_support;

use apix_core::domain::url_query::{normalize_import_url, redact_import_url};
use apix_core::domain::{
    import_header_is_sensitive, import_invalid, import_too_large, import_unsupported,
    is_valid_header_name, is_valid_header_value, is_variable_placeholder,
    project_template_url_with_query, sanitize_import_name, sanitize_import_query_rows, AppError,
    ImportDiagnostic, ImportFormat, ImportPlanInput, KeyValue, MappingCategory, MappingReport,
    ParsedImportItem,
};
use serde_json::Value;

pub struct UnifiedImportParser;

impl apix_core::ports::ImportParser for UnifiedImportParser {
    fn parse(&self, input: &ImportPlanInput) -> Result<apix_core::domain::ParsedImport, AppError> {
        input.validate()?;
        let detected = detect_format(input)?;
        if let Some(requested) = input.kind.format() {
            if requested != detected {
                return Err(import_unsupported(
                    "Input format does not match the selected import format",
                ));
            }
        }
        let parsed = match detected {
            ImportFormat::Curl => curl::parse(input)?,
            ImportFormat::Har => har::parse(input)?,
            ImportFormat::PostmanV21 => postman_v21::parse(input)?,
            ImportFormat::PostmanV3 => postman_v3::parse(input)?,
            ImportFormat::Openapi => openapi::parse(input)?,
        };
        if parsed.items.len() > apix_core::domain::import_limits::MAX_IMPORT_ITEMS {
            return Err(import_too_large("Import exceeds the 10000-item limit"));
        }
        Ok(parsed)
    }
}

pub(super) type ImportedBody = (
    apix_core::domain::BodyKind,
    String,
    Vec<KeyValue>,
    Vec<apix_core::domain::MultipartField>,
    String,
    Option<String>,
);

pub(super) fn parse_json(raw: &str) -> Result<Value, AppError> {
    serde_json::from_str(raw).map_err(|_| import_invalid("Input is not valid JSON"))
}

fn yaml_has_anchor_or_alias(raw: &str) -> bool {
    for line in raw.lines() {
        let chars: Vec<char> = line.chars().collect();
        let mut index = 0usize;
        let mut quote: Option<char> = None;
        let mut previous_significant: Option<char> = None;
        while index < chars.len() {
            let ch = chars[index];
            if let Some(q) = quote {
                if q == '\'' && ch == '\'' {
                    if chars.get(index + 1) == Some(&'\'') {
                        index += 2;
                        continue;
                    }
                    quote = None;
                    previous_significant = Some(ch);
                } else if q == '"' && ch == '\\' {
                    index += 2;
                    continue;
                } else if q == '"' && ch == '"' {
                    quote = None;
                    previous_significant = Some(ch);
                }
                index += 1;
                continue;
            }
            if ch == '\'' || ch == '"' {
                quote = Some(ch);
                index += 1;
                continue;
            }
            if ch == '#' && index == 0 {
                break;
            }
            if matches!(ch, '&' | '*') {
                let token_start = previous_significant.is_none()
                    || previous_significant.is_some_and(|prev| {
                        prev.is_whitespace() || matches!(prev, ':' | '-' | ',' | '[' | '{' | '?')
                    });
                let next = chars.get(index + 1).copied();
                if token_start
                    && next.is_some_and(|next| {
                        next.is_ascii_alphanumeric() || matches!(next, '_' | '-' | '.')
                    })
                {
                    return true;
                }
            }
            if !ch.is_whitespace() {
                previous_significant = Some(ch);
            }
            index += 1;
        }
    }
    false
}

fn check_value_limits(value: &Value, depth: usize, count: &mut usize) -> Result<(), AppError> {
    if depth > 64 {
        return Err(import_too_large(
            "YAML/JSON nesting exceeds the depth limit",
        ));
    }
    *count = count.saturating_add(1);
    if *count > 200_000 {
        return Err(import_too_large(
            "YAML/JSON document exceeds the node limit",
        ));
    }
    match value {
        Value::Array(items) => {
            for item in items {
                check_value_limits(item, depth + 1, count)?;
            }
        }
        Value::Object(map) => {
            for item in map.values() {
                check_value_limits(item, depth + 1, count)?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn parse_yaml_strict(raw: &str) -> Result<Value, AppError> {
    if yaml_has_anchor_or_alias(raw) {
        return Err(import_unsupported(
            "YAML anchors and aliases are not supported by the import pipeline",
        ));
    }
    let value: Value =
        serde_yaml_ng::from_str(raw).map_err(|_| import_invalid("Input is not valid YAML"))?;
    let mut count = 0usize;
    check_value_limits(&value, 0, &mut count)?;
    Ok(value)
}

pub(super) fn value_string_lossy(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    }
}

pub(super) fn single_text(input: &ImportPlanInput) -> Result<(String, String), AppError> {
    if let Some(text) = &input.text {
        let name = input
            .display_name
            .clone()
            .unwrap_or_else(|| "Pasted input".to_owned());
        return Ok((text.clone(), name));
    }
    if input.files.len() == 1 {
        let file = &input.files[0];
        let name = input
            .display_name
            .clone()
            .unwrap_or_else(|| source_name_from_path(&file.path));
        return Ok((file.content.clone(), name));
    }
    Err(import_invalid(
        "This format expects a single pasted text or a single file",
    ))
}

pub(super) fn source_name_from_path(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

pub(super) fn sanitize_single_name(raw: &str) -> Option<String> {
    let trimmed = raw.trim().trim_matches('"').trim_matches('\'');
    let base = trimmed.rsplit(['/', '\\']).next().unwrap_or(trimmed);
    if base.is_empty() || !apix_core::domain::is_valid_single_file_name(base) {
        None
    } else {
        Some(base.to_owned())
    }
}

pub(super) fn detect_format(input: &ImportPlanInput) -> Result<ImportFormat, AppError> {
    if !input.files.is_empty() {
        if postman_v3::looks_like_v3_file_set(&input.files)
            || input
                .files
                .iter()
                .any(|file| file.path.ends_with(".request.yaml"))
        {
            return Ok(ImportFormat::PostmanV3);
        }
        if input.files.len() != 1 {
            return Err(import_unsupported(
                "Only Postman v3 Local View supports multi-file import in this batch",
            ));
        }
        let raw = &input.files[0].content;
        return detect_content(raw, &input.files[0].path);
    }
    if let Some(text) = &input.text {
        return detect_content(text, "");
    }
    Err(import_invalid("No import input was provided"))
}

fn detect_content(raw: &str, path_hint: &str) -> Result<ImportFormat, AppError> {
    let trimmed = raw.trim_start_matches('\u{feff}').trim();
    if looks_like_curl(trimmed) {
        return Ok(ImportFormat::Curl);
    }
    let lower_path = path_hint.to_ascii_lowercase();
    if lower_path.ends_with(".request.yaml") || lower_path.contains(".resources/") {
        return Ok(ImportFormat::PostmanV3);
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        let value = parse_json(trimmed)?;
        return detect_json_format(&value);
    }
    if looks_like_yaml(trimmed) {
        if trimmed.starts_with("openapi:") || trimmed.contains("\nopenapi:") {
            return Ok(ImportFormat::Openapi);
        }
        let value = parse_yaml_strict(trimmed)?;
        if value.get("openapi").is_some() {
            return Ok(ImportFormat::Openapi);
        }
        if value.get("$kind").is_some() {
            return Err(import_unsupported(
                "Postman v3 input requires the selected Local View directory file set",
            ));
        }
    }
    Err(import_unsupported("Input format is not recognized"))
}

fn looks_like_yaml(trimmed: &str) -> bool {
    trimmed.contains(':') && !trimmed.starts_with("curl")
}

fn looks_like_curl(trimmed: &str) -> bool {
    for line in trimmed.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let candidate = line.strip_prefix("$ ").unwrap_or(line);
        return candidate == "curl"
            || candidate.starts_with("curl ")
            || candidate.starts_with("curl\t")
            || candidate.starts_with("curl\r");
    }
    false
}

fn detect_json_format(value: &Value) -> Result<ImportFormat, AppError> {
    if let Some(openapi) = value.get("openapi").and_then(Value::as_str) {
        if openapi.starts_with("3.0.") || openapi.starts_with("3.1.") {
            return Ok(ImportFormat::Openapi);
        }
        return Err(import_unsupported("Only OpenAPI 3.0 and 3.1 are supported"));
    }
    if value.get("swagger").is_some() {
        return Err(import_unsupported(
            "Swagger 2.0 is not supported in this batch",
        ));
    }
    if let Some(log) = value.get("log") {
        if log.get("entries").is_some() || log.get("version").is_some() {
            return Ok(ImportFormat::Har);
        }
    }
    if let Some(info) = value.get("info") {
        let schema = info.get("schema").and_then(Value::as_str).unwrap_or("");
        if schema.contains("v2.1") {
            return Ok(ImportFormat::PostmanV21);
        }
        if schema.contains("v2.0") {
            return Err(import_unsupported(
                "Postman Collection v2.0 is not supported",
            ));
        }
    }
    Err(import_unsupported("JSON import format is not recognized"))
}

pub(super) fn push_header(
    headers: &mut Vec<KeyValue>,
    diagnostics: &mut Vec<ImportDiagnostic>,
    source_path: &str,
    key: &str,
    value: &str,
    enabled: bool,
) {
    let key = key.trim();
    if key.is_empty() {
        return;
    }
    let value = value.trim();
    if !is_valid_header_name(key) {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::TargetConstraint,
            source_path,
            format!("Header '{key}' has an invalid name and was omitted"),
        ));
        return;
    }
    if !is_valid_header_value(value) || value.contains('\u{0000}') {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::TargetConstraint,
            source_path,
            format!("Header '{key}' contains control characters and was omitted"),
        ));
        return;
    }
    if import_header_is_sensitive(key) {
        let placeholder = if is_variable_placeholder(value) {
            format!(" (variable placeholder {value} kept out of the workspace)")
        } else {
            String::new()
        };
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            source_path,
            format!(
                "Sensitive header '{key}' was redacted and not persisted{placeholder}; configure authentication manually"
            ),
        ));
        return;
    }
    headers.push(KeyValue {
        key: key.to_owned(),
        value: value.to_owned(),
        enabled,
    });
}

pub(super) fn normalize_query_with_diagnostics(
    raw_url: &str,
    definitions: &[KeyValue],
    source_path: &str,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> Result<(String, Vec<KeyValue>, String), AppError> {
    let normalized = normalize_import_url(raw_url, definitions);
    if normalized.base_url.trim().is_empty() {
        return Err(import_invalid("Request URL is empty"));
    }
    if apix_core::domain::has_forbidden_control(&normalized.base_url) {
        return Err(import_invalid(
            "Request URL contains forbidden control characters",
        ));
    }
    if normalized.userinfo_stripped {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            source_path,
            "URL userinfo was removed and not persisted",
        ));
    }
    if normalized.had_conflict {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::SourceConflict,
            source_path,
            format!(
                "{} query parameter definition(s) do not match the URL; unmatched definitions were imported as disabled rows",
                normalized.source_conflicts
            ),
        ));
    }
    let mut rows = normalized.rows;
    let redacted = sanitize_import_query_rows(&mut rows);
    for key in redacted {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            source_path,
            format!(
                "Sensitive query parameter '{key}' was redacted and must be configured manually"
            ),
        ));
    }
    let preview = redact_import_url(&project_template_url_with_query(
        &normalized.base_url,
        &rows,
    ));
    Ok((normalized.base_url, rows, preview))
}

pub(super) fn assemble_report(
    items: &[ParsedImportItem],
    mut extra: Vec<ImportDiagnostic>,
) -> MappingReport {
    let mut entries = Vec::new();
    for item in items {
        let (category, message) = match item.status {
            MappingCategory::Complete => (MappingCategory::Complete, "Imported completely"),
            MappingCategory::Unsupported => (
                MappingCategory::Unsupported,
                "Request could not be imported",
            ),
            _ => (MappingCategory::Partial, "Imported with diagnostics"),
        };
        entries.push(ImportDiagnostic::new(
            category,
            item.source_path.clone(),
            message,
        ));
        entries.extend(item.diagnostics.iter().cloned());
    }
    entries.append(&mut extra);
    MappingReport::from_entries(entries)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn finalize_item(
    item_id: String,
    source_path: String,
    name: &str,
    draft: Option<apix_core::domain::RequestDraft>,
    preview_url: String,
    folder_path: Vec<String>,
    diagnostics: Vec<ImportDiagnostic>,
    default_selected: bool,
) -> ParsedImportItem {
    let present = draft.is_some();
    let method = draft
        .as_ref()
        .map(|draft| draft.method.clone())
        .unwrap_or_default();
    let status = ParsedImportItem::primary_status(present, &diagnostics);
    let mut diagnostics = diagnostics;
    if !present
        && !diagnostics
            .iter()
            .any(|diag| diag.category == MappingCategory::Unsupported)
    {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            source_path.clone(),
            "Request data is missing or unsupported",
        ));
    }
    ParsedImportItem {
        item_id,
        source_path,
        name: sanitize_import_name(name, "Imported Request", 128),
        method,
        preview_url,
        folder_path,
        draft,
        source: None,
        selected: default_selected && present,
        status,
        diagnostics,
    }
}

pub(super) fn default_collection_name(display_name: Option<&str>, fallback: &str) -> String {
    sanitize_import_name(display_name.unwrap_or(fallback), "Imported Collection", 128)
}
