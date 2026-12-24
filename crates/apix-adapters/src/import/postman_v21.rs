//! Postman Collection v2.1 importer: folders, requests, bodies, variables, scripts and auth
//! diagnostics. Scripts are preserved disabled and never executed.

use std::collections::BTreeMap;

use apix_core::domain::{
    has_forbidden_control, import_invalid, import_too_large, import_unsupported,
    is_supported_method, is_valid_media_type, normalize_method, redact_sensitive_data_value,
    sanitize_form_rows, sanitize_graphql_variables_payload, sanitize_import_name,
    sanitize_json_payload, sanitize_raw_payload, sanitize_xml_payload, AppError, BodyKind,
    ImportDiagnostic, ImportFormat, ImportPlanInput, ImportSource, KeyValue, MappingCategory,
    MultipartField, MultipartFieldKind, ParsedImport, ParsedImportItem, RequestDraft, RequestHooks,
};
use serde_json::Value;

use super::postman_v21_support::*;
use super::{
    assemble_report, default_collection_name, finalize_item, parse_json, sanitize_single_name,
    single_text, value_string_lossy, ImportedBody,
};

struct WalkContext {
    items: Vec<ParsedImportItem>,
    extras: Vec<ImportDiagnostic>,
    examples_count: usize,
    item_counter: usize,
    path_counts: BTreeMap<String, usize>,
}

fn parse_body(
    request: &Value,
    source: &str,
    diagnostics: &mut Vec<ImportDiagnostic>,
) -> Result<ImportedBody, AppError> {
    let Some(body) = request.get("body").and_then(Value::as_object) else {
        return Ok((
            BodyKind::None,
            String::new(),
            Vec::new(),
            Vec::new(),
            String::new(),
            None,
        ));
    };
    if body.get("disabled").and_then(Value::as_bool) == Some(true) {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::Partial,
            format!("{source}.body"),
            "Disabled Postman body was not imported",
        ));
        return Ok((
            BodyKind::None,
            String::new(),
            Vec::new(),
            Vec::new(),
            String::new(),
            None,
        ));
    }
    let mode = body.get("mode").and_then(Value::as_str).unwrap_or("");
    match mode {
        "raw" => {
            let raw = value_string_lossy(body.get("raw"));
            if raw.is_empty() {
                return Ok((
                    BodyKind::None,
                    String::new(),
                    Vec::new(),
                    Vec::new(),
                    String::new(),
                    None,
                ));
            }
            let language = body
                .get("options")
                .and_then(|options| options.get("raw"))
                .and_then(|raw| raw.get("language"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            let trimmed = raw.trim_start();
            let json_hint =
                language == "json" || trimmed.starts_with('{') || trimmed.starts_with('[');
            let body_path = format!("{source}.body.raw");
            if json_hint {
                let payload = sanitize_json_payload(&raw, &body_path, diagnostics);
                if payload.parsed_json {
                    return Ok((
                        BodyKind::Json,
                        payload.text,
                        Vec::new(),
                        Vec::new(),
                        String::new(),
                        None,
                    ));
                }
                return Ok((
                    BodyKind::Raw,
                    payload.text,
                    Vec::new(),
                    Vec::new(),
                    String::new(),
                    None,
                ));
            }
            if language == "xml" || trimmed.starts_with('<') {
                let payload = sanitize_xml_payload(&raw, &body_path, diagnostics);
                return Ok((
                    BodyKind::Xml,
                    payload.text,
                    Vec::new(),
                    Vec::new(),
                    String::new(),
                    None,
                ));
            }
            let payload = sanitize_raw_payload(&raw, None, &body_path, diagnostics);
            Ok((
                BodyKind::Raw,
                payload.text,
                Vec::new(),
                Vec::new(),
                String::new(),
                None,
            ))
        }
        "urlencoded" => {
            let mut fields = Vec::new();
            if let Some(items) = body.get("urlencoded").and_then(Value::as_array) {
                for (index, item) in items.iter().enumerate() {
                    let key = value_string_lossy(item.get("key"));
                    if key.is_empty() {
                        continue;
                    }
                    let enabled = !item
                        .get("disabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let mut value = value_string_lossy(item.get("value"));
                    if has_forbidden_control(&value) {
                        value.clear();
                        diagnostics.push(ImportDiagnostic::new(
                            MappingCategory::TargetConstraint,
                            format!("{source}.body.urlencoded[{index}]"),
                            "URL-encoded field contained control characters and was cleared",
                        ));
                    }
                    fields.push(KeyValue {
                        key,
                        value,
                        enabled,
                    });
                }
            }
            sanitize_form_rows(
                &mut fields,
                &format!("{source}.body.urlencoded"),
                diagnostics,
            );
            Ok((
                BodyKind::FormUrlEncoded,
                String::new(),
                fields,
                Vec::new(),
                String::new(),
                None,
            ))
        }
        "formdata" => {
            if body.get("formdata").and_then(Value::as_array).is_none() {
                return Err(import_invalid("Postman formdata body is missing"));
            }
            let items = body
                .get("formdata")
                .and_then(Value::as_array)
                .expect("checked");
            if items.len() > apix_core::domain::limits::MAX_MULTIPART_FIELDS {
                return Err(import_too_large(
                    "Postman formdata exceeds the 32-field limit",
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
                let declared_type = item.get("type").and_then(Value::as_str).unwrap_or("text");
                let src = item.get("src");
                let is_file = declared_type == "file" || src.is_some();
                let content_type = item
                    .get("contentType")
                    .and_then(Value::as_str)
                    .filter(|value| is_valid_media_type(value))
                    .map(str::to_owned);
                if is_file {
                    let file_name = src.and_then(Value::as_str).and_then(sanitize_single_name);
                    diagnostics.push(ImportDiagnostic::new(
                        MappingCategory::Partial,
                        format!("{source}.body.formdata[{index}]"),
                        format!("Form-data file field '{key}' was imported disabled; choose the local file manually"),
                    ));
                    fields.push(MultipartField {
                        key,
                        kind: MultipartFieldKind::File,
                        value: String::new(),
                        file_name,
                        content_type,
                        enabled: false,
                    });
                    let _ = enabled;
                } else {
                    let mut value = value_string_lossy(item.get("value"));
                    if has_forbidden_control(&value) {
                        value.clear();
                        diagnostics.push(ImportDiagnostic::new(
                            MappingCategory::TargetConstraint,
                            format!("{source}.body.formdata[{index}]"),
                            "Form-data text field contained control characters and was cleared",
                        ));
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
            let graphql = body.get("graphql").and_then(Value::as_object);
            let query = graphql
                .map(|graphql| value_string_lossy(graphql.get("query")))
                .unwrap_or_default();
            let variables_raw = graphql
                .and_then(|graphql| graphql.get("variables"))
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
            let operation_name = graphql
                .and_then(|graphql| graphql.get("operationName"))
                .and_then(Value::as_str)
                .filter(|name| !name.trim().is_empty())
                .map(str::to_owned);
            if query.trim().is_empty() {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Partial,
                    format!("{source}.body.graphql"),
                    "GraphQL query is empty",
                ));
            }
            Ok((
                BodyKind::Graphql,
                query,
                Vec::new(),
                Vec::new(),
                variables,
                operation_name,
            ))
        }
        "file" => {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                format!("{source}.body"),
                "Postman file body references a local file and was not imported",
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
                format!("Postman body mode '{other}' is not supported"),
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

fn parse_request_item(
    context: &mut WalkContext,
    item: &Value,
    folder_path: &[String],
    source: &str,
    request_value: &Value,
) {
    let mut diagnostics = Vec::new();
    let request = request_value.as_object().cloned().unwrap_or_else(|| {
        request_value
            .as_str()
            .map(|url| {
                let mut map = serde_json::Map::new();
                map.insert("url".into(), Value::String(url.to_owned()));
                map
            })
            .unwrap_or_default()
    });
    let method = normalize_method(
        request
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or("GET"),
    );
    if !is_supported_method(&method) {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::TargetConstraint,
            format!("{source}.request.method"),
            format!("Method {method} is not supported by APIX"),
        ));
    }
    let request_object = Value::Object(request);
    let url = parse_url(
        &request_object,
        &format!("{source}.request"),
        &mut diagnostics,
    );
    let Some((base_url, query, path_params, preview_url)) = url else {
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Postman request");
        let diagnostic = vec![ImportDiagnostic::new(
            MappingCategory::Unsupported,
            format!("{source}.request"),
            "Postman request could not be parsed",
        )];
        context.items.push(finalize_item(
            format!("item-{}", context.item_counter + 1),
            format!("{source}.request"),
            name,
            None,
            String::new(),
            folder_path.to_vec(),
            diagnostic,
            false,
        ));
        context.item_counter += 1;
        return;
    };
    let headers = parse_headers(
        &request_object,
        &format!("{source}.request"),
        &mut diagnostics,
    );
    let (body_kind, body, form_fields, multipart_fields, graphql_variables, graphql_operation_name) =
        match parse_body(
            &request_object,
            &format!("{source}.request"),
            &mut diagnostics,
        ) {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::TargetConstraint,
                    format!("{source}.request.body"),
                    error.message,
                ));
                (
                    BodyKind::None,
                    String::new(),
                    Vec::new(),
                    Vec::new(),
                    String::new(),
                    None,
                )
            }
        };
    if let Some(auth_type) = auth_type(&request_object) {
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            format!("{source}.request.auth"),
            format!(
                "Postman authentication type '{auth_type}' was not imported; configure Auth manually"
            ),
        ));
    }
    for key in request_object
        .as_object()
        .into_iter()
        .flat_map(|map| map.keys())
    {
        if matches!(
            key.as_str(),
            "method" | "url" | "header" | "body" | "auth" | "description"
        ) {
            continue;
        }
        diagnostics.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            format!("{source}.request.{key}"),
            format!("Postman request field '{key}' is not supported"),
        ));
    }
    let (pre_request_script, post_response_script) =
        event_scripts(item, source, &mut diagnostics).unwrap_or((None, None));
    if let Some(responses) = item.get("response").and_then(Value::as_array) {
        context.examples_count += responses.len();
        if !responses.is_empty() {
            diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                format!("{source}.response"),
                "Postman examples are not imported in this batch",
            ));
        }
    }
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
        path_params,
        multipart_fields,
        body_file_name: None,
        graphql_variables,
        graphql_operation_name,
        variables: Vec::new(),
        hooks: RequestHooks {
            pre_request: pre_request_script,
            post_response: post_response_script,
        },
        timeout_ms: 30_000,
        base_revision: None,
        auth_mode: None,
        auth_ref: None,
        network: None,
    };
    let display_name = item
        .get("name")
        .and_then(Value::as_str)
        .map(|name| sanitize_import_name(name, "Postman Request", 128))
        .unwrap_or_else(|| {
            sanitize_import_name(&format!("{} {}", method, base_url), "Postman Request", 128)
        });
    let uid = item
        .get("uid")
        .and_then(Value::as_str)
        .or_else(|| item.get("id").and_then(Value::as_str))
        .filter(|uid| !uid.trim().is_empty() && !uid.chars().any(char::is_control));
    let key = if let Some(uid) = uid {
        format!("postmanV21:uid:{uid}")
    } else {
        let mut path_parts = folder_path.to_vec();
        path_parts.push(display_name.clone());
        let base_key = path_parts.join("/");
        let count = context.path_counts.entry(base_key.clone()).or_insert(0);
        *count += 1;
        if *count > 1 {
            format!("postmanV21:path:{base_key}#{}", *count)
        } else {
            format!("postmanV21:path:{base_key}")
        }
    };
    let selected = is_supported_method(&method);
    let mut parsed_item = finalize_item(
        format!("item-{}", context.item_counter + 1),
        format!("{source}.request"),
        &display_name,
        Some(draft),
        preview_url,
        folder_path.to_vec(),
        diagnostics,
        selected,
    );
    parsed_item.source = Some(ImportSource::new(ImportFormat::PostmanV21, key));
    context.items.push(parsed_item);
    context.item_counter += 1;
}

fn walk_items(context: &mut WalkContext, items: &[Value], folder_path: &[String], prefix: &str) {
    for (index, item) in items.iter().enumerate() {
        let source = format!("{prefix}.item[{index}]");
        if let Some(children) = item.get("item").and_then(Value::as_array) {
            if let Some(auth_type) = auth_type(item) {
                context.extras.push(ImportDiagnostic::new(
                    MappingCategory::UnrecognizedAuth,
                    format!("{source}.auth"),
                    format!(
                        "Folder authentication type '{auth_type}' was not inherited or imported"
                    ),
                ));
            }
            if item
                .get("event")
                .and_then(Value::as_array)
                .is_some_and(|events| !events.is_empty())
            {
                context.extras.push(ImportDiagnostic::new(
                    MappingCategory::LostScript,
                    format!("{source}.event"),
                    "Folder-level scripts were not preserved or executed",
                ));
            }
            if item.get("variable").is_some() {
                context.extras.push(ImportDiagnostic::new(
                    MappingCategory::TargetConstraint,
                    format!("{source}.variable"),
                    "Folder variables are not represented in APIX collections",
                ));
            }
            let folder_name = item
                .get("name")
                .and_then(Value::as_str)
                .map(|name| sanitize_import_name(name, "Folder", 128))
                .unwrap_or_else(|| format!("Folder {}", index + 1));
            let mut next_path = folder_path.to_vec();
            if next_path.len() < apix_core::domain::limits::MAX_FOLDER_DEPTH {
                next_path.push(folder_name);
            } else {
                context.extras.push(ImportDiagnostic::new(
                    MappingCategory::TargetConstraint,
                    format!("{source}.item"),
                    "Folder nesting exceeded the APIX limit and was flattened",
                ));
            }
            for key in item.as_object().into_iter().flat_map(|map| map.keys()) {
                if !matches!(
                    key.as_str(),
                    "item" | "name" | "auth" | "event" | "variable" | "description" | "id" | "uid"
                ) {
                    context.extras.push(ImportDiagnostic::new(
                        MappingCategory::Unsupported,
                        format!("{source}.{key}"),
                        format!("Postman folder field '{key}' is not supported"),
                    ));
                }
            }
            walk_items(context, children, &next_path, &source);
        } else if let Some(request) = item.get("request") {
            parse_request_item(context, item, folder_path, &source, request);
            for key in item.as_object().into_iter().flat_map(|map| map.keys()) {
                if !matches!(
                    key.as_str(),
                    "name" | "request" | "event" | "response" | "description" | "id" | "uid"
                ) {
                    context.extras.push(ImportDiagnostic::new(
                        MappingCategory::Unsupported,
                        format!("{source}.{key}"),
                        format!("Postman item field '{key}' is not supported"),
                    ));
                }
            }
        } else if item.get("name").is_some() || item.get("item").is_some() {
            context.extras.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                source,
                "Postman item is neither a folder nor a request",
            ));
        }
    }
}

pub(super) fn parse(input: &ImportPlanInput) -> Result<ParsedImport, AppError> {
    let (raw, source_name) = single_text(input)?;
    let root = parse_json(&raw)?;
    let info = root
        .get("info")
        .and_then(Value::as_object)
        .ok_or_else(|| import_invalid("Postman collection is missing info"))?;
    let schema = info.get("schema").and_then(Value::as_str).unwrap_or("");
    if !schema.contains("v2.1") {
        return Err(import_unsupported(
            "Only Postman Collection v2.1 is supported",
        ));
    }
    let items_value = root
        .get("item")
        .and_then(Value::as_array)
        .ok_or_else(|| import_invalid("Postman collection item list is missing"))?;
    let mut context = WalkContext {
        items: Vec::new(),
        extras: Vec::new(),
        examples_count: 0,
        item_counter: 0,
        path_counts: BTreeMap::new(),
    };
    let collection_variables = parse_collection_variables(&root, &mut context.extras);
    if let Some(auth_type) = auth_type(&root) {
        context.extras.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            "auth",
            format!("Collection authentication type '{auth_type}' was not inherited or imported"),
        ));
    }
    if root
        .get("event")
        .and_then(Value::as_array)
        .is_some_and(|events| !events.is_empty())
    {
        context.extras.push(ImportDiagnostic::new(
            MappingCategory::LostScript,
            "event",
            "Collection-level scripts were not preserved or executed",
        ));
    }
    for key in root.as_object().into_iter().flat_map(|map| map.keys()) {
        if !matches!(
            key.as_str(),
            "info" | "item" | "variable" | "event" | "auth" | "protocolProfileBehavior"
        ) {
            context.extras.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                key.as_str(),
                format!("Postman collection field '{key}' is not supported"),
            ));
        }
    }
    walk_items(&mut context, items_value, &[], "collection");
    if context.examples_count > 0 {
        context.extras.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            "item[*].response",
            format!(
                "{} Postman example response item(s) were not imported in this batch",
                context.examples_count
            ),
        ));
    }
    let info_name = info.get("name").and_then(Value::as_str).unwrap_or("");
    let collection_name = if !info_name.trim().is_empty() {
        sanitize_import_name(info_name, "Postman Collection", 128)
    } else {
        default_collection_name(input.display_name.as_deref(), "Postman Collection")
    };
    let report = assemble_report(&context.items, context.extras);
    Ok(ParsedImport {
        format: ImportFormat::PostmanV21,
        version: "2.1".into(),
        source_name,
        collection_name,
        items: context.items,
        collection_variables,
        variables_to_confirm: Vec::new(),
        report,
    })
}
