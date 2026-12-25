//! Endpoint folder tree, override, effective and load contract DTOs.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointFolderUpdateParams {
    pub collection_id: String,
    pub folder: EndpointFolderDto,
    pub base_tree_revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointFolderDeleteParams {
    pub collection_id: String,
    pub folder_id: String,
    pub base_tree_revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointFolderLoadParams {
    pub collection_id: String,
    pub folder_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EndpointVariablesOverride {
    Inherit,
    Clear,
    Set { value: Vec<KeyValue> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EndpointScriptSlotOverride {
    Inherit,
    Clear,
    Set { value: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointScriptsOverrideDto {
    pub pre_request: EndpointScriptSlotOverride,
    pub post_response: EndpointScriptSlotOverride,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EndpointScriptsOverride {
    Inherit,
    Clear,
    Set { value: EndpointScriptsOverrideDto },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EndpointNetworkOverride {
    Inherit,
    Clear,
    Set { value: RequestNetwork },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EndpointTimeoutOverride {
    Inherit,
    Clear,
    Set { value: DecimalU64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EndpointNodeDto {
    Folder {
        id: String,
        name: String,
        auth_mode: AuthMode,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        auth_ref: Option<String>,
        variables: EndpointVariablesOverride,
        scripts: EndpointScriptsOverride,
        network: EndpointNetworkOverride,
        timeout_ms: EndpointTimeoutOverride,
        children: Vec<EndpointNodeDto>,
    },
    Endpoint {
        endpoint_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointFolderDto {
    pub id: String,
    pub name: String,
    pub auth_mode: AuthMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub auth_ref: Option<String>,
    pub variables: EndpointVariablesOverride,
    pub scripts: EndpointScriptsOverride,
    pub network: EndpointNetworkOverride,
    pub timeout_ms: EndpointTimeoutOverride,
    #[serde(default)]
    pub children: Vec<EndpointNodeDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum EndpointTreeNodeSummary {
    Folder {
        id: String,
        name: String,
        children: Vec<EndpointTreeNodeSummary>,
    },
    Endpoint {
        endpoint_id: String,
        name: String,
        method: String,
        path: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointTreeSummary {
    pub collection_id: String,
    pub revision: String,
    pub nodes: Vec<EndpointTreeNodeSummary>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum EffectiveEndpointAuthSource {
    Endpoint,
    Folder,
    Collection,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EffectiveEndpointAuthDto {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub auth_id: Option<String>,
    pub source: EffectiveEndpointAuthSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EffectiveEndpointDto {
    pub auth: EffectiveEndpointAuthDto,
    pub variables: Vec<KeyValue>,
    pub scripts: EndpointScriptsDto,
    pub execution: EndpointExecutionDto,
    pub network_settings: NetworkSettings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EndpointLoadResponse {
    pub endpoint: EndpointDto,
    pub effective: EffectiveEndpointDto,
}
