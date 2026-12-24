//! URL/query normalization and projection shared by import adapters, execution and cURL export.
//!
//! APIX stores a URL without the query string plus ordered `query[]` rows. Imported rows are
//! normalized once; execution and export project enabled rows back without re-reading the same
//! definition twice.

pub use super::sanitize::{
    extract_template_name, has_forbidden_control, import_header_is_sensitive,
    is_sensitive_data_key, is_sensitive_query_key, is_sensitive_variable_name,
    is_variable_placeholder, redact_query_row, redact_sensitive_data_value,
    redact_sensitive_query_value, sanitize_form_rows, sanitize_import_query_rows,
    sanitize_sensitive_row_value, REDACTED,
};
use super::KeyValue;
use url::Url;

/// Result of splitting a source URL and merging query definitions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryNormalization {
    /// URL without its query string (fragment is kept).
    pub base_url: String,
    /// URL query rows first (actual values, enabled), then unmatched definitions as disabled.
    pub rows: Vec<KeyValue>,
    /// Definitions that were absent from the URL (or disabled while present in the URL).
    pub source_conflicts: usize,
    /// True when any query definition conflicted with the URL.
    pub had_conflict: bool,
    /// True when the URL carried userinfo that was stripped.
    pub userinfo_stripped: bool,
}

/// Splits a raw URL into base (fragment kept) and raw query string. Templates are preserved.
pub fn split_url_query(raw_url: &str) -> (String, Option<String>) {
    let trimmed = raw_url.trim();
    let (before_fragment, fragment) = match trimmed.split_once('#') {
        Some((before, fragment)) => (before, Some(fragment)),
        None => (trimmed, None),
    };
    let (base, query) = match before_fragment.split_once('?') {
        Some((base, query)) => (base, Some(query.to_owned())),
        None => (before_fragment, None),
    };
    let base_with_fragment = match fragment {
        Some(fragment) => format!("{base}#{fragment}"),
        None => base.to_owned(),
    };
    (base_with_fragment, query)
}

fn parse_query_pairs(raw_query: &str) -> Vec<(String, String)> {
    url::form_urlencoded::parse(raw_query.as_bytes())
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect()
}

/// Strips userinfo from a URL authority without requiring full URL parsing (templates kept).
pub fn strip_url_userinfo(raw_url: &str) -> (String, bool) {
    let Some(scheme_index) = raw_url.find("://") else {
        return (raw_url.to_owned(), false);
    };
    let authority_start = scheme_index + 3;
    let rest = &raw_url[authority_start..];
    let authority_len = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_len];
    let Some(at) = authority.rfind('@') else {
        return (raw_url.to_owned(), false);
    };
    let mut output = String::with_capacity(raw_url.len() - at - 1);
    output.push_str(&raw_url[..authority_start]);
    output.push_str(&authority[at + 1..]);
    output.push_str(&rest[authority_len..]);
    (output, true)
}

/// Normalizes a source URL plus optional query definitions into APIX `url + query[]`.
///
/// * parameters actually present in the URL stay enabled with their actual values, preserving
///   order, duplicates and empty values;
/// * definitions absent from the URL become disabled rows and count as source conflicts;
/// * definitions are never used to invent values for parameters already in the URL.
pub fn normalize_import_url(raw_url: &str, definitions: &[KeyValue]) -> QueryNormalization {
    let (stripped_url, userinfo_stripped) = strip_url_userinfo(raw_url);
    let (base_url, raw_query) = split_url_query(&stripped_url);
    let pairs = raw_query
        .as_deref()
        .map(parse_query_pairs)
        .unwrap_or_default();
    let mut matched = vec![false; pairs.len()];
    let mut rows: Vec<KeyValue> = pairs
        .iter()
        .map(|(key, value)| KeyValue {
            key: key.clone(),
            value: value.clone(),
            enabled: true,
        })
        .collect();
    let mut source_conflicts = 0usize;
    for definition in definitions {
        if definition.key.is_empty() && definition.value.is_empty() {
            continue;
        }
        if let Some(index) = pairs
            .iter()
            .enumerate()
            .find(|(index, (key, _))| !matched[*index] && key == &definition.key)
            .map(|(index, _)| index)
        {
            matched[index] = true;
            if !definition.enabled {
                // Actual URL presence wins; still surface the definition mismatch.
                source_conflicts += 1;
            }
        } else {
            rows.push(KeyValue {
                key: definition.key.clone(),
                value: definition.value.clone(),
                enabled: false,
            });
            source_conflicts += 1;
        }
    }
    QueryNormalization {
        base_url,
        rows,
        source_conflicts,
        had_conflict: source_conflicts > 0,
        userinfo_stripped,
    }
}

/// Shared execution projection: URL query pairs first, then enabled independent query rows.
/// Disabled rows never contribute. Returns `None` when the URL is not an absolute HTTP(S) URL.
pub fn project_url_with_query(raw_url: &str, query: &[KeyValue]) -> Option<String> {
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

fn encode_query_component(value: &str) -> String {
    let mut output = String::new();
    let bytes = value.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index..].starts_with(b"{{") {
            if let Some(end) = value[index + 2..].find("}}") {
                let inner = &value[index + 2..index + 2 + end];
                if is_variable_placeholder(&format!("{{{{{inner}}}}}")) {
                    output.push_str(&value[index..index + 2 + end + 2]);
                    index += 2 + end + 2;
                    continue;
                }
            }
        }
        let ch = value[index..].chars().next().unwrap_or_default();
        let encoded: String =
            url::form_urlencoded::byte_serialize(ch.to_string().as_bytes()).collect();
        output.push_str(&encoded);
        index += ch.len_utf8();
    }
    output
}

/// Template-safe projection used by cURL export when the URL still contains `{{variables}}`
/// and cannot be parsed as an absolute URL yet. Literal values use the same form encoding as
/// execution; placeholders stay readable.
pub fn project_template_url_with_query(raw_url: &str, query: &[KeyValue]) -> String {
    let enabled: Vec<&KeyValue> = query.iter().filter(|row| row.enabled).collect();
    if enabled.is_empty() {
        return raw_url.to_owned();
    }
    let (before_fragment, fragment) = match raw_url.split_once('#') {
        Some((before, fragment)) => (before, Some(fragment)),
        None => (raw_url, None),
    };
    let (base, existing_query) = match before_fragment.split_once('?') {
        Some((base, query)) => (base, Some(query)),
        None => (before_fragment, None),
    };
    let mut query_parts: Vec<String> = existing_query
        .map(|raw| {
            raw.split('&')
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    for row in enabled {
        query_parts.push(format!(
            "{}={}",
            encode_query_component(&row.key),
            encode_query_component(&row.value)
        ));
    }
    let mut output = format!("{base}?{}", query_parts.join("&"));
    if let Some(fragment) = fragment {
        output.push('#');
        output.push_str(fragment);
    }
    output
}

/// Redacts a URL for previews: strips userinfo and masks literal sensitive query values while
/// keeping `{{variable}}` placeholders. Raw encoding is otherwise preserved.
pub fn redact_import_url(raw_url: &str) -> String {
    let (stripped, _) = strip_url_userinfo(raw_url);
    let (before_fragment, fragment) = match stripped.split_once('#') {
        Some((before, fragment)) => (before, Some(fragment)),
        None => (stripped.as_str(), None),
    };
    let Some((base, raw_query)) = before_fragment.split_once('?') else {
        return stripped;
    };
    let mut parts = Vec::new();
    for part in raw_query.split('&') {
        if part.is_empty() {
            continue;
        }
        let (raw_key, raw_value) = match part.split_once('=') {
            Some((key, value)) => (key, Some(value)),
            None => (part, None),
        };
        let key = url::form_urlencoded::parse(raw_key.as_bytes())
            .next()
            .map(|(key, _)| key.into_owned())
            .unwrap_or_else(|| raw_key.to_owned());
        if is_sensitive_query_key(&key)
            && raw_value.is_some_and(|value| !is_variable_placeholder(value))
        {
            parts.push(format!("{raw_key}={REDACTED}"));
        } else {
            parts.push(part.to_owned());
        }
    }
    let mut output = format!("{base}?{}", parts.join("&"));
    if let Some(fragment) = fragment {
        output.push('#');
        output.push_str(fragment);
    }
    output
}

/// Result of sanitizing an OpenAPI/server base URL before it enters collection variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SanitizedServerUrl {
    pub url: String,
    pub userinfo_removed: bool,
    pub redacted_query_keys: Vec<String>,
}

/// Strips URL userinfo and masks literal sensitive query values while preserving `{{variable}}`
/// placeholders. Used for OpenAPI `servers[0].url` and other base URL values.
pub fn sanitize_server_url(raw_url: &str) -> SanitizedServerUrl {
    let (stripped, userinfo_removed) = strip_url_userinfo(raw_url);
    let (before_fragment, fragment) = match stripped.split_once('#') {
        Some((before, fragment)) => (before, Some(fragment)),
        None => (stripped.as_str(), None),
    };
    let Some((base, raw_query)) = before_fragment.split_once('?') else {
        return SanitizedServerUrl {
            url: stripped,
            userinfo_removed,
            redacted_query_keys: Vec::new(),
        };
    };
    let mut redacted_query_keys = Vec::new();
    let mut parts = Vec::new();
    for part in raw_query.split('&') {
        if part.is_empty() {
            continue;
        }
        let (raw_key, raw_value) = match part.split_once('=') {
            Some((key, value)) => (key, Some(value)),
            None => (part, None),
        };
        let decoded_key = url::form_urlencoded::parse(raw_key.as_bytes())
            .next()
            .map(|(key, _)| key.into_owned())
            .unwrap_or_else(|| raw_key.to_owned());
        let decoded_value = raw_value
            .map(|value| {
                url::form_urlencoded::parse(value.as_bytes())
                    .next()
                    .map(|(_, value)| value.into_owned())
                    .unwrap_or_else(|| value.to_owned())
            })
            .unwrap_or_default();
        if is_sensitive_query_key(&decoded_key)
            && raw_value.is_some()
            && !is_variable_placeholder(&decoded_value)
        {
            parts.push(format!("{raw_key}={REDACTED}"));
            if !redacted_query_keys.iter().any(|key| key == &decoded_key) {
                redacted_query_keys.push(decoded_key);
            }
        } else {
            parts.push(part.to_owned());
        }
    }
    let mut url = format!("{base}?{}", parts.join("&"));
    if let Some(fragment) = fragment {
        url.push('#');
        url.push_str(fragment);
    }
    SanitizedServerUrl {
        url,
        userinfo_removed,
        redacted_query_keys,
    }
}

/// Parses an `application/x-www-form-urlencoded` payload into ordered rows, preserving duplicates.
pub fn parse_form_pairs(raw: &str) -> Vec<KeyValue> {
    url::form_urlencoded::parse(raw.as_bytes())
        .map(|(key, value)| KeyValue {
            key: key.into_owned(),
            value: value.into_owned(),
            enabled: true,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::sanitize::{
        has_forbidden_control, import_header_is_sensitive, is_sensitive_variable_name,
        sanitize_import_query_rows,
    };

    fn row(key: &str, value: &str, enabled: bool) -> KeyValue {
        KeyValue {
            key: key.into(),
            value: value.into(),
            enabled,
        }
    }

    #[test]
    fn normalizes_url_query_and_unmatched_definitions_without_duplicates() {
        let defs = vec![
            row("a", "definition-should-not-win", true),
            row("b", "2", true),
            row("c", "optional", false),
        ];
        let normalized = normalize_import_url("https://example.test/p?a=1&a=3&empty=#frag", &defs);
        assert_eq!(normalized.base_url, "https://example.test/p#frag");
        assert_eq!(
            normalized.rows,
            vec![
                row("a", "1", true),
                row("a", "3", true),
                row("empty", "", true),
                row("b", "2", false),
                row("c", "optional", false),
            ]
        );
        assert_eq!(normalized.source_conflicts, 2);
        assert!(normalized.had_conflict);
    }

    #[test]
    fn matching_definition_with_empty_url_value_does_not_fabricate() {
        let defs = vec![row("q", "suggested", true)];
        let normalized = normalize_import_url("https://example.test/p?q=", &defs);
        assert_eq!(normalized.rows, vec![row("q", "", true)]);
        assert_eq!(normalized.source_conflicts, 0);
        assert!(!normalized.had_conflict);
    }

    #[test]
    fn projection_matches_execution_merge_and_ignores_disabled_rows() {
        let query = vec![
            row("x", "1", true),
            row("off", "2", false),
            row("x", "3", true),
        ];
        let projected = project_url_with_query("https://example.test/p?first=0", &query).unwrap();
        assert_eq!(projected, "https://example.test/p?first=0&x=1&x=3");
        let no_query = project_url_with_query("https://example.test/p?existing=1", &[]).unwrap();
        assert_eq!(no_query, "https://example.test/p?existing=1");
        assert!(project_url_with_query("{{baseUrl}}/x", &query).is_none());
    }

    #[test]
    fn template_projection_preserves_placeholders_and_strips_disabled_rows() {
        let query = vec![row("token", "{{t}}", true), row("off", "1", false)];
        let projected = project_template_url_with_query("{{baseUrl}}/p?a=1#f", &query);
        assert_eq!(projected, "{{baseUrl}}/p?a=1&token={{t}}#f");
    }

    #[test]
    fn redaction_masks_sensitive_query_and_userinfo_but_keeps_placeholders() {
        assert_eq!(
            redact_import_url("https://u:p@example.test/p?token=secret&q={{q}}"),
            "https://example.test/p?token=[REDACTED]&q={{q}}"
        );
        let (stripped, changed) = strip_url_userinfo("postgres://user:pass@host/db");
        assert!(changed);
        assert_eq!(stripped, "postgres://host/db");
    }

    #[test]
    fn sanitize_rows_masks_secrets_and_control_characters() {
        let mut rows = vec![
            row("token", "abc", true),
            row("ok", "value", true),
            row("raw", "bad\nvalue", true),
            row("placeholder", "{{token}}", true),
        ];
        let redacted = sanitize_import_query_rows(&mut rows);
        assert_eq!(rows[0].value, "[REDACTED]");
        assert_eq!(rows[1].value, "value");
        assert_eq!(rows[2].value, "[REDACTED]");
        assert_eq!(rows[3].value, "{{token}}");
        assert_eq!(redacted, vec!["token".to_owned(), "raw".to_owned()]);
    }

    #[test]
    fn server_url_sanitizer_strips_userinfo_and_redacts_sensitive_query() {
        let sanitized = sanitize_server_url(
            "https://user:pass@example.test/api?token=SERVER-SECRET&q=1&keep={{v}}",
        );
        assert_eq!(
            sanitized.url,
            "https://example.test/api?token=[REDACTED]&q=1&keep={{v}}"
        );
        assert!(sanitized.userinfo_removed);
        assert_eq!(sanitized.redacted_query_keys, vec!["token".to_owned()]);
        assert!(!sanitized.url.contains("SERVER-SECRET"));
        assert!(!sanitized.url.contains("user:pass"));
    }

    #[test]
    fn detects_sensitive_names_and_placeholders() {
        assert!(import_header_is_sensitive("Authorization"));
        assert!(import_header_is_sensitive("Set-Cookie"));
        assert!(!import_header_is_sensitive("Accept"));
        assert!(is_sensitive_variable_name("apiToken"));
        assert!(!is_sensitive_variable_name("baseUrl"));
        assert!(is_variable_placeholder("{{baseUrl}}"));
        assert!(!is_variable_placeholder("Bearer {{token}}"));
        assert!(has_forbidden_control("a\u{0000}b"));
        assert!(!has_forbidden_control("a\tb"));
    }
}
