//! JSON Schema object ↔ domain `JsonSchema` conversion for v2 DataModel files.

use apix_core::domain::{is_valid_json_property_key, DataModelProperty, FieldIssue, JsonSchema};
use serde_yaml_ng::{Mapping, Value};

pub(super) fn schema_from_value(value: &Value, field: &str) -> Result<JsonSchema, FieldIssue> {
    let mapping = value
        .as_mapping()
        .ok_or_else(|| FieldIssue::new(field, "JSON Schema must be a mapping of standard keys"))?;
    reject_unknown_schema_keys(mapping, field, false)?;
    if let Some(reference) = mapping_get(mapping, "$ref") {
        if mapping.len() != 1 {
            return Err(FieldIssue::new(
                field,
                "JSON Schema $ref must be the only key in the schema object",
            ));
        }
        let path = reference.as_str().ok_or_else(|| {
            FieldIssue::new(format!("{field}.$ref"), "JSON Schema $ref must be a string")
        })?;
        return Ok(JsonSchema::Ref_ {
            path: path.to_owned(),
        });
    }
    if let Some(variants) = mapping_get(mapping, "oneOf") {
        reject_combinator_conflict(mapping, field, "oneOf")?;
        return Ok(JsonSchema::OneOf {
            variants: schema_array(variants, &format!("{field}.oneOf"))?,
        });
    }
    if let Some(items) = mapping_get(mapping, "allOf") {
        reject_combinator_conflict(mapping, field, "allOf")?;
        return Ok(JsonSchema::AllOf {
            all_of: schema_array(items, &format!("{field}.allOf"))?,
        });
    }
    let type_name = mapping_get(mapping, "type")
        .and_then(Value::as_str)
        .ok_or_else(|| FieldIssue::new(format!("{field}.type"), "JSON Schema type is required"))?;
    match type_name {
        "string" => parse_string_schema(mapping, field),
        "number" => parse_number_schema(mapping, field),
        "integer" => parse_integer_schema(mapping, field),
        "boolean" => {
            reject_extra_typed_keys(mapping, field, &["type"])?;
            Ok(JsonSchema::Boolean)
        }
        "null" => {
            reject_extra_typed_keys(mapping, field, &["type"])?;
            Ok(JsonSchema::Null)
        }
        "array" => parse_array_schema(mapping, field),
        "object" => parse_object_schema(mapping, field),
        _ => Err(FieldIssue::new(
            format!("{field}.type"),
            "JSON Schema type is not in the supported subset",
        )),
    }
}

pub(super) fn schema_to_value(schema: &JsonSchema) -> Value {
    let mut mapping = Mapping::new();
    match schema {
        JsonSchema::String_ {
            pattern,
            min_length,
            max_length,
            enum_,
        } => {
            mapping.insert(key("type"), Value::String("string".into()));
            insert_opt_string(&mut mapping, "pattern", pattern);
            insert_opt_u64(&mut mapping, "minLength", *min_length);
            insert_opt_u64(&mut mapping, "maxLength", *max_length);
            if let Some(values) = enum_ {
                mapping.insert(
                    key("enum"),
                    Value::Sequence(values.iter().cloned().map(Value::String).collect()),
                );
            }
        }
        JsonSchema::Number_ {
            minimum,
            maximum,
            multiple_of,
        } => {
            mapping.insert(key("type"), Value::String("number".into()));
            insert_opt_f64(&mut mapping, "minimum", *minimum);
            insert_opt_f64(&mut mapping, "maximum", *maximum);
            insert_opt_f64(&mut mapping, "multipleOf", *multiple_of);
        }
        JsonSchema::Integer_ {
            minimum,
            maximum,
            multiple_of,
        } => {
            mapping.insert(key("type"), Value::String("integer".into()));
            insert_opt_i64(&mut mapping, "minimum", *minimum);
            insert_opt_i64(&mut mapping, "maximum", *maximum);
            insert_opt_i64(&mut mapping, "multipleOf", *multiple_of);
        }
        JsonSchema::Boolean => {
            mapping.insert(key("type"), Value::String("boolean".into()));
        }
        JsonSchema::Null => {
            mapping.insert(key("type"), Value::String("null".into()));
        }
        JsonSchema::Array_ {
            items,
            min_items,
            max_items,
        } => {
            mapping.insert(key("type"), Value::String("array".into()));
            mapping.insert(key("items"), schema_to_value(items));
            insert_opt_u64(&mut mapping, "minItems", *min_items);
            insert_opt_u64(&mut mapping, "maxItems", *max_items);
        }
        JsonSchema::Object_ {
            properties,
            required,
            additional_properties,
        } => {
            mapping.insert(key("type"), Value::String("object".into()));
            mapping.insert(key("properties"), properties_to_value(properties));
            if !required.is_empty() {
                mapping.insert(
                    key("required"),
                    Value::Sequence(required.iter().cloned().map(Value::String).collect()),
                );
            }
            if !*additional_properties {
                mapping.insert(key("additionalProperties"), Value::Bool(false));
            }
        }
        JsonSchema::Ref_ { path } => {
            mapping.insert(key("$ref"), Value::String(path.clone()));
        }
        JsonSchema::OneOf { variants } => {
            mapping.insert(
                key("oneOf"),
                Value::Sequence(variants.iter().map(schema_to_value).collect()),
            );
        }
        JsonSchema::AllOf { all_of } => {
            mapping.insert(
                key("allOf"),
                Value::Sequence(all_of.iter().map(schema_to_value).collect()),
            );
        }
    }
    Value::Mapping(mapping)
}

fn parse_string_schema(mapping: &Mapping, field: &str) -> Result<JsonSchema, FieldIssue> {
    reject_extra_typed_keys(
        mapping,
        field,
        &["type", "pattern", "minLength", "maxLength", "enum"],
    )?;
    Ok(JsonSchema::String_ {
        pattern: optional_string(mapping, field, "pattern")?,
        min_length: optional_u64(mapping, field, "minLength")?,
        max_length: optional_u64(mapping, field, "maxLength")?,
        enum_: optional_string_array(mapping, field, "enum")?,
    })
}

fn parse_number_schema(mapping: &Mapping, field: &str) -> Result<JsonSchema, FieldIssue> {
    reject_extra_typed_keys(
        mapping,
        field,
        &["type", "minimum", "maximum", "multipleOf"],
    )?;
    Ok(JsonSchema::Number_ {
        minimum: optional_f64(mapping, field, "minimum")?,
        maximum: optional_f64(mapping, field, "maximum")?,
        multiple_of: optional_f64(mapping, field, "multipleOf")?,
    })
}

fn parse_integer_schema(mapping: &Mapping, field: &str) -> Result<JsonSchema, FieldIssue> {
    reject_extra_typed_keys(
        mapping,
        field,
        &["type", "minimum", "maximum", "multipleOf"],
    )?;
    Ok(JsonSchema::Integer_ {
        minimum: optional_i64(mapping, field, "minimum")?,
        maximum: optional_i64(mapping, field, "maximum")?,
        multiple_of: optional_i64(mapping, field, "multipleOf")?,
    })
}

fn parse_array_schema(mapping: &Mapping, field: &str) -> Result<JsonSchema, FieldIssue> {
    reject_extra_typed_keys(mapping, field, &["type", "items", "minItems", "maxItems"])?;
    let items = mapping_get(mapping, "items")
        .ok_or_else(|| FieldIssue::new(format!("{field}.items"), "Array schema requires items"))?;
    Ok(JsonSchema::Array_ {
        items: Box::new(schema_from_value(items, &format!("{field}.items"))?),
        min_items: optional_u64(mapping, field, "minItems")?,
        max_items: optional_u64(mapping, field, "maxItems")?,
    })
}

fn parse_object_schema(mapping: &Mapping, field: &str) -> Result<JsonSchema, FieldIssue> {
    reject_extra_typed_keys(
        mapping,
        field,
        &["type", "properties", "required", "additionalProperties"],
    )?;
    let required = optional_string_array(mapping, field, "required")?.unwrap_or_default();
    let additional_properties = match mapping_get(mapping, "additionalProperties") {
        None => true,
        Some(Value::Bool(value)) => *value,
        Some(_) => {
            return Err(FieldIssue::new(
                format!("{field}.additionalProperties"),
                "additionalProperties must be a boolean",
            ))
        }
    };
    let properties = match mapping_get(mapping, "properties") {
        None => Vec::new(),
        Some(Value::Mapping(entries)) => properties_from_mapping(entries, field, &required)?,
        Some(_) => {
            return Err(FieldIssue::new(
                format!("{field}.properties"),
                "properties must be a mapping",
            ))
        }
    };
    Ok(JsonSchema::Object_ {
        properties,
        required,
        additional_properties,
    })
}

fn properties_from_mapping(
    entries: &Mapping,
    field: &str,
    required: &[String],
) -> Result<Vec<DataModelProperty>, FieldIssue> {
    let mut properties = Vec::new();
    for (raw_key, raw_value) in entries {
        let key_name = raw_key.as_str().ok_or_else(|| {
            FieldIssue::new(
                format!("{field}.properties"),
                "Property keys must be strings",
            )
        })?;
        if !is_valid_json_property_key(key_name) {
            return Err(FieldIssue::new(
                format!("{field}.properties"),
                "Property key must be non-empty and contain no control characters",
            ));
        }
        properties.push(property_from_value(
            key_name,
            raw_value,
            &format!("{field}.properties.{key_name}"),
            required.iter().any(|item| item == key_name),
        )?);
    }
    Ok(properties)
}

fn property_from_value(
    key_name: &str,
    value: &Value,
    field: &str,
    required: bool,
) -> Result<DataModelProperty, FieldIssue> {
    let mapping = value
        .as_mapping()
        .ok_or_else(|| FieldIssue::new(field, "Property schema must be a mapping"))?;
    reject_unknown_schema_keys(mapping, field, true)?;
    let description = optional_string(mapping, field, "description")?;
    let mock_hint = optional_string(mapping, field, "mockHint")?;
    let example = mapping_get(mapping, "example")
        .map(yaml_to_json)
        .transpose()?;
    let mut schema_mapping = mapping.clone();
    schema_mapping.remove(key("description"));
    schema_mapping.remove(key("example"));
    schema_mapping.remove(key("mockHint"));
    Ok(DataModelProperty {
        key: key_name.to_owned(),
        schema: schema_from_value(&Value::Mapping(schema_mapping), field)?,
        description,
        example,
        mock_hint,
        required,
    })
}

fn properties_to_value(properties: &[DataModelProperty]) -> Value {
    let mut mapping = Mapping::new();
    for property in properties {
        let mut value = schema_to_value(&property.schema);
        if let Value::Mapping(schema) = &mut value {
            if let Some(description) = &property.description {
                schema.insert(key("description"), Value::String(description.clone()));
            }
            if let Some(example) = &property.example {
                schema.insert(key("example"), json_to_yaml(example));
            }
            if let Some(mock_hint) = &property.mock_hint {
                schema.insert(key("mockHint"), Value::String(mock_hint.clone()));
            }
        }
        mapping.insert(Value::String(property.key.clone()), value);
    }
    Value::Mapping(mapping)
}

fn schema_array(value: &Value, field: &str) -> Result<Vec<JsonSchema>, FieldIssue> {
    let items = value
        .as_sequence()
        .ok_or_else(|| FieldIssue::new(field, "Combinator value must be an array of schemas"))?;
    items
        .iter()
        .enumerate()
        .map(|(index, item)| schema_from_value(item, &format!("{field}[{index}]")))
        .collect()
}

fn reject_combinator_conflict(
    mapping: &Mapping,
    field: &str,
    key_name: &str,
) -> Result<(), FieldIssue> {
    for other in ["type", "$ref", "oneOf", "allOf"] {
        if other != key_name && mapping_get(mapping, other).is_some() {
            return Err(FieldIssue::new(
                field,
                format!("{key_name} cannot be combined with {other}"),
            ));
        }
    }
    if mapping.len() != 1 {
        return Err(FieldIssue::new(
            field,
            format!("{key_name} schema must not include extra keys"),
        ));
    }
    Ok(())
}

fn reject_unknown_schema_keys(
    mapping: &Mapping,
    field: &str,
    property: bool,
) -> Result<(), FieldIssue> {
    for raw_key in mapping.keys() {
        let Some(name) = raw_key.as_str() else {
            return Err(FieldIssue::new(field, "JSON Schema keys must be strings"));
        };
        let allowed = matches!(
            name,
            "type"
                | "pattern"
                | "minLength"
                | "maxLength"
                | "enum"
                | "minimum"
                | "maximum"
                | "multipleOf"
                | "items"
                | "minItems"
                | "maxItems"
                | "properties"
                | "required"
                | "additionalProperties"
                | "$ref"
                | "oneOf"
                | "allOf"
        ) || (property && matches!(name, "description" | "example" | "mockHint"));
        if !allowed {
            return Err(FieldIssue::new(
                format!("{field}.{name}"),
                "Unknown or unsupported JSON Schema keyword",
            ));
        }
    }
    Ok(())
}

fn reject_extra_typed_keys(
    mapping: &Mapping,
    field: &str,
    allowed: &[&str],
) -> Result<(), FieldIssue> {
    for raw_key in mapping.keys() {
        let Some(name) = raw_key.as_str() else {
            return Err(FieldIssue::new(field, "JSON Schema keys must be strings"));
        };
        if !allowed.contains(&name) {
            return Err(FieldIssue::new(
                format!("{field}.{name}"),
                "Keyword is not valid for this JSON Schema type",
            ));
        }
    }
    Ok(())
}

fn mapping_get<'a>(mapping: &'a Mapping, name: &str) -> Option<&'a Value> {
    mapping.get(key(name))
}

fn key(name: &str) -> Value {
    Value::String(name.to_owned())
}

fn optional_string(
    mapping: &Mapping,
    field: &str,
    name: &str,
) -> Result<Option<String>, FieldIssue> {
    match mapping_get(mapping, name) {
        None => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(FieldIssue::new(
            format!("{field}.{name}"),
            format!("{name} must be a string"),
        )),
    }
}

fn optional_u64(mapping: &Mapping, field: &str, name: &str) -> Result<Option<u64>, FieldIssue> {
    match mapping_get(mapping, name) {
        None => Ok(None),
        Some(value) => value.as_u64().map(Some).ok_or_else(|| {
            FieldIssue::new(
                format!("{field}.{name}"),
                format!("{name} must be a non-negative integer"),
            )
        }),
    }
}

fn optional_i64(mapping: &Mapping, field: &str, name: &str) -> Result<Option<i64>, FieldIssue> {
    match mapping_get(mapping, name) {
        None => Ok(None),
        Some(value) => value.as_i64().map(Some).ok_or_else(|| {
            FieldIssue::new(
                format!("{field}.{name}"),
                format!("{name} must be an integer"),
            )
        }),
    }
}

fn optional_f64(mapping: &Mapping, field: &str, name: &str) -> Result<Option<f64>, FieldIssue> {
    match mapping_get(mapping, name) {
        None => Ok(None),
        Some(value) => value.as_f64().map(Some).ok_or_else(|| {
            FieldIssue::new(
                format!("{field}.{name}"),
                format!("{name} must be a number"),
            )
        }),
    }
}

fn optional_string_array(
    mapping: &Mapping,
    field: &str,
    name: &str,
) -> Result<Option<Vec<String>>, FieldIssue> {
    match mapping_get(mapping, name) {
        None => Ok(None),
        Some(Value::Sequence(items)) => {
            let mut values = Vec::with_capacity(items.len());
            for (index, item) in items.iter().enumerate() {
                let Some(text) = item.as_str() else {
                    return Err(FieldIssue::new(
                        format!("{field}.{name}[{index}]"),
                        format!("{name} items must be strings"),
                    ));
                };
                values.push(text.to_owned());
            }
            Ok(Some(values))
        }
        Some(_) => Err(FieldIssue::new(
            format!("{field}.{name}"),
            format!("{name} must be an array of strings"),
        )),
    }
}

fn insert_opt_string(mapping: &mut Mapping, name: &str, value: &Option<String>) {
    if let Some(value) = value {
        mapping.insert(key(name), Value::String(value.clone()));
    }
}

fn insert_opt_u64(mapping: &mut Mapping, name: &str, value: Option<u64>) {
    if let Some(value) = value {
        mapping.insert(key(name), Value::Number(value.into()));
    }
}

fn insert_opt_i64(mapping: &mut Mapping, name: &str, value: Option<i64>) {
    if let Some(value) = value {
        mapping.insert(key(name), Value::Number(value.into()));
    }
}

fn insert_opt_f64(mapping: &mut Mapping, name: &str, value: Option<f64>) {
    if let Some(value) = value {
        mapping.insert(key(name), yaml_f64(value));
    }
}

fn yaml_f64(value: f64) -> Value {
    serde_yaml_ng::to_value(value).unwrap_or(Value::Null)
}

pub(super) fn yaml_to_json(value: &Value) -> Result<serde_json::Value, FieldIssue> {
    serde_json::to_value(value)
        .map_err(|_| FieldIssue::new("value", "Example value is not valid JSON"))
}

pub(super) fn json_to_yaml(value: &serde_json::Value) -> Value {
    serde_yaml_ng::to_value(value).unwrap_or(Value::Null)
}
