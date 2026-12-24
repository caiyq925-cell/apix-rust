//! Unified fail-closed sensitive-value detection and redaction shared by all import adapters
//! and cURL export. Rules are name-based where possible; parsed JSON is redacted recursively,
//! while malformed JSON/form/XML/text fallbacks are conservatively redacted in place.

use serde_json::Value as JsonValue;

use super::sanitize_xml::sanitize_xml_payload;
use super::{ImportDiagnostic, KeyValue, MappingCategory};

pub const REDACTED: &str = "[REDACTED]";

/// Result of conservatively sanitizing one body/variables payload.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SanitizedPayload {
    pub text: String,
    pub redacted_fields: Vec<String>,
    pub changed: bool,
    /// True for JSON payloads that parsed successfully (false for malformed JSON fallback or
    /// non-JSON raw/XML payloads).
    pub parsed_json: bool,
}

fn compact_name(name: &str) -> String {
    name.chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| haystack.contains(needle))
}

/// Header names that conventionally carry credentials. Any `key`, `auth`, `token`, `secret`,
/// `cookie`, `password`, `credential` or `signature` token in the compacted name is treated as
/// sensitive; ordinary headers such as Accept, Content-Type and X-Request-ID remain unchanged.
pub fn is_sensitive_header_name(name: &str) -> bool {
    let compact = compact_name(name);
    contains_any(
        &compact,
        &[
            "authorization",
            "proxyauthorization",
            "cookie",
            "setcookie",
            "token",
            "secret",
            "password",
            "passwd",
            "credential",
            "signature",
            "key",
            "auth",
        ],
    )
}

pub fn import_header_is_sensitive(name: &str) -> bool {
    is_sensitive_header_name(name)
}

/// Query parameter keys that conventionally carry credentials or secrets.
pub fn is_sensitive_query_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    const NEEDLES: &[&str] = &[
        "token",
        "key",
        "secret",
        "password",
        "passwd",
        "auth",
        "signature",
        "sig",
        "credential",
        "cookie",
    ];
    NEEDLES.iter().any(|needle| lower.contains(needle))
}

/// Collection/environment/server variable names that must never persist a plain literal value.
pub fn is_sensitive_variable_name(name: &str) -> bool {
    let compact = compact_name(name);
    contains_any(
        &compact,
        &[
            "token",
            "secret",
            "password",
            "passwd",
            "credential",
            "cookie",
            "authorization",
            "apikey",
            "subscriptionkey",
            "authkey",
            "functionskey",
            "accesskey",
            "privatekey",
            "signingkey",
            "clientsecret",
            "signature",
        ],
    ) || matches!(compact.as_str(), "key" | "auth" | "sig")
}

/// Data-field keys for JSON/form/multipart/raw/XML payloads. Avoids common non-secret fields
/// while covering all credential naming shapes (`apiKey`, `api_key`, `x-api-key`, `password`,
/// `token`, `authorization`, `client_secret`, ...).
pub fn is_sensitive_data_key(key: &str) -> bool {
    let compact = compact_name(key);
    contains_any(
        &compact,
        &[
            "token",
            "secret",
            "password",
            "passwd",
            "credential",
            "cookie",
            "authorization",
            "apikey",
            "subscriptionkey",
            "authkey",
            "functionskey",
            "accesskey",
            "privatekey",
            "signingkey",
            "clientsecret",
            "signature",
        ],
    ) || matches!(compact.as_str(), "key" | "auth" | "sig")
}

/// True for control characters that must never be persisted in URLs, headers or variables.
pub fn has_forbidden_control(value: &str) -> bool {
    value
        .bytes()
        .any(|byte| byte == 0 || byte == b'\r' || byte == b'\n' || byte < 0x20 && byte != b'\t')
}

/// Returns the name for a valid non-dynamic `{{variable}}` placeholder name.
pub fn extract_template_name(name: &str) -> Option<&str> {
    if name.is_empty()
        || name.starts_with('$')
        || name.contains('{')
        || name.contains('}')
        || name.chars().any(char::is_control)
    {
        return None;
    }
    let mut chars = name.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
        return None;
    }
    Some(name)
}

/// A value consisting only of a single `{{variable}}` placeholder is safe to display/store.
pub fn is_variable_placeholder(value: &str) -> bool {
    let trimmed = value.trim();
    let Some(name) = trimmed
        .strip_prefix("{{")
        .and_then(|rest| rest.strip_suffix("}}"))
    else {
        return false;
    };
    extract_template_name(name.strip_prefix('$').unwrap_or(name)).is_some()
        && !name.starts_with('$')
}

pub(super) fn push_unique(fields: &mut Vec<String>, field: String) {
    if !fields.contains(&field) {
        fields.push(field);
    }
}

pub(super) fn push_sensitive_diag(
    fields: &[String],
    source_path: &str,
    diagnostics: &mut Vec<ImportDiagnostic>,
) {
    if fields.is_empty() {
        return;
    }
    diagnostics.push(ImportDiagnostic::new(
        MappingCategory::UnrecognizedAuth,
        source_path,
        format!(
            "Sensitive field value(s) were redacted: {}",
            fields.join(", ")
        ),
    ));
}

fn push_fallback_diag(source_path: &str, message: &str, diagnostics: &mut Vec<ImportDiagnostic>) {
    diagnostics.push(ImportDiagnostic::new(
        MappingCategory::Partial,
        source_path,
        message,
    ));
}

fn redact_json_value(value: &mut JsonValue, prefix: &str, fields: &mut Vec<String>) {
    match value {
        JsonValue::Object(map) => {
            for (key, item) in map.iter_mut() {
                let path = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                if is_sensitive_data_key(key) {
                    let placeholder = matches!(item, JsonValue::String(text) if is_variable_placeholder(text))
                        || item.is_null();
                    if !placeholder {
                        let already_redacted =
                            matches!(item, JsonValue::String(text) if text.trim() == REDACTED);
                        if !already_redacted {
                            *item = JsonValue::String(REDACTED.to_owned());
                        }
                        push_unique(fields, path);
                    }
                } else {
                    redact_json_value(item, &path, fields);
                }
            }
        }
        JsonValue::Array(items) => {
            for item in items {
                redact_json_value(item, prefix, fields);
            }
        }
        JsonValue::String(text) if !is_variable_placeholder(text) && text.trim() != REDACTED => {
            let (sanitized, nested) = sanitize_text_assignments(text);
            if sanitized != *text {
                *text = sanitized;
                for field in nested {
                    let path = if prefix.is_empty() {
                        field
                    } else {
                        format!("{prefix}.{field}")
                    };
                    push_unique(fields, path);
                }
                if fields.is_empty() && !prefix.is_empty() {
                    push_unique(fields, prefix.to_owned());
                }
            }
        }
        _ => {}
    }
}

/// Redacts every `"sensitiveKey": literal` occurrence in JSON-like or text payloads. This is
/// intentionally syntax-tolerant for malformed JSON and raw assignment/XML text: once a known
/// sensitive key is followed by `:` or `=`, its literal value is replaced with `[REDACTED]`
/// unless it is a `{{variable}}` placeholder.
pub fn sanitize_text_assignments(raw: &str) -> (String, Vec<String>) {
    let chars: Vec<char> = raw.chars().collect();
    let len = chars.len();
    let mut output = String::with_capacity(raw.len());
    let mut fields = Vec::new();
    let mut index = 0usize;
    while index < len {
        let start = index;
        let mut key = String::new();
        let key_end;
        if chars[index] == '"' || chars[index] == '\'' {
            let quote = chars[index];
            let mut cursor = index + 1;
            let mut value = String::new();
            let mut closed = false;
            while cursor < len {
                if chars[cursor] == '\\' && quote == '"' {
                    value.push(chars[cursor]);
                    cursor += 1;
                    if cursor < len {
                        value.push(chars[cursor]);
                        cursor += 1;
                    }
                    continue;
                }
                if chars[cursor] == quote {
                    closed = true;
                    cursor += 1;
                    break;
                }
                value.push(chars[cursor]);
                cursor += 1;
            }
            if !closed {
                output.push(chars[index]);
                index += 1;
                continue;
            }
            key = value;
            key_end = cursor;
        } else if chars[index].is_ascii_alphabetic() || chars[index] == '_' {
            let mut cursor = index;
            while cursor < len
                && (chars[cursor].is_ascii_alphanumeric()
                    || matches!(chars[cursor], '_' | '-' | '.'))
            {
                key.push(chars[cursor]);
                cursor += 1;
            }
            key_end = cursor;
        } else {
            output.push(chars[index]);
            index += 1;
            continue;
        }
        let mut delimiter_index = key_end;
        while delimiter_index < len
            && (chars[delimiter_index] == ' ' || chars[delimiter_index] == '\t')
        {
            delimiter_index += 1;
        }
        let delimiter = chars.get(delimiter_index).copied();
        let is_assignment = matches!(delimiter, Some('=') | Some(':'))
            && delimiter_index + 1 < len
            && !(delimiter == Some(':') && chars.get(delimiter_index + 1) == Some(&':'));
        if !is_assignment || !is_sensitive_data_key(&key) {
            output.extend(chars[start..key_end].iter());
            index = if key_end > start { key_end } else { start + 1 };
            continue;
        }
        let mut value_start = delimiter_index + 1;
        while value_start < len && (chars[value_start] == ' ' || chars[value_start] == '\t') {
            value_start += 1;
        }
        if value_start >= len {
            output.extend(chars[start..key_end].iter());
            index = key_end;
            continue;
        }
        let first = chars[value_start];
        let (replacement, value_end, replaced) = if first == '"' || first == '\'' {
            let quote = first;
            let mut cursor = value_start + 1;
            let mut value = String::new();
            let mut closed = false;
            while cursor < len {
                if chars[cursor] == '\\' && quote == '"' {
                    value.push(chars[cursor]);
                    cursor += 1;
                    if cursor < len {
                        value.push(chars[cursor]);
                        cursor += 1;
                    }
                    continue;
                }
                if chars[cursor] == quote {
                    closed = true;
                    cursor += 1;
                    break;
                }
                value.push(chars[cursor]);
                cursor += 1;
            }
            if !closed {
                (format!("{quote}{REDACTED}"), len, true)
            } else if is_variable_placeholder(&value) || value.trim() == REDACTED {
                (chars[value_start..cursor].iter().collect(), cursor, false)
            } else {
                (format!("{quote}{REDACTED}{quote}"), cursor, true)
            }
        } else if first == '{' && chars.get(value_start + 1) == Some(&'{') {
            let mut cursor = value_start + 2;
            let mut closed = false;
            while cursor + 1 < len {
                if chars[cursor] == '}' && chars[cursor + 1] == '}' {
                    cursor += 2;
                    closed = true;
                    break;
                }
                cursor += 1;
            }
            let value: String = chars[value_start..cursor].iter().collect();
            if closed && is_variable_placeholder(&value) {
                (value.clone(), cursor, false)
            } else {
                (REDACTED.to_owned(), if closed { cursor } else { len }, true)
            }
        } else {
            let mut cursor = value_start;
            let stop = |ch: char, delimiter: char| {
                if delimiter == ':' {
                    matches!(ch, '\n' | '\r' | ';' | ',' | '}' | ']')
                } else {
                    matches!(
                        ch,
                        '&' | ';' | ',' | '\n' | '\r' | ' ' | '\t' | ')' | ']' | '}'
                    )
                }
            };
            while cursor < len && !stop(chars[cursor], delimiter.unwrap_or('=')) {
                cursor += 1;
            }
            let value: String = chars[value_start..cursor].iter().collect();
            if value.is_empty() || value.trim() == REDACTED || is_variable_placeholder(value.trim())
            {
                (value, cursor, false)
            } else {
                (REDACTED.to_owned(), cursor, true)
            }
        };
        output.extend(chars[start..value_start].iter());
        if replaced {
            output.push_str(&replacement);
            push_unique(&mut fields, key);
        } else {
            output.extend(chars[value_start..value_end].iter());
        }
        index = value_end.max(value_start);
    }
    (output, fields)
}

/// Sanitizes JSON text: valid JSON is redacted recursively (preserving formatting when no
/// secret is present); malformed JSON falls back to textual assignment redaction and reports a
/// partial diagnostic. Never returns a literal sensitive value.
pub fn sanitize_json_payload(
    raw: &str,
    source_path: &str,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> SanitizedPayload {
    match serde_json::from_str::<JsonValue>(raw) {
        Ok(mut value) => {
            let mut fields = Vec::new();
            redact_json_value(&mut value, "", &mut fields);
            if fields.is_empty() {
                return SanitizedPayload {
                    text: raw.to_owned(),
                    redacted_fields: fields,
                    changed: false,
                    parsed_json: true,
                };
            }
            push_sensitive_diag(&fields, source_path, diagnostics);
            SanitizedPayload {
                text: serde_json::to_string(&value).unwrap_or_else(|_| REDACTED.to_owned()),
                redacted_fields: fields,
                changed: true,
                parsed_json: true,
            }
        }
        Err(_) => {
            let (text, fields) = sanitize_text_assignments(raw);
            let changed = text != raw;
            push_sensitive_diag(&fields, source_path, diagnostics);
            push_fallback_diag(
                source_path,
                "Malformed JSON payload was conservatively redacted as raw text",
                diagnostics,
            );
            SanitizedPayload {
                text,
                redacted_fields: fields,
                changed,
                parsed_json: false,
            }
        }
    }
}

/// Sanitizes GraphQL variables (JSON object / JSON string). Valid objects are recursively
/// redacted; malformed or non-object variables are cleared to `{}` with a diagnostic instead of
/// being persisted verbatim.
pub fn sanitize_graphql_variables_payload(
    raw: &str,
    source_path: &str,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> SanitizedPayload {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return SanitizedPayload {
            text: raw.to_owned(),
            ..SanitizedPayload::default()
        };
    }
    if is_variable_placeholder(trimmed) {
        return SanitizedPayload {
            text: raw.to_owned(),
            parsed_json: true,
            ..SanitizedPayload::default()
        };
    }
    match serde_json::from_str::<JsonValue>(trimmed) {
        Ok(JsonValue::Object(mut map)) => {
            let mut value = JsonValue::Object(std::mem::take(&mut map));
            let mut fields = Vec::new();
            redact_json_value(&mut value, "", &mut fields);
            let changed = !fields.is_empty();
            push_sensitive_diag(&fields, source_path, diagnostics);
            let text = if changed {
                serde_json::to_string(&value).unwrap_or_else(|_| "{}".to_owned())
            } else {
                raw.to_owned()
            };
            SanitizedPayload {
                text,
                redacted_fields: fields,
                changed,
                parsed_json: true,
            }
        }
        _ => {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::TargetConstraint,
                source_path,
                "Invalid or non-object GraphQL variables were cleared",
            ));
            SanitizedPayload {
                text: "{}".to_owned(),
                redacted_fields: Vec::new(),
                changed: true,
                parsed_json: false,
            }
        }
    }
}

/// Conservative dispatcher for raw/XML/text bodies. JSON-looking text (even malformed), form-like
/// `key=value` text (even without a mime type), XML sensitive elements/attributes and inline
/// sensitive assignments are all redacted before the draft is built.
pub fn sanitize_raw_payload(
    raw: &str,
    content_type_hint: Option<&str>,
    source_path: &str,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> SanitizedPayload {
    let hint = content_type_hint.unwrap_or("").to_ascii_lowercase();
    let trimmed = raw.trim_start();
    let json_hint = hint.contains("json");
    let xml_hint = hint.contains("xml");
    if json_hint || trimmed.starts_with('{') || trimmed.starts_with('[') {
        let mut result = sanitize_json_payload(raw, source_path, diagnostics);
        if json_hint && !result.parsed_json {
            result.changed = result.changed || result.text != raw;
        }
        return result;
    }
    if xml_hint || trimmed.starts_with('<') {
        return sanitize_xml_payload(raw, source_path, diagnostics);
    }
    let (text, fields) = sanitize_text_assignments(raw);
    let changed = text != raw;
    push_sensitive_diag(&fields, source_path, diagnostics);
    if changed {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::Partial,
            source_path,
            "Sensitive raw/text value(s) were conservatively redacted",
        ));
    }
    SanitizedPayload {
        text,
        redacted_fields: fields,
        changed,
        parsed_json: false,
    }
}

/// Redacts a literal value for one sensitive key unless it is a placeholder/control-safe value.
/// Returns true when the value was replaced.
fn redact_if_sensitive(key: &str, value: &mut String, predicate: fn(&str) -> bool) -> bool {
    let sensitive = predicate(key) && !value.is_empty() && !is_variable_placeholder(value);
    if sensitive || has_forbidden_control(value) {
        *value = REDACTED.to_owned();
        true
    } else {
        false
    }
}

/// Redacts one literal value when its key matches the query-parameter sensitive rule.
pub fn redact_sensitive_query_value(key: &str, value: &mut String) -> bool {
    redact_if_sensitive(key, value, is_sensitive_query_key)
}

/// Redacts one literal value when its key matches the body/form/parameter data-key rule.
pub fn redact_sensitive_data_value(key: &str, value: &mut String) -> bool {
    redact_if_sensitive(key, value, is_sensitive_data_key)
}

/// Masks literal sensitive/control query values and returns the redacted parameter names.
pub fn sanitize_import_query_rows(rows: &mut [KeyValue]) -> Vec<String> {
    let mut redacted = Vec::new();
    for row in rows.iter_mut() {
        if redact_if_sensitive(&row.key, &mut row.value, is_sensitive_query_key)
            || has_forbidden_control(&row.key)
        {
            push_unique(&mut redacted, row.key.clone());
        }
    }
    redacted
}

/// Sanitizes one body/form row value in place and records a redaction diagnostic.
pub fn sanitize_sensitive_row_value(
    key: &str,
    value: &mut String,
    source_path: &str,
    diagnostics: &mut Vec<ImportDiagnostic>,
) {
    if is_sensitive_data_key(key)
        && !value.is_empty()
        && !is_variable_placeholder(value)
        && value.trim() != REDACTED
    {
        *value = REDACTED.to_owned();
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            source_path,
            format!("Sensitive field '{key}' was redacted"),
        ));
    }
}

/// Sanitizes form/urlencoded rows using the unified sensitive data key rule.
pub fn sanitize_form_rows(
    rows: &mut [KeyValue],
    source_path: &str,
    diagnostics: &mut Vec<ImportDiagnostic>,
) {
    for row in rows.iter_mut() {
        sanitize_sensitive_row_value(&row.key, &mut row.value, source_path, diagnostics);
    }
}

/// Redacts a single query row for preview/export (mask value unless placeholder).
pub fn redact_query_row(row: &KeyValue) -> KeyValue {
    let mut redacted = row.clone();
    let _ = redact_if_sensitive(&row.key, &mut redacted.value, is_sensitive_query_key);
    redacted
}

#[cfg(test)]
#[path = "sanitize_tests.rs"]
mod tests;
