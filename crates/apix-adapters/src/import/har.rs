//! HAR 1.2 request importer. Response, cookie, TLS, timing and session data are reported only.

use apix_core::domain::{
    import_invalid, import_too_large, import_unsupported, is_supported_method, normalize_method,
    parse_form_pairs, project_template_url_with_query, redact_import_url,
    redact_sensitive_data_value, sanitize_form_rows, sanitize_import_name, sanitize_json_payload,
    sanitize_raw_payload, sanitize_sensitive_row_value, sanitize_xml_payload, stable_hash_hex,
    AppError, BodyKind, ImportDiagnostic, ImportFormat, ImportPlanInput, ImportSource, KeyValue,
    MappingCategory, MultipartField, MultipartFieldKind, ParsedImport, RequestDraft, RequestHooks,
};
use serde_json::Value;

use super::{
    assemble_report, default_collection_name, finalize_item, normalize_query_with_diagnostics,
    parse_json, push_header, sanitize_single_name, single_text, value_string_lossy,
};

fn parse_query_string(request: &Value) -> Vec<KeyValue> {
    request
        .get("queryString")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let key = value_string_lossy(item.get("name"));
                    let value = value_string_lossy(item.get("value"));
                    if key.is_empty() && value.is_empty() {
                        None
                    } else {
                        Some(KeyValue::enabled(key, value))
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_headers(request: &Value, diagnostics: &mut Vec<ImportDiagnostic>) -> Vec<KeyValue> {
    let mut headers = Vec::new();
    if let Some(items) = request.get("headers").and_then(Value::as_array) {
        for (index, item) in items.iter().enumerate() {
            let key = value_string_lossy(item.get("name"));
            let value = value_string_lossy(item.get("value"));
            push_header(
                &mut headers,
                diagnostics,
                &format!("headers[{index}]"),
                &key,
                &value,
                true,
            );
        }
    }
    headers
}

fn multipart_from_params(
    params: &[Value],
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> Vec<MultipartField> {
    let mut fields = Vec::new();
    for (index, param) in params.iter().enumerate() {
        let key = value_string_lossy(param.get("name"));
        if key.trim().is_empty() {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::TargetConstraint,
                format!("postData.params[{index}]"),
                "Multipart param without a name was omitted",
            ));
            continue;
        }
        let content_type = param
            .get("contentType")
            .and_then(Value::as_str)
            .filter(|value| apix_core::domain::is_valid_media_type(value))
            .map(str::to_owned);
        let file_name = param.get("fileName").and_then(Value::as_str);
        if let Some(file_name) = file_name {
            let sanitized = sanitize_single_name(file_name);
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Partial,
                format!("postData.params[{index}]"),
                format!("Multipart file field '{key}' was imported disabled; choose the local file manually"),
            ));
            fields.push(MultipartField {
                key: key.clone(),
                kind: MultipartFieldKind::File,
                value: String::new(),
                file_name: sanitized,
                content_type,
                enabled: false,
            });
            continue;
        }
        let mut value = value_string_lossy(param.get("value"));
        sanitize_sensitive_row_value(
            &key,
            &mut value,
            &format!("postData.params[{index}]"),
            diagnostics,
        );
        fields.push(MultipartField {
            key,
            kind: MultipartFieldKind::Text,
            value,
            file_name: None,
            content_type: None,
            enabled: true,
        });
    }
    fields
}

fn build_post_body(
    request: &Value,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> (BodyKind, String, Vec<KeyValue>, Vec<MultipartField>) {
    let Some(post_data) = request.get("postData").and_then(Value::as_object) else {
        return (BodyKind::None, String::new(), Vec::new(), Vec::new());
    };
    let mime = post_data
        .get("mimeType")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_ascii_lowercase();
    let text = post_data.get("text").and_then(Value::as_str);
    let params = post_data
        .get("params")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    if let Some(text) = text.filter(|text| !text.is_empty()) {
        if !params.is_empty() {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Partial,
                "postData.params",
                "postData.params were not appended because postData.text is present",
            ));
        }
        if mime.contains("json") {
            let payload = sanitize_json_payload(text, "postData.text", diagnostics);
            if payload.parsed_json {
                return (BodyKind::Json, payload.text, Vec::new(), Vec::new());
            }
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Partial,
                "postData.text",
                "JSON postData.text is not valid JSON; imported as sanitized raw text",
            ));
            return (BodyKind::Raw, payload.text, Vec::new(), Vec::new());
        }
        if mime.contains("x-www-form-urlencoded") {
            let mut rows = parse_form_pairs(text);
            sanitize_form_rows(&mut rows, "postData.text", diagnostics);
            return (BodyKind::FormUrlEncoded, String::new(), rows, Vec::new());
        }
        if mime.contains("xml") {
            let payload = sanitize_xml_payload(text, "postData.text", diagnostics);
            return (BodyKind::Xml, payload.text, Vec::new(), Vec::new());
        }
        if mime.contains("multipart") {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Partial,
                "postData.text",
                "Raw multipart postData.text was imported as raw text",
            ));
        }
        let payload = sanitize_raw_payload(
            text,
            if mime.is_empty() {
                None
            } else {
                Some(mime.as_str())
            },
            "postData.text",
            diagnostics,
        );
        return (BodyKind::Raw, payload.text, Vec::new(), Vec::new());
    }
    if params.is_empty() {
        return (BodyKind::None, String::new(), Vec::new(), Vec::new());
    }
    if mime.contains("multipart") {
        let fields = multipart_from_params(&params, diagnostics);
        return (BodyKind::FormData, String::new(), Vec::new(), fields);
    }
    if mime.contains("json") {
        let mut map = serde_json::Map::new();
        let mut redacted = false;
        for param in &params {
            let key = value_string_lossy(param.get("name"));
            let mut value = value_string_lossy(param.get("value"));
            if redact_sensitive_data_value(&key, &mut value) {
                redacted = true;
            }
            map.insert(key, Value::String(value));
        }
        if redacted {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::UnrecognizedAuth,
                "postData.params",
                "Sensitive JSON body field was redacted before import",
            ));
        }
        let body = serde_json::to_string(&Value::Object(map)).unwrap_or_else(|_| "{}".into());
        return (BodyKind::Json, body, Vec::new(), Vec::new());
    }
    let mut rows: Vec<KeyValue> = params
        .iter()
        .map(|param| {
            KeyValue::enabled(
                value_string_lossy(param.get("name")),
                value_string_lossy(param.get("value")),
            )
        })
        .filter(|row| !row.key.is_empty() || !row.value.is_empty())
        .collect();
    sanitize_form_rows(&mut rows, "postData.params", diagnostics);
    (BodyKind::FormUrlEncoded, String::new(), rows, Vec::new())
}

fn request_name(entry: &Value, method: &str, raw_url: &str) -> String {
    let comment = entry
        .get("comment")
        .and_then(Value::as_str)
        .filter(|text| !text.trim().is_empty());
    if let Some(comment) = comment {
        return sanitize_import_name(comment, "HAR Request", 128);
    }
    let without_query = raw_url.split(['?', '#']).next().unwrap_or(raw_url);
    let path = if let Some(index) = without_query.find("://") {
        let rest = &without_query[index + 3..];
        rest.find('/').map(|slash| &rest[slash..]).unwrap_or("/")
    } else {
        without_query
    };
    sanitize_import_name(&format!("{method} {path}"), "HAR Request", 128)
}

pub(super) fn parse(input: &ImportPlanInput) -> Result<ParsedImport, AppError> {
    let (raw, source_name) = single_text(input)?;
    let root = parse_json(&raw)?;
    let log = root
        .get("log")
        .and_then(Value::as_object)
        .ok_or_else(|| import_invalid("HAR document must contain a log object"))?;
    let version = log
        .get("version")
        .map(|value| value_string_lossy(Some(value)))
        .unwrap_or_default();
    if version != "1.2" {
        return Err(import_unsupported("Only HAR 1.2 documents are supported"));
    }
    let entries = log
        .get("entries")
        .and_then(Value::as_array)
        .ok_or_else(|| import_invalid("HAR log.entries must be a list"))?;
    if entries.len() > apix_core::domain::import_limits::MAX_IMPORT_ITEMS {
        return Err(import_too_large("HAR entries exceed the 10000-item limit"));
    }
    let mut items = Vec::with_capacity(entries.len());
    let mut ignored_blocks = 0usize;
    let mut request_cookies = 0usize;
    for (index, entry) in entries.iter().enumerate() {
        let item_id = format!("item-{}", index + 1);
        let source_path = format!("log.entries[{index}].request");
        let request = entry.get("request").and_then(Value::as_object);
        if request.is_none() {
            let diagnostics = vec![ImportDiagnostic::new(
                MappingCategory::Unsupported,
                format!("log.entries[{index}]"),
                "HAR entry has no request object",
            )];
            items.push(finalize_item(
                item_id,
                format!("log.entries[{index}]"),
                &format!("HAR entry {}", index + 1),
                None,
                String::new(),
                Vec::new(),
                diagnostics,
                false,
            ));
            continue;
        }
        let request = entry.get("request").expect("checked above");
        let mut diagnostics = Vec::new();
        if entry.get("response").is_some() || entry.get("timings").is_some() {
            ignored_blocks += 1;
        }
        if request
            .get("cookies")
            .and_then(Value::as_array)
            .is_some_and(|cookies| !cookies.is_empty())
        {
            request_cookies += 1;
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::UnrecognizedAuth,
                "request.cookies",
                "HAR request cookies were omitted; configure Cookie or authentication manually",
            ));
        }
        let method = normalize_method(
            request
                .get("method")
                .and_then(Value::as_str)
                .unwrap_or("GET"),
        );
        let raw_url = request.get("url").and_then(Value::as_str).unwrap_or("");
        if raw_url.trim().is_empty() {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                source_path.clone(),
                "HAR request has no URL",
            ));
            items.push(finalize_item(
                item_id,
                source_path,
                &format!("HAR entry {}", index + 1),
                None,
                String::new(),
                Vec::new(),
                diagnostics,
                false,
            ));
            continue;
        }
        if !is_supported_method(&method) {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::TargetConstraint,
                "request.method",
                format!("Method {method} is not supported by APIX"),
            ));
        }
        let query_defs = parse_query_string(request);
        let (base_url, query, _preview) = match normalize_query_with_diagnostics(
            raw_url,
            &query_defs,
            "request.url",
            &mut diagnostics,
        ) {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Unsupported,
                    source_path.clone(),
                    error.message,
                ));
                items.push(finalize_item(
                    item_id,
                    source_path,
                    &format!("HAR entry {}", index + 1),
                    None,
                    String::new(),
                    Vec::new(),
                    diagnostics,
                    false,
                ));
                continue;
            }
        };
        let headers = parse_headers(request, &mut diagnostics);
        let (body_kind, body, form_fields, multipart_fields) =
            build_post_body(request, &mut diagnostics);
        let draft = RequestDraft {
            id: None,
            name: None,
            method: method.clone(),
            url: base_url.clone(),
            query: query.clone(),
            headers,
            body_kind,
            body,
            form_fields,
            path_params: Vec::new(),
            multipart_fields,
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
            variables: Vec::new(),
            hooks: RequestHooks::default(),
            timeout_ms: 30_000,
            base_revision: None,
            auth_mode: None,
            auth_ref: None,
            network: None,
        };
        let preview_url =
            redact_import_url(&project_template_url_with_query(&draft.url, &draft.query));
        let name = request_name(entry, &method, raw_url);
        let source_url = project_template_url_with_query(&base_url, &query);
        let key = format!(
            "har:{}:{}:{}",
            index + 1,
            method,
            stable_hash_hex(&[source_name.as_str(), source_url.as_str()])
        );
        let selected = is_supported_method(&method);
        let mut item = finalize_item(
            item_id,
            source_path,
            &name,
            Some(draft),
            preview_url,
            Vec::new(),
            diagnostics,
            selected,
        );
        item.source = Some(ImportSource::new(ImportFormat::Har, key));
        items.push(item);
        let _ = request_cookies;
    }
    let mut extra = Vec::new();
    if ignored_blocks > 0 {
        extra.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            "log.entries",
            format!(
                "Response, timing, TLS and cache data from {ignored_blocks} HAR entries were ignored"
            ),
        ));
    }
    if request_cookies > 0 {
        extra.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            "log.entries[*].request.cookies",
            format!("Cookies from {request_cookies} HAR entries were not persisted"),
        ));
    }
    if log.get("pages").is_some() || log.get("creator").is_some() || log.get("browser").is_some() {
        extra.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            "log",
            "HAR pages, creator and browser metadata were not imported",
        ));
    }
    let report = assemble_report(&items, extra);
    let collection_name = default_collection_name(input.display_name.as_deref(), "HAR Import");
    Ok(ParsedImport {
        format: ImportFormat::Har,
        version,
        source_name,
        collection_name,
        items,
        collection_variables: Vec::new(),
        variables_to_confirm: Vec::new(),
        report,
    })
}
