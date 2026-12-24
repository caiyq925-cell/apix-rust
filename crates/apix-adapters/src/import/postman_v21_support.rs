//! Postman v2.1 event script and collection variable helpers.

use apix_core::domain::{
    has_forbidden_control, is_valid_variable_name, project_template_url_with_query,
    ImportDiagnostic, KeyValue, MappingCategory,
};
use serde_json::Value;

use super::{normalize_query_with_diagnostics, push_header, value_string_lossy};

pub(super) fn event_scripts(
    item: &Value,
    source: &str,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> Option<(Option<String>, Option<String>)> {
    let events = item.get("event").and_then(Value::as_array)?;
    let mut pre: Vec<String> = Vec::new();
    let mut post: Vec<String> = Vec::new();
    for (index, event) in events.iter().enumerate() {
        let listen = event.get("listen").and_then(Value::as_str).unwrap_or("");
        let script = event.get("script").and_then(Value::as_object);
        let exec_lines: Vec<String> = script
            .and_then(|script| script.get("exec"))
            .map(|exec| match exec {
                Value::Array(lines) => lines
                    .iter()
                    .map(|line| {
                        line.as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| line.to_string())
                    })
                    .collect(),
                Value::String(text) => vec![text.clone()],
                _ => Vec::new(),
            })
            .unwrap_or_default();
        let joined = exec_lines.join("\n");
        if joined.trim().is_empty() {
            continue;
        }
        let capped = apix_core::domain::truncate_utf8(joined, 65_536);
        let event_path = format!("{source}.event[{index}]");
        match listen {
            "prerequest" => {
                pre.push(capped);
                diagnostics.push(
                    ImportDiagnostic::new(
                        MappingCategory::LostScript,
                        event_path,
                        "Pre-request script preserved in the disabled hook slot; not executed",
                    )
                    .preserved(true),
                );
            }
            "test" | "postresponse" => {
                post.push(capped);
                diagnostics.push(
                    ImportDiagnostic::new(
                        MappingCategory::LostScript,
                        event_path,
                        "Post-response script preserved in the disabled hook slot; not executed",
                    )
                    .preserved(true),
                );
            }
            _ => diagnostics.push(ImportDiagnostic::new(
                MappingCategory::LostScript,
                event_path,
                "Unsupported event listener was not preserved or executed",
            )),
        }
    }
    let pre = (!pre.is_empty()).then(|| pre.join("\n"));
    let post = (!post.is_empty()).then(|| post.join("\n"));
    Some((pre, post))
}

pub(super) fn parse_collection_variables(
    root: &Value,
    extras: &mut Vec<ImportDiagnostic>,
) -> Vec<KeyValue> {
    let Some(variables) = root.get("variable").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for (index, variable) in variables.iter().enumerate() {
        let key = value_string_lossy(variable.get("key"));
        if !is_valid_variable_name(&key) {
            extras.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                format!("variable[{index}]"),
                "Collection variable with an invalid name was omitted",
            ));
            continue;
        }
        let disabled = variable
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let declared_secret = variable
            .get("type")
            .and_then(Value::as_str)
            .is_some_and(|kind| kind.eq_ignore_ascii_case("secret"));
        let mut value = value_string_lossy(variable.get("value"));
        if apix_core::domain::is_sensitive_variable_name(&key) || declared_secret {
            if !value.is_empty() {
                extras.push(ImportDiagnostic::new(
                    MappingCategory::UnrecognizedAuth,
                    format!("variable[{index}]"),
                    format!(
                        "Sensitive collection variable '{key}' value was omitted; configure it through Auth or environment secrets"
                    ),
                ));
            }
            value.clear();
        } else if has_forbidden_control(&value) {
            extras.push(ImportDiagnostic::new(
                MappingCategory::TargetConstraint,
                format!("variable[{index}]"),
                format!("Collection variable '{key}' contained control characters and was cleared"),
            ));
            value.clear();
        }
        rows.push(KeyValue {
            key,
            value,
            enabled: !disabled,
        });
    }
    rows
}

pub(super) fn auth_type(value: &Value) -> Option<&str> {
    value.get("auth").and_then(|auth| {
        if auth.is_null() {
            None
        } else {
            auth.get("type").and_then(Value::as_str)
        }
    })
}

pub(super) fn parse_headers(
    request: &Value,
    source: &str,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> Vec<KeyValue> {
    let mut headers = Vec::new();
    let Some(items) = request.get("header").and_then(Value::as_array) else {
        return headers;
    };
    for (index, item) in items.iter().enumerate() {
        let path = format!("{source}.header[{index}]");
        if let Some(line) = item.as_str() {
            if let Some((key, value)) = line.split_once(':') {
                push_header(&mut headers, diagnostics, &path, key, value, true);
            }
            continue;
        }
        let key = value_string_lossy(item.get("key"));
        let value = value_string_lossy(item.get("value"));
        let disabled = item
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        push_header(&mut headers, diagnostics, &path, &key, &value, !disabled);
    }
    headers
}

pub(super) fn parse_url(
    request: &Value,
    source: &str,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> Option<(String, Vec<KeyValue>, Vec<KeyValue>, String)> {
    let url_value = request.get("url")?;
    let mut path_params = Vec::new();
    let defs: Vec<KeyValue>;
    let raw_url: String;
    if let Some(raw) = url_value.as_str() {
        raw_url = raw.to_owned();
        defs = Vec::new();
    } else {
        let object = url_value.as_object()?;
        let mut query_defs = Vec::new();
        if let Some(query) = object.get("query").and_then(Value::as_array) {
            for entry in query {
                let key = value_string_lossy(entry.get("key"));
                let value = value_string_lossy(entry.get("value"));
                if key.is_empty() && value.is_empty() {
                    continue;
                }
                let disabled = entry
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                query_defs.push(KeyValue {
                    key,
                    value,
                    enabled: !disabled,
                });
            }
        }
        if let Some(raw) = object.get("raw").and_then(Value::as_str) {
            raw_url = raw.to_owned();
        } else {
            let host = match object.get("host") {
                Some(Value::Array(parts)) => parts
                    .iter()
                    .map(|part| value_string_lossy(Some(part)))
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join("."),
                Some(Value::String(text)) => text.clone(),
                _ => String::new(),
            };
            let path = match object.get("path") {
                Some(Value::Array(parts)) => parts
                    .iter()
                    .map(|part| value_string_lossy(Some(part)))
                    .collect::<Vec<_>>()
                    .join("/"),
                Some(Value::String(text)) => text.trim_start_matches('/').to_owned(),
                _ => String::new(),
            };
            let protocol = object.get("protocol").and_then(Value::as_str).unwrap_or("");
            let port = object
                .get("port")
                .map(|port| value_string_lossy(Some(port)))
                .unwrap_or_default();
            let mut base = if protocol.is_empty() {
                host
            } else {
                format!("{protocol}://{host}")
            };
            if !port.is_empty() && !base.is_empty() {
                base.push(':');
                base.push_str(&port);
            }
            if !path.is_empty() {
                if !base.ends_with('/') {
                    base.push('/');
                }
                base.push_str(&path);
            }
            let enabled_defs: Vec<KeyValue> = query_defs
                .iter()
                .filter(|row| row.enabled)
                .cloned()
                .collect();
            raw_url = project_template_url_with_query(&base, &enabled_defs);
        }
        if let Some(variables) = object.get("variable").and_then(Value::as_array) {
            for variable in variables {
                let key = value_string_lossy(variable.get("key"));
                if !apix_core::domain::is_valid_path_param_key(&key) {
                    continue;
                }
                let mut value = value_string_lossy(variable.get("value"));
                if has_forbidden_control(&value) {
                    diagnostics.push(ImportDiagnostic::new(
                        MappingCategory::TargetConstraint,
                        format!("{source}.url.variable"),
                        format!(
                            "Path variable '{key}' contained control characters and was cleared"
                        ),
                    ));
                    value.clear();
                }
                path_params.push(KeyValue::enabled(key, value));
            }
        }
        defs = query_defs;
    }
    if raw_url.trim().is_empty() {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            format!("{source}.url"),
            "Request URL is missing",
        ));
        return None;
    }
    let (base_url, rows, preview) = match normalize_query_with_diagnostics(
        &raw_url,
        &defs,
        &format!("{source}.url"),
        diagnostics,
    ) {
        Ok(value) => value,
        Err(error) => {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                format!("{source}.url"),
                error.message,
            ));
            return None;
        }
    };
    Some((base_url, rows, path_params, preview))
}
