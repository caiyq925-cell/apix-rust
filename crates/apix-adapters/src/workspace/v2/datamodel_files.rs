//! Strict YAML file models for v2 DataModel and Endpoint response map files.

use apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2;
use apix_core::domain::{
    error_codes, validate_datamodel_v2, validate_response_map_v2, AppError, DataExample,
    DataModelId, DataModelV2, EndpointId, EndpointResponseEntry, EndpointResponseMapV2, FieldIssue,
    JsonSchema,
};
use serde::{Deserialize, Serialize};
use serde_yaml_ng::Value;

use super::datamodel_schema::{json_to_yaml, schema_from_value, schema_to_value, yaml_to_json};
use super::request_files::MetadataFileV2;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct DataExampleFileV2 {
    pub(super) label: String,
    pub(super) value: Value,
}

impl DataExampleFileV2 {
    fn from_domain(example: &DataExample) -> Self {
        Self {
            label: example.label.clone(),
            value: json_to_yaml(&example.value),
        }
    }

    fn into_domain(self, field: &str) -> Result<DataExample, AppError> {
        Ok(DataExample {
            label: self.label,
            value: yaml_to_json(&self.value).map_err(|issue| {
                AppError::storage_with_issues(
                    "Stored example value is invalid",
                    vec![FieldIssue::new(format!("{field}.value"), issue.message)],
                )
            })?,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct DataModelFileV2 {
    pub(super) format_version: u32,
    pub(super) id: String,
    pub(super) revision: String,
    pub(super) name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) description: Option<String>,
    pub(super) schema: Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) examples: Vec<DataExampleFileV2>,
    #[serde(default, skip_serializing_if = "MetadataFileV2::is_empty")]
    pub(super) metadata: MetadataFileV2,
}

impl DataModelFileV2 {
    pub(super) fn parse(raw: &str) -> Result<Self, AppError> {
        serde_yaml_ng::from_str(raw)
            .map_err(|_| AppError::storage("DataModel file is not valid YAML"))
    }

    pub(super) fn to_yaml(&self) -> Result<String, AppError> {
        serde_yaml_ng::to_string(self)
            .map_err(|_| AppError::storage("Failed to serialize DataModel file"))
    }

    pub(super) fn from_domain(model: &DataModelV2) -> Self {
        Self {
            format_version: WORKSPACE_FORMAT_VERSION_V2,
            id: model.id.0.clone(),
            revision: model.revision.clone(),
            name: model.name.clone(),
            description: model.description.clone(),
            schema: schema_to_value(&model.schema),
            examples: model
                .examples
                .iter()
                .map(DataExampleFileV2::from_domain)
                .collect(),
            metadata: MetadataFileV2::from_domain(&model.metadata),
        }
    }

    pub(super) fn into_domain(self) -> Result<DataModelV2, AppError> {
        if self.format_version != WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "DataModel file formatVersion is not supported",
                false,
            ));
        }
        let schema = schema_from_value(&self.schema, "schema").map_err(|issue| {
            AppError::storage_with_issues("Stored DataModel file is invalid", vec![issue])
        })?;
        let mut examples = Vec::with_capacity(self.examples.len());
        for (index, example) in self.examples.into_iter().enumerate() {
            examples.push(example.into_domain(&format!("examples[{index}]"))?);
        }
        let model = DataModelV2 {
            id: DataModelId(self.id),
            revision: self.revision,
            name: self.name,
            description: self.description,
            schema,
            examples,
            metadata: self.metadata.into_domain()?,
        };
        let issues = validate_datamodel_v2(&model);
        if !issues.is_empty() {
            return Err(AppError::storage_with_issues(
                "Stored DataModel file is invalid",
                issues,
            ));
        }
        Ok(model)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EndpointResponseEntryFileV2 {
    pub(super) status_code: Vec<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) headers_schema: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) body_schema: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) examples: Vec<DataExampleFileV2>,
}

impl EndpointResponseEntryFileV2 {
    fn from_domain(entry: &EndpointResponseEntry) -> Self {
        Self {
            status_code: entry.status_code.clone(),
            headers_schema: optional_schema_value(&entry.headers_schema),
            body_schema: optional_schema_value(&entry.body_schema),
            description: entry.description.clone(),
            examples: entry
                .examples
                .iter()
                .map(DataExampleFileV2::from_domain)
                .collect(),
        }
    }

    fn into_domain(self, field: &str) -> Result<EndpointResponseEntry, AppError> {
        let mut examples = Vec::with_capacity(self.examples.len());
        for (index, example) in self.examples.into_iter().enumerate() {
            examples.push(example.into_domain(&format!("{field}.examples[{index}]"))?);
        }
        Ok(EndpointResponseEntry {
            status_code: self.status_code,
            headers_schema: parse_optional_schema(
                self.headers_schema,
                &format!("{field}.headersSchema"),
            )?,
            body_schema: parse_optional_schema(self.body_schema, &format!("{field}.bodySchema"))?,
            description: self.description,
            examples,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EndpointResponseMapFileV2 {
    pub(super) format_version: u32,
    pub(super) endpoint_id: String,
    pub(super) revision: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) responses: Vec<EndpointResponseEntryFileV2>,
}

impl EndpointResponseMapFileV2 {
    pub(super) fn parse(raw: &str) -> Result<Self, AppError> {
        serde_yaml_ng::from_str(raw)
            .map_err(|_| AppError::storage("Response map file is not valid YAML"))
    }

    pub(super) fn to_yaml(&self) -> Result<String, AppError> {
        serde_yaml_ng::to_string(self)
            .map_err(|_| AppError::storage("Failed to serialize response map file"))
    }

    pub(super) fn from_domain(map: &EndpointResponseMapV2) -> Self {
        Self {
            format_version: WORKSPACE_FORMAT_VERSION_V2,
            endpoint_id: map.endpoint_id.0.clone(),
            revision: map.revision.clone(),
            responses: map
                .responses
                .iter()
                .map(EndpointResponseEntryFileV2::from_domain)
                .collect(),
        }
    }

    pub(super) fn into_domain(self) -> Result<EndpointResponseMapV2, AppError> {
        if self.format_version != WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Response map file formatVersion is not supported",
                false,
            ));
        }
        let mut responses = Vec::with_capacity(self.responses.len());
        for (index, entry) in self.responses.into_iter().enumerate() {
            responses.push(entry.into_domain(&format!("responses[{index}]"))?);
        }
        let map = EndpointResponseMapV2 {
            endpoint_id: EndpointId(self.endpoint_id),
            revision: self.revision,
            responses,
        };
        let issues = validate_response_map_v2(&map);
        if !issues.is_empty() {
            return Err(AppError::storage_with_issues(
                "Stored response map file is invalid",
                issues,
            ));
        }
        Ok(map)
    }
}

fn optional_schema_value(schema: &JsonSchema) -> Option<Value> {
    if schema.is_null() {
        None
    } else {
        Some(schema_to_value(schema))
    }
}

fn parse_optional_schema(value: Option<Value>, field: &str) -> Result<JsonSchema, AppError> {
    match value {
        None => Ok(JsonSchema::Null),
        Some(value) => schema_from_value(&value, field).map_err(|issue| {
            AppError::storage_with_issues("Stored response map file is invalid", vec![issue])
        }),
    }
}
