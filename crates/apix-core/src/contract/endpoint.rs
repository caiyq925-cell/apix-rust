//! Endpoint/Operation contract DTOs and command constants (formatVersion 2 endpoint layer).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{
    AuthMode, BodyKind, DecimalU64, ImportSourceDto, KeyValue, MultipartField, RequestNetwork,
};
use crate::domain;

pub const ENDPOINT_LIST_COMMAND: &str = "endpoint_list";
pub const ENDPOINT_LOAD_COMMAND: &str = "endpoint_load";
pub const ENDPOINT_CREATE_COMMAND: &str = "endpoint_create";
pub const ENDPOINT_UPDATE_COMMAND: &str = "endpoint_update";
pub const ENDPOINT_DELETE_COMMAND: &str = "endpoint_delete";
pub const ENDPOINT_FOLDER_CREATE_COMMAND: &str = "endpoint_folder_create";
pub const ENDPOINT_FOLDER_UPDATE_COMMAND: &str = "endpoint_folder_update";
pub const ENDPOINT_FOLDER_DELETE_COMMAND: &str = "endpoint_folder_delete";
pub const ENDPOINT_FOLDER_LOAD_COMMAND: &str = "endpoint_folder_load";

pub const ENDPOINT_NOT_FOUND_ERROR_CODE: &str = domain::ENDPOINT_NOT_FOUND;
pub const ENDPOINT_FOLDER_NOT_FOUND_ERROR_CODE: &str = domain::ENDPOINT_FOLDER_NOT_FOUND;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum ProtocolType {
    Http,
    WebSocket,
    Graphql,
    Grpc,
    Sse,
    Mqtt,
    Tcp,
    Udp,
    Soap,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointAuthEnvelopeDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mode: Option<AuthMode>,
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    #[ts(rename = "ref")]
    #[ts(optional)]
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointScriptsDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pre_request: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub post_response: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointExecutionDto {
    pub timeout_ms: DecimalU64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub network: Option<RequestNetwork>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointHttpExtensionDto {
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    #[serde(default)]
    pub form_fields: Vec<KeyValue>,
    #[serde(default)]
    pub path_params: Vec<KeyValue>,
    #[serde(default)]
    pub multipart_fields: Vec<MultipartField>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub body_file_name: Option<String>,
    #[serde(default)]
    pub graphql_variables: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub graphql_operation_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointOperationDto {
    pub protocol: ProtocolType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub auth: Option<EndpointAuthEnvelopeDto>,
    #[serde(default)]
    pub variables: Vec<KeyValue>,
    #[serde(default)]
    pub scripts: EndpointScriptsDto,
    pub execution: EndpointExecutionDto,
    pub extension: EndpointHttpExtensionDto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum EndpointUpdatedBy {
    User,
    Agent,
    Import,
    Mcp,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointMetadataDto {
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointDto {
    pub id: String,
    pub revision: String,
    pub name: String,
    pub protocol: ProtocolType,
    pub path: String,
    #[serde(default)]
    pub params: Vec<KeyValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub metadata: EndpointMetadataDto,
    pub operation: EndpointOperationDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointDraftDto {
    pub name: String,
    pub protocol: ProtocolType,
    pub path: String,
    #[serde(default)]
    pub params: Vec<KeyValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub description: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub metadata: EndpointMetadataDto,
    pub operation: EndpointOperationDto,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointSummary {
    pub id: String,
    pub name: String,
    pub method: String,
    pub path: String,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointListParams {
    pub collection_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointListResponse {
    pub collection_id: String,
    pub tree_revision: Option<String>,
    pub endpoints: Vec<EndpointSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointLoadParams {
    pub collection_id: String,
    pub endpoint_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointCreateParams {
    pub collection_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub parent_folder_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub index: Option<usize>,
    pub draft: EndpointDraftDto,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub base_tree_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointUpdateParams {
    pub collection_id: String,
    pub endpoint: EndpointDto,
    pub base_endpoint_revision: String,
    pub base_tree_revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointDeleteParams {
    pub collection_id: String,
    pub endpoint_id: String,
    pub base_tree_revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointFolderCreateParams {
    pub collection_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub parent_folder_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub index: Option<usize>,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub base_tree_revision: Option<String>,
}
