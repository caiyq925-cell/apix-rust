//! Recursive JSON Schema instance checks and field paths for ResponseMap validation.

use std::collections::BTreeSet;

use serde_json::Value;

use super::instance::{
    as_integer, child_path, is_multiple_of, push_type_issue, ResponseInstanceIssue,
    ResponseValidationTarget,
};
use super::schema::{DataModelProperty, JsonSchema};

pub(super) fn validate_schema(
    schema: &JsonSchema,
    value: &Value,
    path: &str,
    target: ResponseValidationTarget,
    issues: &mut Vec<ResponseInstanceIssue>,
) {
    match schema {
        JsonSchema::String_ {
            pattern,
            min_length,
            max_length,
            enum_,
        } => match value.as_str() {
            Some(text) => validate_string(
                text,
                path,
                target,
                pattern,
                *min_length,
                *max_length,
                enum_,
                issues,
            ),
            None => push_type_issue(value, "string", path, target, issues),
        },
        JsonSchema::Number_ {
            minimum,
            maximum,
            multiple_of,
        } => match value.as_f64() {
            Some(number) => validate_number(
                number,
                path,
                target,
                *minimum,
                *maximum,
                *multiple_of,
                "number",
                issues,
            ),
            None => push_type_issue(value, "number", path, target, issues),
        },
        JsonSchema::Integer_ {
            minimum,
            maximum,
            multiple_of,
        } => match as_integer(value) {
            Some(number) => validate_integer(
                number,
                path,
                target,
                *minimum,
                *maximum,
                *multiple_of,
                issues,
            ),
            None => push_type_issue(value, "integer", path, target, issues),
        },
        JsonSchema::Boolean => {
            if !value.is_boolean() {
                push_type_issue(value, "boolean", path, target, issues);
            }
        }
        JsonSchema::Null => {
            if !value.is_null() {
                push_type_issue(value, "null", path, target, issues);
            }
        }
        JsonSchema::Array_ {
            items,
            min_items,
            max_items,
        } => match value.as_array() {
            Some(values) => {
                let len = values.len() as u64;
                if let Some(min) = min_items {
                    if len < *min {
                        issues.push(ResponseInstanceIssue::new(
                            target,
                            path,
                            format!("Array must contain at least {min} items"),
                        ));
                    }
                }
                if let Some(max) = max_items {
                    if len > *max {
                        issues.push(ResponseInstanceIssue::new(
                            target,
                            path,
                            format!("Array must contain at most {max} items"),
                        ));
                    }
                }
                for (index, item) in values.iter().enumerate() {
                    validate_schema(items, item, &format!("{path}[{index}]"), target, issues);
                }
            }
            None => push_type_issue(value, "array", path, target, issues),
        },
        JsonSchema::Object_ {
            properties,
            required,
            additional_properties,
        } => match value.as_object() {
            Some(object) => validate_object(
                object,
                properties,
                required,
                *additional_properties,
                path,
                target,
                issues,
            ),
            None => push_type_issue(value, "object", path, target, issues),
        },
        JsonSchema::Ref_ { path: ref_path } => {
            issues.push(ResponseInstanceIssue::new(
                ResponseValidationTarget::Contract,
                path,
                format!("Unresolved JSON Schema $ref: {ref_path}"),
            ));
        }
        JsonSchema::OneOf { variants } => {
            let mut matched = 0;
            for variant in variants {
                let mut variant_issues = Vec::new();
                validate_schema(variant, value, path, target, &mut variant_issues);
                if variant_issues.is_empty() {
                    matched += 1;
                }
            }
            if matched != 1 {
                issues.push(ResponseInstanceIssue::new(
                    target,
                    path,
                    format!("Value must match exactly one schema in oneOf (matched {matched})"),
                ));
            }
        }
        JsonSchema::AllOf { all_of } => {
            for variant in all_of {
                validate_schema(variant, value, path, target, issues);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_string(
    text: &str,
    path: &str,
    target: ResponseValidationTarget,
    pattern: &Option<String>,
    min_length: Option<u64>,
    max_length: Option<u64>,
    enum_: &Option<Vec<String>>,
    issues: &mut Vec<ResponseInstanceIssue>,
) {
    let length = text.chars().count() as u64;
    if let Some(min) = min_length {
        if length < min {
            issues.push(ResponseInstanceIssue::new(
                target,
                path,
                format!("String must be at least {min} characters long"),
            ));
        }
    }
    if let Some(max) = max_length {
        if length > max {
            issues.push(ResponseInstanceIssue::new(
                target,
                path,
                format!("String must be at most {max} characters long"),
            ));
        }
    }
    if let Some(values) = enum_ {
        if !values.iter().any(|allowed| allowed == text) {
            issues.push(ResponseInstanceIssue::new(
                target,
                path,
                "String must be one of the allowed enum values",
            ));
        }
    }
    if let Some(pattern) = pattern {
        match regex::Regex::new(pattern) {
            Ok(regex) => {
                if !regex.is_match(text) {
                    issues.push(ResponseInstanceIssue::new(
                        target,
                        path,
                        format!("String must match pattern {pattern}"),
                    ));
                }
            }
            Err(_) => issues.push(ResponseInstanceIssue::new(
                ResponseValidationTarget::Contract,
                path,
                format!("Invalid schema pattern: {pattern}"),
            )),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn validate_number(
    number: f64,
    path: &str,
    target: ResponseValidationTarget,
    minimum: Option<f64>,
    maximum: Option<f64>,
    multiple_of: Option<f64>,
    label: &str,
    issues: &mut Vec<ResponseInstanceIssue>,
) {
    if let Some(min) = minimum {
        if number < min {
            issues.push(ResponseInstanceIssue::new(
                target,
                path,
                format!("{label} must be greater than or equal to {min}"),
            ));
        }
    }
    if let Some(max) = maximum {
        if number > max {
            issues.push(ResponseInstanceIssue::new(
                target,
                path,
                format!("{label} must be less than or equal to {max}"),
            ));
        }
    }
    if let Some(multiple) = multiple_of {
        if !is_multiple_of(number, multiple) {
            issues.push(ResponseInstanceIssue::new(
                target,
                path,
                format!("{label} must be a multiple of {multiple}"),
            ));
        }
    }
}

fn validate_integer(
    number: i64,
    path: &str,
    target: ResponseValidationTarget,
    minimum: Option<i64>,
    maximum: Option<i64>,
    multiple_of: Option<i64>,
    issues: &mut Vec<ResponseInstanceIssue>,
) {
    if let Some(min) = minimum {
        if number < min {
            issues.push(ResponseInstanceIssue::new(
                target,
                path,
                format!("integer must be greater than or equal to {min}"),
            ));
        }
    }
    if let Some(max) = maximum {
        if number > max {
            issues.push(ResponseInstanceIssue::new(
                target,
                path,
                format!("integer must be less than or equal to {max}"),
            ));
        }
    }
    if let Some(multiple) = multiple_of {
        if multiple <= 0 || number % multiple != 0 {
            issues.push(ResponseInstanceIssue::new(
                target,
                path,
                format!("integer must be a multiple of {multiple}"),
            ));
        }
    }
}

fn validate_object(
    object: &serde_json::Map<String, Value>,
    properties: &[DataModelProperty],
    required: &[String],
    additional_properties: bool,
    path: &str,
    target: ResponseValidationTarget,
    issues: &mut Vec<ResponseInstanceIssue>,
) {
    for key in required {
        if !object.contains_key(key) {
            issues.push(ResponseInstanceIssue::new(
                target,
                child_path(path, key),
                "Required property is missing",
            ));
        }
    }
    let declared: BTreeSet<&str> = properties
        .iter()
        .map(|property| property.key.as_str())
        .collect();
    for property in properties {
        if let Some(value) = object.get(&property.key) {
            validate_schema(
                &property.schema,
                value,
                &child_path(path, &property.key),
                target,
                issues,
            );
        }
    }
    if !additional_properties {
        for key in object.keys() {
            if !declared.contains(key.as_str()) {
                issues.push(ResponseInstanceIssue::new(
                    target,
                    child_path(path, key),
                    "Additional property is not allowed",
                ));
            }
        }
    }
}
