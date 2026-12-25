//! JSON Schema draft 2020-12 subset used by DataModel and response maps.

/// Named example embedded on a DataModel or response entry. `value` is stored, not executed.
#[derive(Debug, Clone, PartialEq)]
pub struct DataExample {
    pub label: String,
    pub value: serde_json::Value,
}

/// Ordered object property. `required` mirrors the parent `required` array and is omitted on disk.
#[derive(Debug, Clone, PartialEq)]
pub struct DataModelProperty {
    pub key: String,
    pub schema: JsonSchema,
    pub description: Option<String>,
    pub example: Option<serde_json::Value>,
    pub mock_hint: Option<String>,
    pub required: bool,
}

/// Frozen JSON Schema subset. Persistence uses standard JSON Schema object keys.
#[derive(Debug, Clone, PartialEq)]
pub enum JsonSchema {
    String_ {
        pattern: Option<String>,
        min_length: Option<u64>,
        max_length: Option<u64>,
        enum_: Option<Vec<String>>,
    },
    Number_ {
        minimum: Option<f64>,
        maximum: Option<f64>,
        multiple_of: Option<f64>,
    },
    Integer_ {
        minimum: Option<i64>,
        maximum: Option<i64>,
        multiple_of: Option<i64>,
    },
    Boolean,
    Array_ {
        items: Box<JsonSchema>,
        min_items: Option<u64>,
        max_items: Option<u64>,
    },
    Object_ {
        properties: Vec<DataModelProperty>,
        required: Vec<String>,
        additional_properties: bool,
    },
    Ref_ {
        path: String,
    },
    OneOf {
        variants: Vec<JsonSchema>,
    },
    AllOf {
        all_of: Vec<JsonSchema>,
    },
    Null,
}

impl JsonSchema {
    pub fn string() -> Self {
        Self::String_ {
            pattern: None,
            min_length: None,
            max_length: None,
            enum_: None,
        }
    }

    pub fn object(properties: Vec<DataModelProperty>, required: Vec<String>) -> Self {
        Self::Object_ {
            properties,
            required,
            additional_properties: true,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    pub fn is_object(&self) -> bool {
        matches!(self, Self::Object_ { .. })
    }
}

/// Collects every `$ref` path in document order.
pub fn collect_schema_refs(schema: &JsonSchema, out: &mut Vec<String>) {
    match schema {
        JsonSchema::Ref_ { path } => out.push(path.clone()),
        JsonSchema::Array_ { items, .. } => collect_schema_refs(items, out),
        JsonSchema::Object_ { properties, .. } => {
            for property in properties {
                collect_schema_refs(&property.schema, out);
            }
        }
        JsonSchema::OneOf { variants } => {
            for variant in variants {
                collect_schema_refs(variant, out);
            }
        }
        JsonSchema::AllOf { all_of } => {
            for item in all_of {
                collect_schema_refs(item, out);
            }
        }
        JsonSchema::String_ { .. }
        | JsonSchema::Number_ { .. }
        | JsonSchema::Integer_ { .. }
        | JsonSchema::Boolean
        | JsonSchema::Null => {}
    }
}

pub fn is_valid_json_property_key(key: &str) -> bool {
    !key.is_empty() && !key.chars().any(char::is_control)
}

pub fn schema_depth(schema: &JsonSchema) -> usize {
    match schema {
        JsonSchema::Array_ { items, .. } => 1 + schema_depth(items),
        JsonSchema::Object_ { properties, .. } => {
            1 + properties
                .iter()
                .map(|property| schema_depth(&property.schema))
                .max()
                .unwrap_or(0)
        }
        JsonSchema::OneOf { variants } => 1 + variants.iter().map(schema_depth).max().unwrap_or(0),
        JsonSchema::AllOf { all_of } => 1 + all_of.iter().map(schema_depth).max().unwrap_or(0),
        JsonSchema::String_ { .. }
        | JsonSchema::Number_ { .. }
        | JsonSchema::Integer_ { .. }
        | JsonSchema::Boolean
        | JsonSchema::Ref_ { .. }
        | JsonSchema::Null => 1,
    }
}
