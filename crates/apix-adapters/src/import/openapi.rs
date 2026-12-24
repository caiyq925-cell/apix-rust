//! OpenAPI 3.0 / 3.1 local-file importer. Only internal `#/...` references are resolved.

use std::collections::BTreeSet;

use apix_core::domain::{
    has_forbidden_control, import_invalid, import_too_large, import_unsupported,
    is_sensitive_variable_name, is_supported_method, is_variable_placeholder, normalize_method,
    project_template_url_with_query, redact_import_url, redact_sensitive_data_value,
    sanitize_form_rows, sanitize_import_name, sanitize_json_payload, sanitize_raw_payload,
    sanitize_server_url, sanitize_xml_payload, AppError, BodyKind, ImportDiagnostic, ImportFormat,
    ImportPlanInput, ImportSource, ImportVariableToConfirm, KeyValue, MappingCategory,
    MultipartField, MultipartFieldKind, ParsedImport, RequestDraft, RequestHooks,
};
use serde_json::{Map, Value};

use super::openapi_support::*;
use super::{
    assemble_report, default_collection_name, finalize_item, parse_json, parse_yaml_strict,
    single_text,
};

const HTTP_METHODS: [&str; 7] = ["get", "post", "put", "delete", "patch", "head", "options"];

fn schema_placeholder_json(schema: &Value) -> Value {
    match schema.get("type") {
        Some(Value::String(kind)) => match kind.as_str() {
            "object" => Value::Object(Map::new()),
            "array" => Value::Array(Vec::new()),
            "string" => Value::String(String::new()),
            "integer" => Value::from(0),
            "number" => Value::from(0.0),
            "boolean" => Value::Bool(false),
            "null" => Value::Null,
            _ => Value::Object(Map::new()),
        },
        Some(Value::Array(types)) => {
            let first = types.iter().find_map(Value::as_str).unwrap_or("object");
            match first {
                "array" => Value::Array(Vec::new()),
                "string" => Value::String(String::new()),
                "integer" => Value::from(0),
                "number" => Value::from(0.0),
                "boolean" => Value::Bool(false),
                "null" => Value::Null,
                _ => Value::Object(Map::new()),
            }
        }
        _ => Value::Object(Map::new()),
    }
}

fn example_to_json_text(example: &Value) -> String {
    if let Value::String(text) = example {
        if serde_json::from_str::<Value>(text).is_ok() {
            return text.clone();
        }
    }
    serde_json::to_string(example).unwrap_or_else(|_| "null".into())
}

fn schema_properties(schema: &Value) -> Vec<(String, Value)> {
    schema
        .get("properties")
        .and_then(Value::as_object)
        .map(|properties| {
            properties
                .iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        })
        .unwrap_or_default()
}

fn map_body(
    context: &mut OpenApiContext,
    document: &Value,
    request_body: &Value,
    source: &str,
) -> Result<(), AppError> {
    let resolved = resolve_ref_chain(document, request_body)?;
    let Some(content) = resolved.get("content").and_then(Value::as_object) else {
        return Ok(());
    };
    let mut types: Vec<&String> = content.keys().collect();
    types.sort();
    let preferred = types
        .iter()
        .find(|media| media.as_str() == "application/json")
        .or_else(|| types.iter().find(|media| media.contains("+json")))
        .or_else(|| {
            types
                .iter()
                .find(|media| media.as_str() == "application/x-www-form-urlencoded")
        })
        .or_else(|| {
            types
                .iter()
                .find(|media| media.as_str() == "multipart/form-data")
        })
        .or_else(|| types.iter().find(|media| media.starts_with("text/")))
        .or_else(|| types.iter().find(|media| media.contains("xml")))
        .or_else(|| types.first())
        .copied();
    let Some(media_type) = preferred else {
        return Ok(());
    };
    if types.len() > 1 {
        context.diagnostics.push(ImportDiagnostic::new(
            MappingCategory::Partial,
            format!("{source}.content"),
            format!(
                "{} request body media types were found; only '{media_type}' was mapped",
                types.len()
            ),
        ));
    }
    let media = &content[media_type];
    let example = example_value(media, document);
    let schema = match media.get("schema") {
        Some(node) => resolve_ref_chain(document, node)?,
        None => Value::Object(Map::new()),
    };
    if complex_schema(&schema) {
        context.diagnostics.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            format!("{source}.schema"),
            "Request body uses a complex oneOf/anyOf/allOf schema",
        ));
    }
    let lower = media_type.to_ascii_lowercase();
    let draft_body;
    let body_kind;
    let mut form_fields = Vec::new();
    let mut multipart_fields = Vec::new();
    let mut extra_header: Option<String> = None;
    if lower == "application/json" || lower.contains("+json") {
        if let Some(example) = &example {
            let text = example_to_json_text(example);
            draft_body = sanitize_json_payload(
                &text,
                &format!("{source}.example"),
                &mut context.diagnostics,
            )
            .text;
            body_kind = BodyKind::Json;
        } else if !schema.is_null() && !schema.as_object().is_some_and(Map::is_empty) {
            let placeholder = schema_placeholder_json(&schema);
            draft_body = serde_json::to_string(&placeholder).unwrap_or_else(|_| "{}".into());
            body_kind = BodyKind::Json;
            context.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Partial,
                source,
                "Request body has no example; an empty schema placeholder was generated",
            ));
        } else {
            return Ok(());
        }
    } else if lower == "application/x-www-form-urlencoded" {
        if let Some(Value::Object(map)) = &example {
            for (key, value) in map {
                let value = scalar_to_string(value).unwrap_or_else(|| value.to_string());
                form_fields.push(KeyValue::enabled(key.clone(), value));
            }
        } else {
            for (key, property) in schema_properties(&schema) {
                let value = schema_example(&property)
                    .and_then(|value| scalar_to_string(&value))
                    .unwrap_or_default();
                form_fields.push(KeyValue::enabled(key, value));
            }
            context.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Partial,
                source,
                "URL-encoded body was generated from schema placeholders",
            ));
        }
        sanitize_form_rows(
            &mut form_fields,
            &format!("{source}.fields"),
            &mut context.diagnostics,
        );
        draft_body = String::new();
        body_kind = BodyKind::FormUrlEncoded;
    } else if lower == "multipart/form-data" {
        let properties = if let Some(Value::Object(map)) = &example {
            map.iter()
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect()
        } else {
            schema_properties(&schema)
        };
        for (key, value) in properties {
            let schema_value = schema_properties(&schema)
                .into_iter()
                .find(|(name, _)| name == &key)
                .map(|(_, value)| value);
            let is_binary = schema_value.as_ref().is_some_and(|value| {
                value.get("format").and_then(Value::as_str) == Some("binary")
                    || value.get("contentMediaType").is_some()
            });
            if is_binary {
                context.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Partial,
                    format!("{source}.multipart.{key}"),
                    format!("Multipart file field '{key}' requires manual file selection"),
                ));
                multipart_fields.push(MultipartField {
                    key,
                    kind: MultipartFieldKind::File,
                    value: String::new(),
                    file_name: None,
                    content_type: None,
                    enabled: false,
                });
            } else {
                let mut value = scalar_to_string(&value).unwrap_or_else(|| value.to_string());
                if redact_sensitive_data_value(&key, &mut value) {
                    context.diagnostics.push(ImportDiagnostic::new(
                        MappingCategory::UnrecognizedAuth,
                        format!("{source}.multipart.{key}"),
                        format!("Sensitive multipart field '{key}' was redacted"),
                    ));
                }
                multipart_fields.push(MultipartField {
                    key,
                    kind: MultipartFieldKind::Text,
                    value,
                    file_name: None,
                    content_type: None,
                    enabled: true,
                });
            }
        }
        if example.is_none() {
            context.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Partial,
                source,
                "Multipart body was generated from schema placeholders",
            ));
        }
        if multipart_fields.len() > apix_core::domain::limits::MAX_MULTIPART_FIELDS {
            return Err(import_too_large(
                "Multipart request body exceeds the 32-field limit",
            ));
        }
        draft_body = String::new();
        body_kind = BodyKind::FormData;
    } else if lower.contains("xml") || lower.starts_with("text/") {
        let is_xml = lower.contains("xml");
        let text = if let Some(example) = &example {
            scalar_to_string(example).unwrap_or_else(|| example.to_string())
        } else {
            context.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Partial,
                source,
                "Text/XML body has no example; an empty placeholder was generated",
            ));
            String::new()
        };
        let example_path = format!("{source}.example");
        draft_body = if is_xml {
            sanitize_xml_payload(&text, &example_path, &mut context.diagnostics).text
        } else {
            sanitize_raw_payload(
                &text,
                Some(media_type),
                &example_path,
                &mut context.diagnostics,
            )
            .text
        };
        body_kind = if is_xml { BodyKind::Xml } else { BodyKind::Raw };
        if apix_core::domain::is_valid_media_type(media_type) {
            extra_header = Some(media_type.clone());
        }
    } else {
        let text = if let Some(example) = &example {
            scalar_to_string(example).unwrap_or_else(|| example_to_json_text(example))
        } else {
            context.diagnostics.push(ImportDiagnostic::new(
                MappingCategory::Partial,
                source,
                "Unsupported request body media type; an empty placeholder was generated",
            ));
            String::new()
        };
        draft_body = sanitize_raw_payload(
            &text,
            Some(media_type),
            &format!("{source}.example"),
            &mut context.diagnostics,
        )
        .text;
        body_kind = BodyKind::Raw;
        context.diagnostics.push(ImportDiagnostic::new(
            MappingCategory::TargetConstraint,
            source,
            format!("Media type '{media_type}' is approximated as raw body text"),
        ));
    }
    context.body_kind = body_kind;
    context.body = draft_body;
    context.form_fields = form_fields;
    context.multipart_fields = multipart_fields;
    if let Some(media_type) = extra_header {
        if !context
            .headers
            .iter()
            .any(|row| row.key.eq_ignore_ascii_case("content-type"))
        {
            context
                .headers
                .push(KeyValue::enabled("Content-Type", media_type));
        }
    }
    Ok(())
}

pub(super) fn parse(input: &ImportPlanInput) -> Result<ParsedImport, AppError> {
    let (raw, source_name) = single_text(input)?;
    let trimmed = raw.trim_start_matches('\u{feff}').trim_start();
    let document = if trimmed.starts_with('{') {
        parse_json(trimmed)?
    } else {
        parse_yaml_strict(trimmed)?
    };
    let openapi = document
        .get("openapi")
        .and_then(Value::as_str)
        .ok_or_else(|| import_unsupported("Document is not an OpenAPI 3.x definition"))?;
    if !openapi.starts_with("3.0.") && !openapi.starts_with("3.1.") {
        return Err(import_unsupported("Only OpenAPI 3.0 and 3.1 are supported"));
    }
    scan_external_refs(&document, "$")?;
    let info = document.get("info").and_then(Value::as_object);
    let title = info
        .and_then(|info| info.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let collection_name = if !title.trim().is_empty() {
        sanitize_import_name(title, "OpenAPI Collection", 128)
    } else {
        default_collection_name(input.display_name.as_deref(), "OpenAPI Collection")
    };
    let mut extras = Vec::new();
    let mut collection_variables = Vec::new();
    let mut variables_to_confirm = Vec::new();
    let server_url = resolve_server_url(&document, &mut extras);
    collection_variables.push(KeyValue::enabled("baseUrl", server_url.clone()));
    variables_to_confirm.push(ImportVariableToConfirm {
        key: "baseUrl".into(),
        suggested_value: server_url,
        source_path: "servers[0].url".into(),
    });
    let paths = document
        .get("paths")
        .and_then(Value::as_object)
        .ok_or_else(|| import_invalid("OpenAPI document has no paths object"))?;
    if document.get("webhooks").is_some() {
        extras.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            "webhooks",
            "OpenAPI 3.1 webhooks were reported only and not imported",
        ));
    }
    if document
        .get("components")
        .and_then(|components| components.get("schemas"))
        .is_some()
    {
        extras.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            "components.schemas",
            "OpenAPI component schemas were reported only and not imported as assets",
        ));
    }
    let response_operations = paths
        .values()
        .filter_map(Value::as_object)
        .flat_map(|item| item.values())
        .filter_map(Value::as_object)
        .filter(|operation| operation.get("responses").is_some())
        .count();
    if response_operations > 0 {
        extras.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            "paths[*].responses",
            format!(
                "Responses from {response_operations} OpenAPI operations were reported only and not imported"
            ),
        ));
    }
    if let Some(components) = document.get("components").and_then(Value::as_object) {
        for key in ["callbacks", "links", "webhooks"] {
            if components.get(key).is_some() {
                extras.push(ImportDiagnostic::new(
                    MappingCategory::Unsupported,
                    format!("components.{key}"),
                    format!("OpenAPI components.{key} were reported only and not imported"),
                ));
            }
        }
        if let Some(schemes) = components.get("securitySchemes").and_then(Value::as_object) {
            for (name, scheme) in schemes {
                let scheme_type = scheme
                    .get("type")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown");
                extras.push(ImportDiagnostic::new(
                    MappingCategory::UnrecognizedAuth,
                    format!("components.securitySchemes.{name}"),
                    format!("Security scheme '{name}' (type {scheme_type}) was not converted; configure Auth manually"),
                ));
            }
        }
    }
    if document
        .get("security")
        .and_then(Value::as_array)
        .is_some_and(|items| !items.is_empty())
    {
        extras.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            "security",
            "Global OpenAPI security requirements were reported only; configure Auth manually",
        ));
    }
    let mut items = Vec::new();
    let mut item_counter = 0usize;
    let mut sorted_paths: Vec<(&String, &Value)> = paths.iter().collect();
    sorted_paths.sort_by(|left, right| left.0.cmp(right.0));
    for (path, path_item_raw) in sorted_paths {
        if !path.starts_with('/') {
            extras.push(ImportDiagnostic::new(
                MappingCategory::Unsupported,
                format!("paths.{path}"),
                "OpenAPI path without a leading '/' was skipped",
            ));
            continue;
        }
        let path_item = resolve_ref_chain(&document, path_item_raw)?;
        let Some(path_object) = path_item.as_object() else {
            continue;
        };
        let path_params = path_object
            .get("parameters")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        for (method_key, operation) in path_object {
            if !HTTP_METHODS.contains(&method_key.as_str()) {
                if method_key == "trace" {
                    extras.push(ImportDiagnostic::new(
                        MappingCategory::Unsupported,
                        format!("paths[{path}].trace"),
                        "TRACE operation is not supported by APIX",
                    ));
                }
                continue;
            }
            let Some(operation_object) = operation.as_object() else {
                continue;
            };
            let method = normalize_method(method_key);
            let source = format!("paths[\"{path}\"].{method_key}");
            let mut context = OpenApiContext {
                headers: Vec::new(),
                query: Vec::new(),
                path_params: Vec::new(),
                variables: Vec::new(),
                confirmations: Vec::new(),
                diagnostics: Vec::new(),
                used_variables: BTreeSet::from(["baseUrl".to_owned()]),
                body_kind: BodyKind::None,
                body: String::new(),
                form_fields: Vec::new(),
                multipart_fields: Vec::new(),
                graphql_variables: String::new(),
                graphql_operation_name: None,
            };
            let op_params = operation_object
                .get("parameters")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let mut all_params: Vec<Value> = path_params.clone();
            for param in op_params {
                let resolved = resolve_ref_chain(&document, &param)?;
                let name = resolved.get("name").and_then(Value::as_str).unwrap_or("");
                let location = resolved.get("in").and_then(Value::as_str).unwrap_or("");
                if let Some(position) = all_params.iter().position(|existing| {
                    let existing_resolved =
                        resolve_ref_chain(&document, existing).unwrap_or_else(|_| existing.clone());
                    existing_resolved.get("name").and_then(Value::as_str) == Some(name)
                        && existing_resolved.get("in").and_then(Value::as_str) == Some(location)
                }) {
                    all_params[position] = resolved;
                } else {
                    all_params.push(resolved);
                }
            }
            for (param_index, param) in all_params.iter().enumerate() {
                add_parameter(
                    &mut context,
                    &document,
                    param,
                    &format!("{source}.parameters[{param_index}]"),
                )?;
            }
            if let Some(body) = operation_object.get("requestBody") {
                map_body(
                    &mut context,
                    &document,
                    body,
                    &format!("{source}.requestBody"),
                )?;
            }
            if operation_object.get("callbacks").is_some() {
                context.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::Unsupported,
                    format!("{source}.callbacks"),
                    "OpenAPI callbacks were reported only and not imported",
                ));
            }
            if operation_object
                .get("security")
                .and_then(Value::as_array)
                .is_some_and(|items| !items.is_empty())
            {
                context.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::UnrecognizedAuth,
                    format!("{source}.security"),
                    "Operation security requirements were reported only; configure Auth manually",
                ));
            }
            let url = format!("{{{{baseUrl}}}}{path}");
            let mut path_params = context.path_params.clone();
            for placeholder in path_placeholders(&url) {
                if path_params
                    .iter()
                    .any(|row| row.key == placeholder && row.enabled)
                {
                    continue;
                }
                let key = context.add_confirmation(&format!("p_{placeholder}"), "", &source);
                context.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::VariableToConfirm,
                    format!("{source}.pathParams"),
                    format!("Path placeholder '{placeholder}' has no parameter definition; confirm variable '{key}'"),
                ));
                path_params.push(KeyValue::enabled(placeholder, format!("{{{{{key}}}}}")));
            }
            let name_source = operation_object
                .get("summary")
                .and_then(Value::as_str)
                .filter(|text| !text.trim().is_empty())
                .or_else(|| {
                    operation_object
                        .get("operationId")
                        .and_then(Value::as_str)
                        .filter(|text| !text.trim().is_empty())
                })
                .map(str::to_owned)
                .unwrap_or_else(|| format!("{method} {path}"));
            let name = sanitize_import_name(&name_source, "OpenAPI Request", 128);
            let draft = RequestDraft {
                id: None,
                name: None,
                method: method.clone(),
                url: url.clone(),
                query: context.query.clone(),
                headers: context.headers.clone(),
                body_kind: context.body_kind,
                body: context.body.clone(),
                form_fields: context.form_fields.clone(),
                path_params,
                multipart_fields: context.multipart_fields.clone(),
                body_file_name: None,
                graphql_variables: context.graphql_variables.clone(),
                graphql_operation_name: context.graphql_operation_name.clone(),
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
            item_counter += 1;
            let selected = is_supported_method(&method);
            let mut item = finalize_item(
                format!("item-{item_counter}"),
                source.clone(),
                &name,
                Some(draft),
                preview_url,
                Vec::new(),
                context.diagnostics.clone(),
                selected,
            );
            for confirmation in &context.confirmations {
                if !variables_to_confirm
                    .iter()
                    .any(|row| row.key == confirmation.key)
                {
                    collection_variables.push(KeyValue::enabled(
                        confirmation.key.clone(),
                        confirmation.suggested_value.clone(),
                    ));
                    variables_to_confirm.push(confirmation.clone());
                }
            }
            for variable in &context.variables {
                if !collection_variables
                    .iter()
                    .any(|row| row.key == variable.key)
                {
                    collection_variables.push(variable.clone());
                }
            }
            item.source = Some(ImportSource::new(
                ImportFormat::Openapi,
                format!("openapi:{method} {path}"),
            ));
            items.push(item);
        }
    }
    let report = assemble_report(&items, extras);
    Ok(ParsedImport {
        format: ImportFormat::Openapi,
        version: openapi.to_owned(),
        source_name,
        collection_name,
        items,
        collection_variables,
        variables_to_confirm,
        report,
    })
}

fn resolve_server_url(document: &Value, extras: &mut Vec<ImportDiagnostic>) -> String {
    let servers = document.get("servers").and_then(Value::as_array);
    let Some(first) = servers.and_then(|servers| servers.first()) else {
        extras.push(ImportDiagnostic::new(
            MappingCategory::TargetConstraint,
            "servers",
            "No OpenAPI servers declared; confirm baseUrl before sending requests",
        ));
        return "http://localhost".to_owned();
    };
    if servers.is_some_and(|servers| servers.len() > 1) {
        extras.push(ImportDiagnostic::new(
            MappingCategory::Partial,
            "servers",
            "Multiple OpenAPI servers found; only servers[0] was used for baseUrl",
        ));
    }
    let mut url = first
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    if url.trim().is_empty() || has_forbidden_control(&url) {
        extras.push(ImportDiagnostic::new(
            MappingCategory::TargetConstraint,
            "servers[0].url",
            "OpenAPI server URL is empty or invalid; confirm baseUrl",
        ));
        return "http://localhost".to_owned();
    }
    if let Some(variables) = first.get("variables").and_then(Value::as_object) {
        for (name, variable) in variables {
            let default = variable.get("default").and_then(scalar_to_string);
            if let Some(mut default) = default {
                if (is_sensitive_variable_name(name)
                    || apix_core::domain::is_sensitive_data_key(name))
                    && !default.is_empty()
                    && !is_variable_placeholder(&default)
                {
                    default = "[REDACTED]".to_owned();
                    extras.push(ImportDiagnostic::new(
                        MappingCategory::UnrecognizedAuth,
                        format!("servers[0].variables.{name}"),
                        format!("Sensitive server variable default for '{name}' was redacted; confirm baseUrl"),
                    ));
                } else if has_forbidden_control(&default) {
                    default = "[REDACTED]".to_owned();
                    extras.push(ImportDiagnostic::new(
                        MappingCategory::TargetConstraint,
                        format!("servers[0].variables.{name}"),
                        format!("Server variable default for '{name}' contains control characters and was redacted"),
                    ));
                }
                url = url.replace(&format!("{{{name}}}"), &default);
            } else {
                extras.push(ImportDiagnostic::new(
                    MappingCategory::VariableToConfirm,
                    format!("servers[0].variables.{name}"),
                    format!("Server variable '{name}' has no default; baseUrl still contains its placeholder"),
                ));
            }
        }
    }
    let sanitized = sanitize_server_url(&url);
    if sanitized.userinfo_removed {
        extras.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            "servers[0].url",
            "OpenAPI server URL userinfo was removed and not persisted",
        ));
    }
    for key in &sanitized.redacted_query_keys {
        extras.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            "servers[0].url",
            format!("Sensitive OpenAPI server URL query parameter '{key}' was redacted"),
        ));
    }
    let url = sanitized.url;
    if has_forbidden_control(&url) {
        extras.push(ImportDiagnostic::new(
            MappingCategory::TargetConstraint,
            "servers[0].url",
            "OpenAPI server URL contains control characters; confirm baseUrl",
        ));
        return "http://localhost".to_owned();
    }
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        extras.push(ImportDiagnostic::new(
            MappingCategory::TargetConstraint,
            "servers[0].url",
            "OpenAPI server URL is relative; confirm an absolute baseUrl",
        ));
    }
    url
}
