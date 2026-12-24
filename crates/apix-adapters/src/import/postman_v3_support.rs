//! Postman v3 Local View YAML/body/resource helpers.

use std::collections::{BTreeMap, BTreeSet};

use apix_core::domain::{
    extract_path_placeholders, has_forbidden_control, import_invalid, import_too_large,
    is_valid_media_type, is_valid_variable_name, redact_sensitive_data_value, sanitize_form_rows,
    sanitize_graphql_variables_payload, sanitize_import_name, sanitize_json_payload,
    sanitize_raw_payload, sanitize_xml_payload, AppError, BodyKind, ImportDiagnostic,
    ImportInputFile, KeyValue, MappingCategory, MultipartField, MultipartFieldKind,
};
use serde_json::Value;

use super::{
    parse_yaml_strict, push_header, sanitize_single_name, value_string_lossy, ImportedBody,
};

pub(super) fn normalize_relative(path: &str) -> String {
    path.trim_start_matches("./").to_owned()
}

pub(super) fn strip_root_prefix(files: &mut [ImportInputFile]) -> String {
    let mut root_prefix = String::new();
    let mut best_segments = usize::MAX;
    for file in files.iter() {
        let path = normalize_relative(&file.path);
        if let Some(prefix) = path.strip_suffix(".resources/definition.yaml") {
            let segments = if prefix.is_empty() {
                0
            } else {
                prefix.trim_end_matches('/').split('/').count()
            };
            if segments < best_segments {
                best_segments = segments;
                root_prefix = prefix.trim_end_matches('/').to_owned();
            }
        } else if path == ".resources/definition.yaml" || path == "definition.yaml" {
            root_prefix.clear();
            best_segments = 0;
        }
    }
    if best_segments == usize::MAX {
        // No root definition: strip a common single top-level directory when every file shares it.
        let all_paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
        if let Some(first) = all_paths.first() {
            if let Some((dir, _)) = first.rsplit_once('/') {
                if all_paths
                    .iter()
                    .all(|path| path.starts_with(&format!("{dir}/")) && path.len() > dir.len() + 1)
                {
                    root_prefix = dir.to_owned();
                }
            }
        }
    }
    let strip = if root_prefix.is_empty() {
        String::new()
    } else {
        format!("{root_prefix}/")
    };
    for file in files.iter_mut() {
        let normalized = normalize_relative(&file.path);
        file.path = if !strip.is_empty() {
            normalized
                .strip_prefix(&strip)
                .unwrap_or(&normalized)
                .to_owned()
        } else {
            normalized
        };
    }
    root_prefix
}

pub(super) fn parse_yaml_file(path: &str, content: &str) -> Result<Value, AppError> {
    let value = match parse_yaml_strict(content) {
        Ok(value) => value,
        Err(error)
            if error.code == apix_core::domain::error_codes::IMPORT_TOO_LARGE
                || error.code == apix_core::domain::error_codes::IMPORT_UNSUPPORTED =>
        {
            return Err(error);
        }
        Err(_) => return Err(import_invalid(format!("YAML file is not valid: {path}"))),
    };
    if !value.is_object() {
        return Err(import_invalid(format!(
            "YAML resource must be an object: {path}"
        )));
    }
    Ok(value)
}

pub(super) fn def_name(value: &Value, fallback: &str) -> String {
    value
        .get("name")
        .and_then(Value::as_str)
        .map(|name| sanitize_import_name(name, fallback, 128))
        .unwrap_or_else(|| sanitize_import_name(fallback, "Folder", 128))
}

pub(super) fn folder_display_name(folder_defs: &BTreeMap<String, Value>, dir: &str) -> String {
    if let Some(def) = folder_defs.get(dir) {
        let base = dir.rsplit('/').next().unwrap_or(dir);
        return def_name(def, base);
    }
    dir.rsplit('/').next().unwrap_or(dir).to_owned()
}

pub(super) fn parse_headers(
    value: &Value,
    diagnostics: &mut Vec<ImportDiagnostic>,
    source: &str,
) -> Vec<KeyValue> {
    let mut headers = Vec::new();
    let items = value
        .get("headers")
        .or_else(|| value.get("header"))
        .and_then(Value::as_array);
    let Some(items) = items else {
        return headers;
    };
    for (index, item) in items.iter().enumerate() {
        let path = format!("{source}.headers[{index}]");
        if let Some(line) = item.as_str() {
            if let Some((key, val)) = line.split_once(':') {
                push_header(&mut headers, diagnostics, &path, key, val, true);
            }
            continue;
        }
        let key = value_string_lossy(item.get("key"));
        let val = value_string_lossy(item.get("value"));
        let disabled = item
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        push_header(&mut headers, diagnostics, &path, &key, &val, !disabled);
    }
    headers
}

pub(super) fn parse_query_defs(value: &Value) -> Vec<KeyValue> {
    let Some(query_value) = value.get("queryParams").or_else(|| value.get("query")) else {
        return Vec::new();
    };
    if let Some(items) = query_value.as_array() {
        return items
            .iter()
            .filter_map(|item| {
                let key = value_string_lossy(item.get("key"));
                let value = value_string_lossy(item.get("value"));
                if key.is_empty() && value.is_empty() {
                    return None;
                }
                let disabled = item
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                Some(KeyValue {
                    key,
                    value,
                    enabled: !disabled,
                })
            })
            .collect();
    }
    let Some(map) = query_value.as_object() else {
        return Vec::new();
    };
    map.iter()
        .map(|(key, raw)| match raw {
            Value::Object(object) => {
                let value = value_string_lossy(object.get("value"));
                let disabled = object
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                KeyValue {
                    key: key.clone(),
                    value,
                    enabled: !disabled,
                }
            }
            other => KeyValue {
                key: key.clone(),
                value: value_string_lossy(Some(other)),
                enabled: true,
            },
        })
        .collect()
}

pub(super) fn parse_multipart_items(
    items: &[Value],
    diagnostics: &mut Vec<ImportDiagnostic>,
    source: &str,
) -> Result<Vec<MultipartField>, AppError> {
    if items.len() > apix_core::domain::limits::MAX_MULTIPART_FIELDS {
        return Err(import_too_large(
            "Form-data body exceeds the 32-field limit",
        ));
    }
    let mut fields = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let key = value_string_lossy(item.get("key"));
        if key.is_empty() {
            continue;
        }
        let enabled = !item
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let kind = item.get("type").and_then(Value::as_str).unwrap_or("text");
        let src = item.get("src").and_then(Value::as_str);
        let content_type = item
            .get("contentType")
            .and_then(Value::as_str)
            .filter(|value| is_valid_media_type(value))
            .map(str::to_owned);
        if kind == "file" || src.is_some() {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Partial,
                format!("{source}.body.formdata[{index}]"),
                format!("Form-data file field '{key}' was imported disabled; choose the local file manually"),
            ));
            fields.push(MultipartField {
                key,
                kind: MultipartFieldKind::File,
                value: String::new(),
                file_name: src.and_then(sanitize_single_name),
                content_type,
                enabled: false,
            });
        } else {
            let mut value = value_string_lossy(item.get("value"));
            if has_forbidden_control(&value) {
                value.clear();
            }
            if redact_sensitive_data_value(&key, &mut value) {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::UnrecognizedAuth,
                    format!("{source}.body.formdata[{index}]"),
                    format!("Sensitive form-data field '{key}' was redacted"),
                ));
            }
            fields.push(MultipartField {
                key,
                kind: MultipartFieldKind::Text,
                value,
                file_name: None,
                content_type,
                enabled,
            });
        }
    }
    Ok(fields)
}

pub(super) fn parse_body(
    value: &Value,
    diagnostics: &mut Vec<ImportDiagnostic>,
    source: &str,
) -> Result<ImportedBody, AppError> {
    let Some(body) = value.get("body").and_then(Value::as_object) else {
        return Ok((
            BodyKind::None,
            String::new(),
            Vec::new(),
            Vec::new(),
            String::new(),
            None,
        ));
    };
    let kind = body.get("type").and_then(Value::as_str).unwrap_or("text");
    let content = body.get("content");
    let content_text = match content {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Null) | None => String::new(),
        Some(other) => other.to_string(),
    };
    match kind {
        "text" | "raw" | "string" => {
            if content_text.is_empty() {
                Ok((
                    BodyKind::None,
                    String::new(),
                    Vec::new(),
                    Vec::new(),
                    String::new(),
                    None,
                ))
            } else {
                let body_path = format!("{source}.body.content");
                let trimmed = content_text.trim_start();
                if trimmed.starts_with('{') || trimmed.starts_with('[') {
                    let payload = sanitize_json_payload(&content_text, &body_path, diagnostics);
                    let kind = if payload.parsed_json {
                        BodyKind::Json
                    } else {
                        BodyKind::Raw
                    };
                    Ok((
                        kind,
                        payload.text,
                        Vec::new(),
                        Vec::new(),
                        String::new(),
                        None,
                    ))
                } else if trimmed.starts_with('<') {
                    let payload = sanitize_xml_payload(&content_text, &body_path, diagnostics);
                    Ok((
                        BodyKind::Raw,
                        payload.text,
                        Vec::new(),
                        Vec::new(),
                        String::new(),
                        None,
                    ))
                } else {
                    let payload =
                        sanitize_raw_payload(&content_text, None, &body_path, diagnostics);
                    Ok((
                        BodyKind::Raw,
                        payload.text,
                        Vec::new(),
                        Vec::new(),
                        String::new(),
                        None,
                    ))
                }
            }
        }
        "json" => {
            let text = if let Some(Value::String(text)) = content {
                text.clone()
            } else if content.is_some() {
                content_text.clone()
            } else {
                String::new()
            };
            if text.is_empty() {
                return Ok((
                    BodyKind::None,
                    String::new(),
                    Vec::new(),
                    Vec::new(),
                    String::new(),
                    None,
                ));
            }
            let payload =
                sanitize_json_payload(&text, &format!("{source}.body.content"), diagnostics);
            let kind = if payload.parsed_json {
                BodyKind::Json
            } else {
                BodyKind::Raw
            };
            Ok((
                kind,
                payload.text,
                Vec::new(),
                Vec::new(),
                String::new(),
                None,
            ))
        }
        "xml" => {
            let payload = sanitize_xml_payload(
                &content_text,
                &format!("{source}.body.content"),
                diagnostics,
            );
            Ok((
                BodyKind::Xml,
                payload.text,
                Vec::new(),
                Vec::new(),
                String::new(),
                None,
            ))
        }
        "urlencoded" => {
            let items = body
                .get("urlencoded")
                .or_else(|| body.get("value"))
                .and_then(Value::as_array);
            let mut rows = Vec::new();
            if let Some(items) = items {
                for item in items {
                    let key = value_string_lossy(item.get("key"));
                    let value = value_string_lossy(item.get("value"));
                    if key.is_empty() && value.is_empty() {
                        continue;
                    }
                    let enabled = !item
                        .get("disabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    rows.push(KeyValue {
                        key,
                        value,
                        enabled,
                    });
                }
            } else if !content_text.is_empty() {
                rows = apix_core::domain::parse_form_pairs(&content_text);
            }
            sanitize_form_rows(&mut rows, &format!("{source}.body"), diagnostics);
            Ok((
                BodyKind::FormUrlEncoded,
                String::new(),
                rows,
                Vec::new(),
                String::new(),
                None,
            ))
        }
        "formdata" => {
            let items = body
                .get("formdata")
                .or_else(|| body.get("value"))
                .and_then(Value::as_array);
            let Some(items) = items else {
                return Ok((
                    BodyKind::None,
                    String::new(),
                    Vec::new(),
                    Vec::new(),
                    String::new(),
                    None,
                ));
            };
            let fields = parse_multipart_items(items, diagnostics, source)?;
            Ok((
                BodyKind::FormData,
                String::new(),
                Vec::new(),
                fields,
                String::new(),
                None,
            ))
        }
        "graphql" => {
            let object = body.get("graphql").and_then(Value::as_object);
            let query = object
                .map(|value| value_string_lossy(value.get("query")))
                .filter(|query| !query.is_empty())
                .unwrap_or_else(|| content_text.clone());
            let variables_raw = object
                .and_then(|value| value.get("variables"))
                .map(|value| match value {
                    Value::String(text) => text.clone(),
                    Value::Null => String::new(),
                    other => other.to_string(),
                })
                .unwrap_or_default();
            let variables = sanitize_graphql_variables_payload(
                &variables_raw,
                &format!("{source}.body.graphql.variables"),
                diagnostics,
            )
            .text;
            let operation = object
                .and_then(|value| value.get("operationName"))
                .and_then(Value::as_str)
                .filter(|name| !name.trim().is_empty())
                .map(str::to_owned);
            Ok((
                BodyKind::Graphql,
                query,
                Vec::new(),
                Vec::new(),
                variables,
                operation,
            ))
        }
        "file" => {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                format!("{source}.body"),
                "Postman v3 file body was not read; configure the body manually",
            ));
            Ok((
                BodyKind::None,
                String::new(),
                Vec::new(),
                Vec::new(),
                String::new(),
                None,
            ))
        }
        other => {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                format!("{source}.body"),
                format!("Postman v3 body type '{other}' is not supported"),
            ));
            Ok((
                BodyKind::None,
                String::new(),
                Vec::new(),
                Vec::new(),
                String::new(),
                None,
            ))
        }
    }
}

pub(super) fn parse_path_params(
    value: &Value,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> Vec<KeyValue> {
    let items = value
        .get("pathParams")
        .or_else(|| value.get("pathVariables"))
        .and_then(Value::as_array);
    let mut rows = Vec::new();
    if let Some(items) = items {
        for item in items {
            let key = value_string_lossy(item.get("key"));
            if !apix_core::domain::is_valid_path_param_key(&key) {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::TargetConstraint,
                    "pathParams",
                    "Invalid path parameter name was omitted",
                ));
                continue;
            }
            let mut value = value_string_lossy(item.get("value"));
            if has_forbidden_control(&value) {
                value.clear();
            }
            let enabled = !item
                .get("disabled")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            rows.push(KeyValue {
                key,
                value,
                enabled,
            });
        }
    }
    rows
}

pub(super) fn ensure_path_placeholders(
    url: &str,
    rows: &mut Vec<KeyValue>,
    diagnostics: &mut Vec<ImportDiagnostic>,
) {
    for name in extract_path_placeholders(url) {
        if rows.iter().any(|row| row.key == name && row.enabled) {
            continue;
        }
        let var_name = format!("p_{name}");
        rows.push(KeyValue::enabled(
            name.clone(),
            format!("{{{{{var_name}}}}}"),
        ));
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::VariableToConfirm,
            format!("pathParams.{name}"),
            format!("Path parameter '{name}' has no value; confirm variable '{var_name}'"),
        ));
    }
}

pub(super) fn parse_collection_variables_value(
    value: &Value,
    extras: &mut Vec<ImportDiagnostic>,
    source: &str,
) -> Vec<KeyValue> {
    let items = value
        .get("variables")
        .or_else(|| value.get("variable"))
        .and_then(Value::as_array);
    let Some(items) = items else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let key = value_string_lossy(item.get("key"));
        if !is_valid_variable_name(&key) {
            extras.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                format!("{source}[{index}]"),
                "Collection variable with an invalid name was omitted",
            ));
            continue;
        }
        let enabled = !item
            .get("disabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut value = value_string_lossy(item.get("value"));
        if apix_core::domain::is_sensitive_variable_name(&key) {
            if !value.is_empty() {
                extras.push(ImportDiagnostic::new(
                    MappingCategory::UnrecognizedAuth,
                    format!("{source}[{index}]"),
                    format!("Sensitive collection variable '{key}' value was omitted"),
                ));
            }
            value.clear();
        } else if has_forbidden_control(&value) {
            value.clear();
        }
        rows.push(KeyValue {
            key,
            value,
            enabled,
        });
    }
    rows
}

pub(super) fn classify_ignored_resources(
    files: &[ImportInputFile],
    consumed: &BTreeSet<String>,
    extras: &mut Vec<ImportDiagnostic>,
) {
    let mut examples = 0usize;
    let mut environments = 0usize;
    let mut datasets = 0usize;
    let mut scripts = 0usize;
    let mut mocks = 0usize;
    let mut unrecognized = 0usize;
    for file in files {
        if consumed.contains(&file.path) {
            continue;
        }
        let path = file.path.as_str();
        let lower = path.to_ascii_lowercase();
        if lower.contains("/examples/") || path.ends_with(".example.yaml") {
            examples += 1;
        } else if lower.contains("environment") || lower.contains("globals") {
            environments += 1;
        } else if lower.contains("dataset") {
            datasets += 1;
        } else if lower.contains("mock") {
            mocks += 1;
        } else if path.ends_with(".js") || path.ends_with(".mjs") || path.ends_with(".cjs") {
            scripts += 1;
        } else {
            unrecognized += 1;
        }
    }
    for (count, path, label) in [
        (examples, ".resources/**/examples", "example"),
        (
            environments,
            "environment/globals files",
            "environment/globals",
        ),
        (datasets, "dataset files", "dataset"),
        (mocks, "mock resources", "mock"),
        (scripts, "script resources", "script"),
        (unrecognized, "unrecognized resources", "unrecognized"),
    ] {
        if count > 0 {
            extras.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                path,
                format!("{count} {label} file(s) were reported only and not imported"),
            ));
        }
    }
}
