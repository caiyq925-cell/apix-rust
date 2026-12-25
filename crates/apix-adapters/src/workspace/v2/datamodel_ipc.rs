//! JSON Schema object conversion for IPC, reusing the S1 YAML schema converter.

use apix_core::domain::{AppError, FieldIssue, JsonSchema};
use serde_json::Value;

use super::datamodel_schema::{json_to_yaml, schema_from_value, schema_to_value, yaml_to_json};

pub fn schema_to_ipc(schema: &JsonSchema) -> Result<Value, AppError> {
    yaml_to_json(&schema_to_value(schema)).map_err(|issue| {
        AppError::storage_with_issues("JSON Schema could not be encoded", vec![issue])
    })
}

pub fn schema_from_ipc(value: &Value, field: &str) -> Result<JsonSchema, AppError> {
    schema_from_value(&json_to_yaml(value), field).map_err(|issue| {
        AppError::validation(
            "JSON Schema is invalid",
            vec![FieldIssue::new(issue.field, issue.message)],
        )
    })
}
