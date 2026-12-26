//! Domain conversions for DataModel metadata and examples. JSON Schema objects are
//! converted at the adapter boundary so S1 schema conversion stays the single source.

use super::{
    DataExampleDto, DataModelDraftDto, DataModelDto, DataModelMetadataDto, DataModelSummary,
    EndpointResponseEntryDto, EndpointResponseMapDraftDto, EndpointResponseMapDto,
    ResponseMapValidateResponse, ResponseValidationIssueDto, ResponseValidationTarget as TargetDto,
};
use crate::domain::{
    DataExample, DataModelDraft, DataModelV2, EndpointId, EndpointResponseEntry,
    EndpointResponseMapDraft, EndpointResponseMapV2, JsonSchema, MetadataV2,
    ResponseInstanceValidation, ResponseValidationTarget,
};

impl From<MetadataV2> for DataModelMetadataDto {
    fn from(value: MetadataV2) -> Self {
        Self {
            tags: value.tags,
            source: value.source.map(Into::into),
            operation_key: value.operation_key,
            created_at: value.created_at,
            updated_at: value.updated_at,
            updated_by: value.updated_by.map(Into::into),
        }
    }
}

impl From<DataModelMetadataDto> for MetadataV2 {
    fn from(value: DataModelMetadataDto) -> Self {
        Self {
            tags: value.tags,
            source: value
                .source
                .map(|source| crate::domain::ImportSource::new(source.kind.into(), source.key)),
            operation_key: value.operation_key,
            created_at: value.created_at,
            updated_at: value.updated_at,
            updated_by: value.updated_by.map(Into::into),
        }
    }
}

impl From<&DataModelV2> for DataModelSummary {
    fn from(value: &DataModelV2) -> Self {
        Self {
            id: value.id.0.clone(),
            name: value.name.clone(),
            revision: value.revision.clone(),
        }
    }
}

pub fn data_example_to_dto(example: &DataExample) -> DataExampleDto {
    DataExampleDto {
        label: example.label.clone(),
        value: example.value.clone(),
    }
}

pub fn data_example_from_dto(example: DataExampleDto) -> DataExample {
    DataExample {
        label: example.label,
        value: example.value,
    }
}

pub fn datamodel_to_dto(model: DataModelV2, schema: serde_json::Value) -> DataModelDto {
    DataModelDto {
        id: model.id.0,
        revision: model.revision,
        name: model.name,
        description: model.description,
        schema,
        examples: model.examples.iter().map(data_example_to_dto).collect(),
        metadata: model.metadata.into(),
    }
}

pub fn datamodel_from_dto(dto: DataModelDto, schema: JsonSchema) -> DataModelV2 {
    DataModelV2 {
        id: crate::domain::DataModelId(dto.id),
        revision: dto.revision,
        name: dto.name,
        description: dto.description,
        schema,
        examples: dto
            .examples
            .into_iter()
            .map(data_example_from_dto)
            .collect(),
        metadata: dto.metadata.into(),
    }
}

pub fn datamodel_draft_from_dto(dto: DataModelDraftDto, schema: JsonSchema) -> DataModelDraft {
    DataModelDraft {
        name: dto.name,
        description: dto.description,
        schema,
        examples: dto
            .examples
            .into_iter()
            .map(data_example_from_dto)
            .collect(),
        metadata: dto.metadata.into(),
    }
}

pub fn response_entry_to_dto(
    entry: &EndpointResponseEntry,
    headers_schema: serde_json::Value,
    body_schema: serde_json::Value,
) -> EndpointResponseEntryDto {
    EndpointResponseEntryDto {
        status_code: entry.status_code.clone(),
        headers_schema,
        body_schema,
        description: entry.description.clone(),
        examples: entry.examples.iter().map(data_example_to_dto).collect(),
    }
}

pub fn response_entry_from_dto(
    dto: EndpointResponseEntryDto,
    headers_schema: JsonSchema,
    body_schema: JsonSchema,
) -> EndpointResponseEntry {
    EndpointResponseEntry {
        status_code: dto.status_code,
        headers_schema,
        body_schema,
        description: dto.description,
        examples: dto
            .examples
            .into_iter()
            .map(data_example_from_dto)
            .collect(),
    }
}

pub fn response_map_to_dto(
    map: EndpointResponseMapV2,
    responses: Vec<EndpointResponseEntryDto>,
) -> EndpointResponseMapDto {
    EndpointResponseMapDto {
        endpoint_id: map.endpoint_id.0,
        revision: map.revision,
        responses,
    }
}

pub fn response_map_from_dto(
    dto: EndpointResponseMapDto,
    responses: Vec<EndpointResponseEntry>,
) -> EndpointResponseMapV2 {
    EndpointResponseMapV2 {
        endpoint_id: EndpointId(dto.endpoint_id),
        revision: dto.revision,
        responses,
    }
}

pub fn response_map_draft_from_dto(
    dto: EndpointResponseMapDraftDto,
    responses: Vec<EndpointResponseEntry>,
) -> EndpointResponseMapDraft {
    let _ = dto;
    EndpointResponseMapDraft { responses }
}

pub fn response_validation_to_dto(
    result: ResponseInstanceValidation,
) -> ResponseMapValidateResponse {
    ResponseMapValidateResponse {
        passed: result.passed,
        status_code: result.status_code,
        matched_entry_index: result.matched_entry_index,
        issues: result
            .issues
            .into_iter()
            .map(|issue| ResponseValidationIssueDto {
                target: match issue.target {
                    ResponseValidationTarget::Status => TargetDto::Status,
                    ResponseValidationTarget::Headers => TargetDto::Headers,
                    ResponseValidationTarget::Body => TargetDto::Body,
                    ResponseValidationTarget::Contract => TargetDto::Contract,
                },
                path: issue.path,
                message: issue.message,
            })
            .collect(),
    }
}
