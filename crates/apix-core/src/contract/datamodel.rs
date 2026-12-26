//! DataModel and ResponseMap IPC DTOs. JSON Schema fields use standard JSON Schema objects.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ts_rs::TS;

use super::{EndpointUpdatedBy, ImportSourceDto};
use crate::domain;

pub const DATAMODEL_NOT_FOUND_ERROR_CODE: &str = domain::DATAMODEL_NOT_FOUND;
pub const RESPONSE_MAP_NOT_FOUND_ERROR_CODE: &str = domain::RESPONSE_MAP_NOT_FOUND;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataExampleDto {
    pub label: String,
    pub value: Value,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataModelMetadataDto {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<ImportSourceDto>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub operation_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub created_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub updated_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub updated_by: Option<EndpointUpdatedBy>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataModelDto {
    pub id: String,
    pub revision: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    pub schema: Value,
    #[serde(default)]
    pub examples: Vec<DataExampleDto>,
    #[serde(default)]
    pub metadata: DataModelMetadataDto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataModelDraftDto {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    pub schema: Value,
    #[serde(default)]
    pub examples: Vec<DataExampleDto>,
    #[serde(default)]
    pub metadata: DataModelMetadataDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataModelSummary {
    pub id: String,
    pub name: String,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataModelListParams {
    pub collection_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataModelListResponse {
    pub collection_id: String,
    pub datamodels: Vec<DataModelSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataModelLoadParams {
    pub datamodel_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataModelCreateParams {
    pub collection_id: String,
    pub draft: DataModelDraftDto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataModelUpdateParams {
    pub datamodel: DataModelDto,
    pub base_revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataModelDeleteParams {
    pub datamodel_id: String,
    pub base_revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DataModelDeleteResponse {
    pub datamodel_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointResponseEntryDto {
    pub status_code: Vec<u16>,
    pub headers_schema: Value,
    pub body_schema: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    #[serde(default)]
    pub examples: Vec<DataExampleDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointResponseMapDto {
    pub endpoint_id: String,
    pub revision: String,
    pub responses: Vec<EndpointResponseEntryDto>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointResponseMapDraftDto {
    pub responses: Vec<EndpointResponseEntryDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ResponseMapLoadParams {
    pub collection_id: String,
    pub endpoint_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ResponseMapCreateParams {
    pub collection_id: String,
    pub endpoint_id: String,
    pub draft: EndpointResponseMapDraftDto,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ResponseMapUpdateParams {
    pub collection_id: String,
    pub response_map: EndpointResponseMapDto,
    pub base_revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ResponseMapDeleteParams {
    pub collection_id: String,
    pub endpoint_id: String,
    pub base_revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ResponseMapDeleteResponse {
    pub collection_id: String,
    pub endpoint_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ResponseMapValidateParams {
    pub collection_id: String,
    pub endpoint_id: String,
    pub status_code: u16,
    pub headers_json: String,
    pub body_json: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ResponseValidationTarget {
    Status,
    Headers,
    Body,
    Contract,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ResponseValidationIssueDto {
    pub target: ResponseValidationTarget,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ResponseMapValidateResponse {
    pub passed: bool,
    pub status_code: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub matched_entry_index: Option<usize>,
    pub issues: Vec<ResponseValidationIssueDto>,
}
