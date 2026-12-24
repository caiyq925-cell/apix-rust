//! OpenAPI reference resolution, parameter mapping and schema helpers.

use std::collections::BTreeSet;

use apix_core::domain::{
    has_forbidden_control, import_header_is_sensitive, import_invalid, import_too_large,
    import_unsupported, is_valid_variable_name, redact_sensitive_query_value, AppError, BodyKind,
    ImportDiagnostic, ImportVariableToConfirm, KeyValue, MappingCategory, MultipartField,
};
use serde_json::{Map, Value};

pub(super) struct OpenApiContext {
    pub(super) headers: Vec<KeyValue>,
    pub(super) query: Vec<KeyValue>,
    pub(super) path_params: Vec<KeyValue>,
    pub(super) variables: Vec<KeyValue>,
    pub(super) confirmations: Vec<ImportVariableToConfirm>,
    pub(super) diagnostics: Vec<ImportDiagnostic>,
    pub(super) used_variables: BTreeSet<String>,
    pub(super) body_kind: BodyKind,
    pub(super) body: String,
    pub(super) form_fields: Vec<KeyValue>,
    pub(super) multipart_fields: Vec<MultipartField>,
    pub(super) graphql_variables: String,
    pub(super) graphql_operation_name: Option<String>,
}

impl OpenApiContext {
    pub(super) fn add_confirmation(
        &mut self,
        raw_name: &str,
        suggested: &str,
        source_path: &str,
    ) -> String {
        let key = sanitize_variable_key(raw_name, &self.used_variables);
        self.used_variables.insert(key.clone());
        let existing_value = self
            .variables
            .iter()
            .find(|row| row.key == key)
            .map(|row| row.value.clone());
        let value = existing_value
            .clone()
            .unwrap_or_else(|| suggested.to_owned());
        if existing_value.is_none() {
            self.variables
                .push(KeyValue::enabled(key.clone(), value.clone()));
        }
        self.confirmations.push(ImportVariableToConfirm {
            key: key.clone(),
            suggested_value: value,
            source_path: source_path.to_owned(),
        });
        key
    }
}

pub(super) fn sanitize_variable_key(raw: &str, used: &BTreeSet<String>) -> String {
    let mut cleaned: String = raw
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() || cleaned.chars().next().is_some_and(|ch| ch.is_ascii_digit()) {
        cleaned = format!("p_{cleaned}");
    }
    if cleaned.len() > 60 {
        cleaned.truncate(60);
    }
    if !is_valid_variable_name(&cleaned) {
        cleaned = "param".into();
    }
    if !used.contains(&cleaned) {
        return cleaned;
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{cleaned}_{suffix}");
        if candidate.len() <= 64 && !used.contains(&candidate) {
            return candidate;
        }
        suffix += 1;
    }
}

pub(super) fn decode_pointer_segment(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let high = (bytes[index + 1] as char).to_digit(16);
            let low = (bytes[index + 2] as char).to_digit(16);
            if let (Some(high), Some(low)) = (high, low) {
                decoded.push(((high << 4) | low) as u8);
                index += 3;
                continue;
            }
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

pub(super) fn lookup_pointer<'a>(document: &'a Value, reference: &str) -> Option<&'a Value> {
    let pointer = reference.strip_prefix("#/")?;
    let mut current = document;
    for raw_segment in pointer.split('/') {
        let segment = decode_pointer_segment(raw_segment)
            .replace("~1", "/")
            .replace("~0", "~");
        match current {
            Value::Object(map) => current = map.get(&segment)?,
            Value::Array(items) => current = items.get(segment.parse::<usize>().ok()?)?,
            _ => return None,
        }
    }
    Some(current)
}

pub(super) fn scan_external_refs(value: &Value, source_path: &str) -> Result<(), AppError> {
    match value {
        Value::Object(map) => {
            if let Some(reference) = map.get("$ref").and_then(Value::as_str) {
                if !reference.starts_with("#/") {
                    return Err(import_unsupported(format!(
                        "External $ref is not allowed at {source_path}; only local #/ references are supported"
                    )));
                }
            }
            for (key, item) in map {
                scan_external_refs(item, &format!("{source_path}.{key}"))?;
            }
        }
        Value::Array(items) => {
            for (index, item) in items.iter().enumerate() {
                scan_external_refs(item, &format!("{source_path}[{index}]"))?;
            }
        }
        _ => {}
    }
    Ok(())
}

pub(super) fn resolve_ref_chain(document: &Value, node: &Value) -> Result<Value, AppError> {
    let mut current = node.clone();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for depth in 0..=apix_core::domain::import_limits::MAX_IMPORT_REF_DEPTH {
        let Some(reference) = current.get("$ref").and_then(Value::as_str) else {
            return Ok(current);
        };
        if depth == apix_core::domain::import_limits::MAX_IMPORT_REF_DEPTH {
            return Err(import_too_large("OpenAPI $ref depth exceeds 32"));
        }
        if !reference.starts_with("#/") {
            return Err(import_unsupported("External $ref is not allowed"));
        }
        if !seen.insert(reference.to_owned()) {
            return Err(import_invalid("Cyclic OpenAPI $ref detected"));
        }
        let Some(target) = lookup_pointer(document, reference) else {
            return Err(import_invalid("OpenAPI local $ref could not be resolved"));
        };
        current = target.clone();
    }
    Err(import_too_large("OpenAPI $ref depth exceeds 32"))
}

pub(super) fn scalar_to_string(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Null => None,
        Value::Array(_) | Value::Object(_) => None,
    }
}

pub(super) fn example_value(source: &Value, document: &Value) -> Option<Value> {
    if let Some(example) = source.get("example").filter(|value| !value.is_null()) {
        return Some(example.clone());
    }
    if let Some(examples) = source.get("examples").and_then(Value::as_object) {
        if let Some(first) = examples.values().next() {
            let resolved = resolve_ref_chain(document, first).ok()?;
            if let Some(value) = resolved.get("value").filter(|value| !value.is_null()) {
                return Some(value.clone());
            }
        }
    }
    None
}

pub(super) fn schema_example(schema: &Value) -> Option<Value> {
    if let Some(example) = schema.get("example").filter(|value| !value.is_null()) {
        return Some(example.clone());
    }
    if let Some(example) = schema.get("default").filter(|value| !value.is_null()) {
        return Some(example.clone());
    }
    if let Some(examples) = schema.get("examples").and_then(Value::as_array) {
        if let Some(first) = examples.first().filter(|value| !value.is_null()) {
            return Some(first.clone());
        }
    }
    None
}

pub(super) fn complex_schema(schema: &Value) -> bool {
    fn visit(node: &Value) -> bool {
        match node {
            Value::Object(map) => {
                if map.contains_key("oneOf")
                    || map.contains_key("anyOf")
                    || map.contains_key("allOf")
                {
                    return true;
                }
                map.values().any(visit)
            }
            Value::Array(items) => items.iter().any(visit),
            _ => false,
        }
    }
    visit(schema)
}

pub(super) fn path_placeholders(raw_url: &str) -> Vec<String> {
    let before_suffix = raw_url.split(['?', '#']).next().unwrap_or(raw_url);
    let bytes = before_suffix.as_bytes();
    let mut output = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'{' {
            if bytes.get(index + 1) == Some(&b'{') {
                if let Some(end) = before_suffix[index + 2..].find("}}") {
                    index = index + 2 + end + 2;
                    continue;
                }
            } else if let Some(end) = before_suffix[index + 1..].find('}') {
                let name = &before_suffix[index + 1..index + 1 + end];
                if apix_core::domain::is_valid_path_param_key(name)
                    && !output.iter().any(|item| item == name)
                {
                    output.push(name.to_owned());
                }
                index = index + 1 + end + 1;
                continue;
            }
        }
        index += 1;
    }
    output
}

pub(super) fn param_value(param: &Value, document: &Value) -> Option<String> {
    if let Some(value) = example_value(param, document) {
        return scalar_to_string(&value);
    }
    if let Some(schema_node) = param.get("schema") {
        if let Ok(resolved) = resolve_ref_chain(document, schema_node) {
            if let Some(value) = schema_example(&resolved) {
                return scalar_to_string(&value);
            }
        }
    }
    None
}

pub(super) fn add_parameter(
    context: &mut OpenApiContext,
    document: &Value,
    param: &Value,
    source_path: &str,
) -> Result<(), AppError> {
    let resolved = resolve_ref_chain(document, param)?;
    let name = resolved.get("name").and_then(Value::as_str).unwrap_or("");
    let location = resolved.get("in").and_then(Value::as_str).unwrap_or("");
    if name.is_empty() || location.is_empty() {
        context.diagnostics.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            source_path,
            "Parameter is missing name or location",
        ));
        return Ok(());
    }
    let required = location == "path"
        || resolved
            .get("required")
            .and_then(Value::as_bool)
            .unwrap_or(false);
    let schema = match resolved.get("schema") {
        Some(node) => resolve_ref_chain(document, node)?,
        None => Value::Object(Map::new()),
    };
    if complex_schema(&schema) {
        context.diagnostics.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            source_path,
            "Parameter uses a complex oneOf/anyOf/allOf schema",
        ));
    }
    let value = param_value(&resolved, document);
    if matches!(location, "query" | "header" | "path")
        && value.is_none()
        && resolved.get("content").is_some()
    {
        context.diagnostics.push(ImportDiagnostic::new(
            MappingCategory::TargetConstraint,
            source_path,
            "Parameter content encoding is not mapped; parameter value must be confirmed",
        ));
    }
    if location == "cookie" {
        context.diagnostics.push(ImportDiagnostic::new(
            MappingCategory::UnrecognizedAuth,
            source_path,
            format!("Cookie parameter '{name}' was not persisted; configure Cookie or authentication manually"),
        ));
        return Ok(());
    }
    match location {
        "query" => {
            if let Some(mut value) = value {
                if redact_sensitive_query_value(name, &mut value) {
                    context.diagnostics.push(ImportDiagnostic::new(
                        MappingCategory::UnrecognizedAuth,
                        source_path,
                        format!("Sensitive query parameter '{name}' literal was redacted"),
                    ));
                }
                context.query.push(KeyValue::enabled(name, value));
            } else {
                let key = context.add_confirmation(name, "", source_path);
                context.query.push(KeyValue {
                    key: name.to_owned(),
                    value: format!("{{{{{key}}}}}"),
                    enabled: required,
                });
                context.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::VariableToConfirm,
                    source_path,
                    format!("Query parameter '{name}' has no value; confirm variable '{key}'"),
                ));
            }
        }
        "path" => {
            let key = if let Some(mut value) = value {
                if redact_sensitive_query_value(name, &mut value) {
                    context.diagnostics.push(ImportDiagnostic::new(
                        MappingCategory::UnrecognizedAuth,
                        source_path,
                        format!("Sensitive path parameter '{name}' literal was redacted"),
                    ));
                }
                value
            } else {
                let key = context.add_confirmation(name, "", source_path);
                context.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::VariableToConfirm,
                    source_path,
                    format!("Path parameter '{name}' has no value; confirm variable '{key}'"),
                ));
                format!("{{{{{key}}}}}")
            };
            context.path_params.push(KeyValue::enabled(name, key));
        }
        "header" => {
            if import_header_is_sensitive(name) {
                context.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::UnrecognizedAuth,
                    source_path,
                    format!("Sensitive header parameter '{name}' was not persisted; configure Auth manually"),
                ));
                return Ok(());
            }
            if !apix_core::domain::is_valid_header_name(name) {
                context.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::TargetConstraint,
                    source_path,
                    "Header parameter name is invalid and was omitted",
                ));
                return Ok(());
            }
            if let Some(value) = value {
                if has_forbidden_control(&value) {
                    context.diagnostics.push(ImportDiagnostic::new(
                        MappingCategory::TargetConstraint,
                        source_path,
                        format!("Header parameter '{name}' contained control characters and was cleared"),
                    ));
                    context.headers.push(KeyValue {
                        key: name.to_owned(),
                        value: String::new(),
                        enabled: true,
                    });
                } else {
                    context.headers.push(KeyValue::enabled(name, value));
                }
            } else {
                let key = context.add_confirmation(name, "", source_path);
                context.diagnostics.push(ImportDiagnostic::new(
                    MappingCategory::VariableToConfirm,
                    source_path,
                    format!("Header parameter '{name}' has no value; confirm variable '{key}'"),
                ));
                context.headers.push(KeyValue {
                    key: name.to_owned(),
                    value: format!("{{{{{key}}}}}"),
                    enabled: required,
                });
            }
        }
        other => context.diagnostics.push(ImportDiagnostic::new(
            MappingCategory::Unsupported,
            source_path,
            format!("Parameter location '{other}' is not supported"),
        )),
    }
    Ok(())
}
