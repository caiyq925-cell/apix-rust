//! Structural validation for DataModel, JSON Schema subset and response maps.

use std::collections::BTreeSet;

use super::super::*;
use super::schema::{
    is_valid_json_property_key, schema_depth, DataExample, DataModelProperty, JsonSchema,
};
use super::{
    is_safe_datamodel_id, DataModelV2, EndpointResponseMapV2, MAX_DATAMODEL_DESCRIPTION_BYTES,
    MAX_DATAMODEL_EXAMPLES, MAX_DATAMODEL_NAME_BYTES, MAX_DATA_EXAMPLE_LABEL_BYTES,
    MAX_HTTP_STATUS_CODE, MAX_MOCK_HINT_BYTES, MAX_SCHEMA_COMBINATOR_VARIANTS, MAX_SCHEMA_DEPTH,
    MAX_SCHEMA_ENUM_ITEMS, MAX_SCHEMA_PATTERN_BYTES, MAX_SCHEMA_PROPERTIES, MIN_HTTP_STATUS_CODE,
};

pub fn validate_datamodel_v2(model: &DataModelV2) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_safe_datamodel_id(&model.id.0) {
        issues.push(FieldIssue::new(
            "id",
            "DataModel id must be dm- followed by 32 lowercase hex characters",
        ));
    }
    if !is_safe_revision(&model.revision) {
        issues.push(FieldIssue::new(
            "revision",
            "DataModel revision must be rev- followed by 32 lowercase hex characters",
        ));
    }
    if normalize_request_name(&model.name).map_or(true, |value| value != model.name)
        || model.name.len() > MAX_DATAMODEL_NAME_BYTES
    {
        issues.push(FieldIssue::new(
            "name",
            "DataModel name must be 1-128 bytes after trimming whitespace and contain no control characters",
        ));
    }
    if let Some(description) = &model.description {
        if description.len() > MAX_DATAMODEL_DESCRIPTION_BYTES || description.contains('\0') {
            issues.push(FieldIssue::new(
                "description",
                format!(
                    "Description must be at most {MAX_DATAMODEL_DESCRIPTION_BYTES} bytes and must not contain NUL"
                ),
            ));
        }
    }
    issues.extend(validate_json_schema(&model.schema, "schema"));
    issues.extend(validate_examples(&model.examples, "examples"));
    issues.extend(validate_metadata_v2(&model.metadata));
    issues
}

pub fn validate_response_map_v2(map: &EndpointResponseMapV2) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_safe_endpoint_id(&map.endpoint_id.0) {
        issues.push(FieldIssue::new(
            "endpointId",
            "Endpoint id must be ep- followed by 32 lowercase hex characters",
        ));
    }
    if !is_safe_revision(&map.revision) {
        issues.push(FieldIssue::new(
            "revision",
            "Response map revision must be rev- followed by 32 lowercase hex characters",
        ));
    }
    let mut seen_status = BTreeSet::new();
    for (index, entry) in map.responses.iter().enumerate() {
        let prefix = format!("responses[{index}]");
        if entry.status_code.is_empty() {
            issues.push(FieldIssue::new(
                format!("{prefix}.statusCode"),
                "Each response entry must declare at least one status code",
            ));
        }
        let mut entry_seen = BTreeSet::new();
        for (code_index, code) in entry.status_code.iter().enumerate() {
            if *code < MIN_HTTP_STATUS_CODE || *code > MAX_HTTP_STATUS_CODE {
                issues.push(FieldIssue::new(
                    format!("{prefix}.statusCode[{code_index}]"),
                    format!(
                        "Status code must be in {MIN_HTTP_STATUS_CODE}..={MAX_HTTP_STATUS_CODE}"
                    ),
                ));
            } else if !entry_seen.insert(*code) {
                issues.push(FieldIssue::new(
                    format!("{prefix}.statusCode[{code_index}]"),
                    "Status code must not repeat within a response entry",
                ));
            } else if !seen_status.insert(*code) {
                issues.push(FieldIssue::new(
                    format!("{prefix}.statusCode[{code_index}]"),
                    "Status code must not overlap across response entries",
                ));
            }
        }
        if !entry.headers_schema.is_null() && !entry.headers_schema.is_object() {
            issues.push(FieldIssue::new(
                format!("{prefix}.headersSchema"),
                "headersSchema must be an object schema or null",
            ));
        }
        issues.extend(validate_json_schema(
            &entry.headers_schema,
            &format!("{prefix}.headersSchema"),
        ));
        issues.extend(validate_json_schema(
            &entry.body_schema,
            &format!("{prefix}.bodySchema"),
        ));
        if let Some(description) = &entry.description {
            if description.len() > MAX_DATAMODEL_DESCRIPTION_BYTES || description.contains('\0') {
                issues.push(FieldIssue::new(
                    format!("{prefix}.description"),
                    format!(
                        "Description must be at most {MAX_DATAMODEL_DESCRIPTION_BYTES} bytes and must not contain NUL"
                    ),
                ));
            }
        }
        issues.extend(validate_examples(
            &entry.examples,
            &format!("{prefix}.examples"),
        ));
    }
    issues
}

pub fn validate_json_schema(schema: &JsonSchema, field: &str) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if schema_depth(schema) > MAX_SCHEMA_DEPTH {
        issues.push(FieldIssue::new(
            field,
            format!("JSON Schema depth must be at most {MAX_SCHEMA_DEPTH}"),
        ));
        return issues;
    }
    validate_json_schema_inner(schema, field, 1, &mut issues);
    issues
}

fn validate_json_schema_inner(
    schema: &JsonSchema,
    field: &str,
    depth: usize,
    issues: &mut Vec<FieldIssue>,
) {
    if depth > MAX_SCHEMA_DEPTH {
        issues.push(FieldIssue::new(
            field,
            format!("JSON Schema depth must be at most {MAX_SCHEMA_DEPTH}"),
        ));
        return;
    }
    match schema {
        JsonSchema::String_ {
            pattern,
            min_length,
            max_length,
            enum_,
        } => {
            if let Some(pattern) = pattern {
                if pattern.len() > MAX_SCHEMA_PATTERN_BYTES {
                    issues.push(FieldIssue::new(
                        format!("{field}.pattern"),
                        format!("pattern must be at most {MAX_SCHEMA_PATTERN_BYTES} bytes"),
                    ));
                } else if regex::Regex::new(pattern).is_err() {
                    issues.push(FieldIssue::new(
                        format!("{field}.pattern"),
                        "pattern must be a valid regular expression",
                    ));
                }
            }
            validate_optional_bound_order(
                min_length.map(|value| value as i128),
                max_length.map(|value| value as i128),
                field,
                "minLength",
                "maxLength",
                issues,
            );
            if let Some(values) = enum_ {
                if values.len() > MAX_SCHEMA_ENUM_ITEMS {
                    issues.push(FieldIssue::new(
                        format!("{field}.enum"),
                        format!("enum must contain at most {MAX_SCHEMA_ENUM_ITEMS} items"),
                    ));
                }
                let mut seen = BTreeSet::new();
                for (index, value) in values.iter().enumerate() {
                    if !seen.insert(value.as_str()) {
                        issues.push(FieldIssue::new(
                            format!("{field}.enum[{index}]"),
                            "enum items must be unique",
                        ));
                    }
                }
            }
        }
        JsonSchema::Number_ {
            minimum,
            maximum,
            multiple_of,
        } => {
            validate_finite_number(*minimum, &format!("{field}.minimum"), issues);
            validate_finite_number(*maximum, &format!("{field}.maximum"), issues);
            validate_positive_multiple(*multiple_of, &format!("{field}.multipleOf"), issues);
            if let (Some(min), Some(max)) = (minimum, maximum) {
                if min > max {
                    issues.push(FieldIssue::new(
                        field,
                        "minimum must not be greater than maximum",
                    ));
                }
            }
        }
        JsonSchema::Integer_ {
            minimum,
            maximum,
            multiple_of,
        } => {
            if let Some(multiple) = multiple_of {
                if *multiple <= 0 {
                    issues.push(FieldIssue::new(
                        format!("{field}.multipleOf"),
                        "multipleOf must be a positive integer",
                    ));
                }
            }
            if let (Some(min), Some(max)) = (minimum, maximum) {
                if min > max {
                    issues.push(FieldIssue::new(
                        field,
                        "minimum must not be greater than maximum",
                    ));
                }
            }
        }
        JsonSchema::Boolean | JsonSchema::Null => {}
        JsonSchema::Array_ {
            items,
            min_items,
            max_items,
        } => {
            validate_optional_bound_order(
                min_items.map(|value| value as i128),
                max_items.map(|value| value as i128),
                field,
                "minItems",
                "maxItems",
                issues,
            );
            validate_json_schema_inner(items, &format!("{field}.items"), depth + 1, issues);
        }
        JsonSchema::Object_ {
            properties,
            required,
            additional_properties: _,
        } => {
            if properties.len() > MAX_SCHEMA_PROPERTIES {
                issues.push(FieldIssue::new(
                    format!("{field}.properties"),
                    format!(
                        "An object schema may declare at most {MAX_SCHEMA_PROPERTIES} properties"
                    ),
                ));
            }
            let mut seen_keys = BTreeSet::new();
            for (index, property) in properties.iter().enumerate() {
                validate_property(
                    property,
                    &format!("{field}.properties[{index}]"),
                    depth,
                    issues,
                );
                if !seen_keys.insert(property.key.as_str()) {
                    issues.push(FieldIssue::new(
                        format!("{field}.properties[{index}].key"),
                        "Property keys must be unique within an object",
                    ));
                }
            }
            let mut seen_required = BTreeSet::new();
            for (index, key) in required.iter().enumerate() {
                if !is_valid_json_property_key(key) {
                    issues.push(FieldIssue::new(
                        format!("{field}.required[{index}]"),
                        "required keys must be non-empty and contain no control characters",
                    ));
                } else if !seen_required.insert(key.as_str()) {
                    issues.push(FieldIssue::new(
                        format!("{field}.required[{index}]"),
                        "required keys must be unique",
                    ));
                } else if !seen_keys.contains(key.as_str()) {
                    issues.push(FieldIssue::new(
                        format!("{field}.required[{index}]"),
                        "required keys must exist in properties",
                    ));
                }
            }
            for property in properties {
                let listed = required.iter().any(|key| key == &property.key);
                if property.required != listed {
                    issues.push(FieldIssue::new(
                        format!("{field}.properties"),
                        "property required flags must match the required array",
                    ));
                    break;
                }
            }
        }
        JsonSchema::Ref_ { path } => {
            if !is_safe_datamodel_id(path) {
                issues.push(FieldIssue::new(
                    format!("{field}.$ref"),
                    "JSON Schema $ref must be a workspace DataModel id (dm- followed by 32 lowercase hex characters)",
                ));
            }
        }
        JsonSchema::OneOf { variants } => {
            validate_combinator(variants, field, "oneOf", depth, issues);
        }
        JsonSchema::AllOf { all_of } => {
            validate_combinator(all_of, field, "allOf", depth, issues);
        }
    }
}

fn validate_combinator(
    variants: &[JsonSchema],
    field: &str,
    key: &str,
    depth: usize,
    issues: &mut Vec<FieldIssue>,
) {
    if variants.is_empty() {
        issues.push(FieldIssue::new(
            format!("{field}.{key}"),
            format!("{key} must contain at least one variant"),
        ));
        return;
    }
    if variants.len() > MAX_SCHEMA_COMBINATOR_VARIANTS {
        issues.push(FieldIssue::new(
            format!("{field}.{key}"),
            format!("{key} must contain at most {MAX_SCHEMA_COMBINATOR_VARIANTS} variants"),
        ));
    }
    for (index, variant) in variants.iter().enumerate() {
        validate_json_schema_inner(
            variant,
            &format!("{field}.{key}[{index}]"),
            depth + 1,
            issues,
        );
    }
}

fn validate_property(
    property: &DataModelProperty,
    field: &str,
    parent_depth: usize,
    issues: &mut Vec<FieldIssue>,
) {
    if !is_valid_json_property_key(&property.key) {
        issues.push(FieldIssue::new(
            format!("{field}.key"),
            "Property key must be non-empty and contain no control characters",
        ));
    }
    if let Some(description) = &property.description {
        if description.len() > MAX_DATAMODEL_DESCRIPTION_BYTES || description.contains('\0') {
            issues.push(FieldIssue::new(
                format!("{field}.description"),
                format!(
                    "Description must be at most {MAX_DATAMODEL_DESCRIPTION_BYTES} bytes and must not contain NUL"
                ),
            ));
        }
    }
    if let Some(mock_hint) = &property.mock_hint {
        if mock_hint.len() > MAX_MOCK_HINT_BYTES || mock_hint.contains('\0') {
            issues.push(FieldIssue::new(
                format!("{field}.mockHint"),
                format!(
                    "mockHint must be at most {MAX_MOCK_HINT_BYTES} bytes and must not contain NUL"
                ),
            ));
        }
    }
    validate_json_schema_inner(
        &property.schema,
        &format!("{field}.schema"),
        parent_depth + 1,
        issues,
    );
}

fn validate_examples(examples: &[DataExample], field: &str) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if examples.len() > MAX_DATAMODEL_EXAMPLES {
        issues.push(FieldIssue::new(
            field,
            format!("At most {MAX_DATAMODEL_EXAMPLES} examples are allowed"),
        ));
    }
    for (index, example) in examples.iter().enumerate() {
        if example.label.is_empty()
            || example.label.len() > MAX_DATA_EXAMPLE_LABEL_BYTES
            || example.label.trim() != example.label
            || example.label.chars().any(char::is_control)
        {
            issues.push(FieldIssue::new(
                format!("{field}[{index}].label"),
                format!(
                    "Example label must be 1-{MAX_DATA_EXAMPLE_LABEL_BYTES} bytes without surrounding whitespace or control characters"
                ),
            ));
        }
    }
    issues
}

fn validate_optional_bound_order(
    min: Option<i128>,
    max: Option<i128>,
    field: &str,
    min_name: &str,
    max_name: &str,
    issues: &mut Vec<FieldIssue>,
) {
    if let (Some(min), Some(max)) = (min, max) {
        if min > max {
            issues.push(FieldIssue::new(
                field,
                format!("{min_name} must not be greater than {max_name}"),
            ));
        }
    }
}

fn validate_finite_number(value: Option<f64>, field: &str, issues: &mut Vec<FieldIssue>) {
    if let Some(value) = value {
        if !value.is_finite() {
            issues.push(FieldIssue::new(field, "Numeric bounds must be finite"));
        }
    }
}

fn validate_positive_multiple(value: Option<f64>, field: &str, issues: &mut Vec<FieldIssue>) {
    if let Some(value) = value {
        if !value.is_finite() || value <= 0.0 {
            issues.push(FieldIssue::new(
                field,
                "multipleOf must be a finite number greater than 0",
            ));
        }
    }
}
