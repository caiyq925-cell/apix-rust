//! Instance validation against a ResponseMap entry using the frozen JSON Schema subset.
//! Read-only: never mutates the workspace or the response map.

use serde_json::Value;

use super::instance_schema::validate_schema;
use super::schema::JsonSchema;
use super::{
    resolve_json_schema, DataModelCatalog, EndpointResponseMapV2, MAX_HTTP_STATUS_CODE,
    MIN_HTTP_STATUS_CODE,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseValidationTarget {
    Status,
    Headers,
    Body,
    Contract,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseInstanceIssue {
    pub target: ResponseValidationTarget,
    pub path: String,
    pub message: String,
}

impl ResponseInstanceIssue {
    pub(super) fn new(
        target: ResponseValidationTarget,
        path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            target,
            path: path.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseInstanceValidation {
    pub passed: bool,
    pub status_code: u16,
    pub matched_entry_index: Option<usize>,
    pub issues: Vec<ResponseInstanceIssue>,
}

/// Parses the submitted headers/body text and validates the instance against the entry
/// whose status code matches. Invalid JSON is always a failure, even when that side has no
/// contract. Unknown or cyclic `$ref` schemas fail without mutating anything.
pub fn validate_response_payload(
    map: &EndpointResponseMapV2,
    status_code: u16,
    headers_json: &str,
    body_json: &str,
    catalog: &DataModelCatalog,
) -> ResponseInstanceValidation {
    let mut issues = Vec::new();
    let headers = parse_headers(headers_json, &mut issues);
    let body = parse_body(body_json, &mut issues);

    let status_in_range = (MIN_HTTP_STATUS_CODE..=MAX_HTTP_STATUS_CODE).contains(&status_code);
    if !status_in_range {
        issues.push(ResponseInstanceIssue::new(
            ResponseValidationTarget::Status,
            "statusCode",
            format!("Status code must be in {MIN_HTTP_STATUS_CODE}..={MAX_HTTP_STATUS_CODE}"),
        ));
    }

    let matched = map
        .responses
        .iter()
        .position(|entry| entry.status_code.contains(&status_code));
    if matched.is_none() && status_in_range {
        issues.push(ResponseInstanceIssue::new(
            ResponseValidationTarget::Status,
            "statusCode",
            format!("No response entry matches status code {status_code}"),
        ));
    }

    if let Some(index) = matched {
        let entry = &map.responses[index];
        if let Some(headers) = headers.as_ref() {
            validate_side(
                &entry.headers_schema,
                headers,
                "headers",
                ResponseValidationTarget::Headers,
                "headersSchema",
                catalog,
                &mut issues,
            );
        } else {
            check_contract_refs(&entry.headers_schema, "headersSchema", catalog, &mut issues);
        }
        if let Some(body) = body.as_ref() {
            validate_side(
                &entry.body_schema,
                body,
                "body",
                ResponseValidationTarget::Body,
                "bodySchema",
                catalog,
                &mut issues,
            );
        } else {
            check_contract_refs(&entry.body_schema, "bodySchema", catalog, &mut issues);
        }
    }

    ResponseInstanceValidation {
        passed: matched.is_some() && issues.is_empty(),
        status_code,
        matched_entry_index: matched,
        issues,
    }
}

fn parse_headers(raw: &str, issues: &mut Vec<ResponseInstanceIssue>) -> Option<Value> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Some(serde_json::json!({}));
    }
    match serde_json::from_str::<Value>(trimmed) {
        Ok(value @ Value::Object(_)) => Some(value),
        Ok(_) => {
            issues.push(ResponseInstanceIssue::new(
                ResponseValidationTarget::Headers,
                "headers",
                "Headers must be a JSON object",
            ));
            None
        }
        Err(error) => {
            issues.push(ResponseInstanceIssue::new(
                ResponseValidationTarget::Headers,
                "headers",
                format!("Headers must be valid JSON: {error}"),
            ));
            None
        }
    }
}

fn parse_body(raw: &str, issues: &mut Vec<ResponseInstanceIssue>) -> Option<Value> {
    match serde_json::from_str::<Value>(raw.trim()) {
        Ok(value) => Some(value),
        Err(error) => {
            issues.push(ResponseInstanceIssue::new(
                ResponseValidationTarget::Body,
                "body",
                format!("Body must be valid JSON: {error}"),
            ));
            None
        }
    }
}

fn check_contract_refs(
    schema: &JsonSchema,
    contract_path: &str,
    catalog: &DataModelCatalog,
    issues: &mut Vec<ResponseInstanceIssue>,
) {
    if schema.is_null() {
        return;
    }
    if let Err(error) = resolve_json_schema(schema, catalog) {
        issues.push(ResponseInstanceIssue::new(
            ResponseValidationTarget::Contract,
            contract_path,
            format!("Failed to resolve {contract_path}: {}", error.message),
        ));
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_side(
    schema: &JsonSchema,
    instance: &Value,
    path: &str,
    target: ResponseValidationTarget,
    contract_path: &str,
    catalog: &DataModelCatalog,
    issues: &mut Vec<ResponseInstanceIssue>,
) {
    if schema.is_null() {
        return;
    }
    match resolve_json_schema(schema, catalog) {
        Ok(resolved) => validate_schema(&resolved, instance, path, target, issues),
        Err(error) => issues.push(ResponseInstanceIssue::new(
            ResponseValidationTarget::Contract,
            contract_path,
            format!("Failed to resolve {contract_path}: {}", error.message),
        )),
    }
}

pub(super) fn child_path(parent: &str, key: &str) -> String {
    if parent.is_empty() {
        key.to_owned()
    } else {
        format!("{parent}.{key}")
    }
}

pub(super) fn push_type_issue(
    value: &Value,
    expected: &str,
    path: &str,
    target: ResponseValidationTarget,
    issues: &mut Vec<ResponseInstanceIssue>,
) {
    issues.push(ResponseInstanceIssue::new(
        target,
        path,
        format!("Expected {expected}, got {}", value_type_name(value)),
    ));
}

fn value_type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

pub(super) fn as_integer(value: &Value) -> Option<i64> {
    let number = value.as_number()?;
    if let Some(integer) = number.as_i64() {
        return Some(integer);
    }
    if let Some(unsigned) = number.as_u64() {
        return i64::try_from(unsigned).ok();
    }
    let float = number.as_f64()?;
    if float.is_finite()
        && float.fract() == 0.0
        && float >= i64::MIN as f64
        && float <= i64::MAX as f64
    {
        Some(float as i64)
    } else {
        None
    }
}

pub(super) fn is_multiple_of(value: f64, divisor: f64) -> bool {
    if !divisor.is_finite() || divisor <= 0.0 || !value.is_finite() {
        return false;
    }
    let quotient = value / divisor;
    let nearest = quotient.round();
    let tolerance = 1e-9 * quotient.abs().max(1.0);
    (quotient - nearest).abs() <= tolerance
}
