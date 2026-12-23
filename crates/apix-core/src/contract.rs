//! IPC contract. Rust owns the wire shape; TypeScript is generated from these types.
//! Wire rules: u64 values are canonical decimal strings, times are UTC RFC 3339 strings,
//! events use a single internally tagged union, and domain/contract conversion is explicit.

use std::collections::BTreeMap;
use std::fmt;

use base64::Engine as _;
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use ts_rs::{Config, TS};

use crate::application::Health;
use crate::domain;
use crate::domain::limits;
use crate::domain::FieldIssue;

pub const IPC_CONTRACT_VERSION: &str = "2";
pub use crate::domain::limits::WORKSPACE_FORMAT_VERSION;

pub const HEALTH_CHECK_COMMAND: &str = "health_check";
pub const WORKSPACE_OPEN_COMMAND: &str = "workspace_open";
pub const REQUEST_LOAD_COMMAND: &str = "request_load";
pub const REQUEST_SAVE_COMMAND: &str = "request_save";
pub const REQUEST_EXECUTE_COMMAND: &str = "request_execute";
pub const REQUEST_CANCEL_COMMAND: &str = "request_cancel";
pub const HISTORY_LIST_COMMAND: &str = "history_list";
pub const EXECUTION_READ_BODY_COMMAND: &str = "execution_read_body";
pub const ENVIRONMENT_LIST_COMMAND: &str = "environment_list";
pub const ENVIRONMENT_CREATE_COMMAND: &str = "environment_create";
pub const ENVIRONMENT_UPDATE_COMMAND: &str = "environment_update";
pub const ENVIRONMENT_DELETE_COMMAND: &str = "environment_delete";
pub const ENVIRONMENT_SET_ACTIVE_COMMAND: &str = "environment_set_active";
pub const ENVIRONMENT_SET_SECRET_COMMAND: &str = "environment_set_secret";
pub const ENVIRONMENT_CLEAR_SECRET_COMMAND: &str = "environment_clear_secret";
pub const AUTH_LIST_COMMAND: &str = "auth_list";
pub const AUTH_CREATE_COMMAND: &str = "auth_create";
pub const AUTH_UPDATE_COMMAND: &str = "auth_update";
pub const AUTH_DELETE_COMMAND: &str = "auth_delete";
pub const AUTH_SET_SECRET_COMMAND: &str = "auth_set_secret";
pub const AUTH_CLEAR_SECRET_COMMAND: &str = "auth_clear_secret";
pub const COLLECTION_CREATE_COMMAND: &str = "collection_create";
pub const COLLECTION_UPDATE_COMMAND: &str = "collection_update";
pub const COLLECTION_DELETE_COMMAND: &str = "collection_delete";
pub const FOLDER_CREATE_COMMAND: &str = "folder_create";
pub const FOLDER_UPDATE_COMMAND: &str = "folder_update";
pub const FOLDER_DELETE_COMMAND: &str = "folder_delete";
pub const TREE_MOVE_COMMAND: &str = "tree_move";
pub const REQUEST_DELETE_COMMAND: &str = "request_delete";
pub const EXAMPLE_LIST_COMMAND: &str = "example_list";
pub const EXAMPLE_LOAD_COMMAND: &str = "example_load";
pub const EXAMPLE_SAVE_COMMAND: &str = "example_save";
pub const EXAMPLE_DELETE_COMMAND: &str = "example_delete";

pub const PREVIEW_LIMIT_BYTES: u64 = limits::PREVIEW_LIMIT_BYTES as u64;
pub const PREVIEW_EVENT_MAX_BYTES: u64 = limits::PREVIEW_EVENT_MAX_BYTES as u64;
pub const BODY_PAGE_MAX_BYTES: u64 = limits::BODY_PAGE_MAX_BYTES;
pub const MAX_PATH_PARAMS: usize = limits::MAX_PATH_PARAMS;
pub const MAX_PATH_PARAM_VALUE_BYTES: usize = limits::MAX_PATH_PARAM_VALUE_BYTES;
pub const MAX_MULTIPART_FIELDS: usize = limits::MAX_MULTIPART_FIELDS;
pub const MAX_MULTIPART_TEXT_BYTES: usize = limits::MAX_MULTIPART_TEXT_BYTES;
pub const MAX_MULTIPART_FILE_BYTES: usize = limits::MAX_MULTIPART_FILE_BYTES;
pub const MAX_MULTIPART_TOTAL_FILE_BYTES: usize = limits::MAX_MULTIPART_TOTAL_FILE_BYTES;
pub const MAX_BINARY_BODY_BYTES: usize = limits::MAX_BINARY_BODY_BYTES;
pub const MAX_FILE_NAME_BYTES: usize = limits::MAX_FILE_NAME_BYTES;
pub const MAX_GRAPHQL_VARIABLES_BYTES: usize = limits::MAX_GRAPHQL_VARIABLES_BYTES;
pub const MAX_GRAPHQL_OPERATION_NAME_BYTES: usize = limits::MAX_GRAPHQL_OPERATION_NAME_BYTES;
pub const MAX_MULTIPART_KEY_BYTES: usize = limits::MAX_MULTIPART_KEY_BYTES;

/// Error codes that clients may special-case in addition to the M0-002 vocabulary. They are
/// carried in `ApiError.code` (a plain string) and do not alter the frozen DTO shape.
pub const WORKSPACE_LOCKED_ERROR_CODE: &str = domain::error_codes::WORKSPACE_LOCKED;
pub const TLS_ERROR_CODE: &str = domain::error_codes::TLS_ERROR;
pub const VARIABLE_UNRESOLVED_ERROR_CODE: &str = domain::error_codes::VARIABLE_UNRESOLVED;
pub const ENVIRONMENT_NOT_FOUND_ERROR_CODE: &str = domain::error_codes::ENVIRONMENT_NOT_FOUND;
pub const AUTH_NOT_FOUND_ERROR_CODE: &str = domain::error_codes::AUTH_NOT_FOUND;
pub const KEYCHAIN_UNAVAILABLE_ERROR_CODE: &str = domain::error_codes::KEYCHAIN_UNAVAILABLE;
pub const SECRET_NOT_FOUND_ERROR_CODE: &str = domain::error_codes::SECRET_NOT_FOUND;
pub const COLLECTION_NOT_FOUND_ERROR_CODE: &str = domain::error_codes::COLLECTION_NOT_FOUND;
pub const FOLDER_NOT_FOUND_ERROR_CODE: &str = domain::error_codes::FOLDER_NOT_FOUND;
pub const EXAMPLE_NOT_FOUND_ERROR_CODE: &str = domain::error_codes::EXAMPLE_NOT_FOUND;

/// Rust u64 encoded as a canonical decimal string; rejects overflow, signs, floats and integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[ts(type = "string")]
pub struct DecimalU64(pub u64);

impl DecimalU64 {
    pub fn get(self) -> u64 {
        self.0
    }
}

impl From<u64> for DecimalU64 {
    fn from(value: u64) -> Self {
        Self(value)
    }
}

impl fmt::Display for DecimalU64 {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimalU64Error {
    Empty,
    NonDigit,
    LeadingZero,
    Overflow,
}

impl fmt::Display for DecimalU64Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Empty => "decimal u64 string is empty",
            Self::NonDigit => "decimal u64 string contains a non-digit or sign",
            Self::LeadingZero => "decimal u64 string has a leading zero",
            Self::Overflow => "decimal u64 string exceeds u64::MAX",
        };
        formatter.write_str(text)
    }
}

impl std::error::Error for DecimalU64Error {}

pub fn parse_decimal_u64(raw: &str) -> Result<DecimalU64, DecimalU64Error> {
    if raw.is_empty() {
        return Err(DecimalU64Error::Empty);
    }
    if !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(DecimalU64Error::NonDigit);
    }
    if raw.len() > 1 && raw.starts_with('0') {
        return Err(DecimalU64Error::LeadingZero);
    }
    raw.parse::<u64>()
        .map(DecimalU64)
        .map_err(|_| DecimalU64Error::Overflow)
}

impl Serialize for DecimalU64 {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for DecimalU64 {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DecimalVisitor;

        impl Visitor<'_> for DecimalVisitor {
            type Value = DecimalU64;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a canonical decimal u64 encoded as a JSON string")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                parse_decimal_u64(value).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(DecimalVisitor)
    }
}

/// UTC RFC 3339 timestamp. Infallible conversion means parsing is done at the wire boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, TS)]
#[ts(type = "string")]
pub struct UtcTimestamp(domain::Timestamp);

impl UtcTimestamp {
    pub fn parse_rfc3339(raw: &str) -> Result<Self, domain::TimestampError> {
        Ok(Self(domain::Timestamp::parse_rfc3339(raw)?))
    }

    pub fn to_rfc3339(&self) -> String {
        self.0.to_rfc3339()
    }
}

impl From<domain::Timestamp> for UtcTimestamp {
    fn from(value: domain::Timestamp) -> Self {
        Self(value)
    }
}

impl From<UtcTimestamp> for domain::Timestamp {
    fn from(value: UtcTimestamp) -> Self {
        value.0
    }
}

impl Serialize for UtcTimestamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0.to_rfc3339())
    }
}

impl<'de> Deserialize<'de> for UtcTimestamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TimestampVisitor;

        impl Visitor<'_> for TimestampVisitor {
            type Value = UtcTimestamp;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an RFC 3339 timestamp string with an explicit offset")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                UtcTimestamp::parse_rfc3339(value).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(TimestampVisitor)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub struct ExecutionId(pub String);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct KeyValue {
    pub key: String,
    pub value: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum BodyKind {
    None,
    Json,
    Raw,
    FormUrlEncoded,
    Xml,
    Binary,
    Graphql,
    FormData,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum MultipartFieldKind {
    Text,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MultipartField {
    pub key: String,
    pub kind: MultipartFieldKind,
    pub value: String,
    #[serde(default)]
    pub file_name: Option<String>,
    #[serde(default)]
    pub content_type: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestDraft {
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    #[serde(default)]
    pub form_fields: Vec<KeyValue>,
    pub pre_request_script: Option<String>,
    pub post_response_script: Option<String>,
    pub timeout_ms: DecimalU64,
    pub base_revision: Option<String>,
    #[serde(default)]
    pub auth_ref: Option<String>,
    #[serde(default)]
    pub path_params: Vec<KeyValue>,
    #[serde(default)]
    pub multipart_fields: Vec<MultipartField>,
    #[serde(default)]
    pub body_file_name: Option<String>,
    #[serde(default)]
    pub graphql_variables: String,
    #[serde(default)]
    pub graphql_operation_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestDefinition {
    pub format_version: u32,
    pub id: String,
    pub revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    #[serde(default)]
    pub form_fields: Vec<KeyValue>,
    pub pre_request_script: Option<String>,
    pub post_response_script: Option<String>,
    pub timeout_ms: DecimalU64,
    #[serde(default)]
    pub auth_ref: Option<String>,
    #[serde(default)]
    pub path_params: Vec<KeyValue>,
    #[serde(default)]
    pub multipart_fields: Vec<MultipartField>,
    #[serde(default)]
    pub body_file_name: Option<String>,
    #[serde(default)]
    pub graphql_variables: String,
    #[serde(default)]
    pub graphql_operation_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestSummary {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    pub method: String,
    pub url: String,
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum CollectionNode {
    Folder {
        id: String,
        name: String,
        children: Vec<CollectionNode>,
    },
    Request {
        request_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CollectionSummary {
    pub id: String,
    pub name: String,
    pub revision: Option<String>,
    pub nodes: Vec<CollectionNode>,
    /// Compatibility projection derived from `nodes` (DFS preorder).
    pub request_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestPlacement {
    pub collection_id: String,
    pub parent_folder_id: Option<String>,
    pub index: Option<u32>,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceOpenResponse {
    pub workspace_id: String,
    pub workspace_name: String,
    pub format_version: u32,
    pub collections: Vec<CollectionSummary>,
    pub requests: Vec<RequestSummary>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub enum EnvironmentVariableKind {
    #[default]
    Plain,
    Secret,
}

/// Environment variable row on the wire. `plain` rows carry `value`; `secret` rows carry only
/// `secretRef` and the non-sensitive `secretConfigured` flag (never plaintext).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentVariable {
    pub key: String,
    pub enabled: bool,
    #[serde(default)]
    pub value_kind: EnvironmentVariableKind,
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub secret_ref: Option<String>,
    #[serde(default)]
    pub secret_configured: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Environment {
    pub id: String,
    pub name: String,
    pub revision: String,
    pub variables: Vec<EnvironmentVariable>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentListResponse {
    pub environments: Vec<Environment>,
    pub active_environment_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentCreateParams {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentUpdateParams {
    pub environment_id: String,
    pub name: String,
    pub variables: Vec<EnvironmentVariable>,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentDeleteParams {
    pub environment_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentSetActiveParams {
    pub environment_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentSetSecretParams {
    pub environment_id: String,
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentClearSecretParams {
    pub environment_id: String,
    pub key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AuthType {
    Bearer,
    Basic,
    ApiKey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ApiKeyLocation {
    Header,
    Query,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthConfig {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub auth_type: AuthType,
    pub revision: String,
    pub token_secret_ref: Option<String>,
    pub username: Option<String>,
    pub password_secret_ref: Option<String>,
    pub api_key_name: Option<String>,
    pub api_key_location: Option<ApiKeyLocation>,
    pub api_key_value_secret_ref: Option<String>,
    pub secret_configured: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthListResponse {
    pub auth_configs: Vec<AuthConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthCreateParams {
    pub name: String,
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub auth_type: AuthType,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub api_key_name: Option<String>,
    #[serde(default)]
    pub api_key_location: Option<ApiKeyLocation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthUpdateParams {
    pub auth_id: String,
    pub name: String,
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub auth_type: AuthType,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub api_key_name: Option<String>,
    #[serde(default)]
    pub api_key_location: Option<ApiKeyLocation>,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthDeleteParams {
    pub auth_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthSetSecretParams {
    pub auth_id: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthClearSecretParams {
    pub auth_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestLoadParams {
    pub request_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestSaveParams {
    pub draft: RequestDraft,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub placement: Option<RequestPlacement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestDeleteParams {
    pub request_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SavedExampleRequest {
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    pub form_fields: Vec<KeyValue>,
    pub pre_request_script: Option<String>,
    pub post_response_script: Option<String>,
    pub timeout_ms: DecimalU64,
    pub auth_ref: Option<String>,
    #[serde(default)]
    pub path_params: Vec<KeyValue>,
    #[serde(default)]
    pub multipart_fields: Vec<MultipartField>,
    #[serde(default)]
    pub body_file_name: Option<String>,
    #[serde(default)]
    pub graphql_variables: String,
    #[serde(default)]
    pub graphql_operation_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SavedResponseHeader {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SavedExampleResponse {
    pub status: u16,
    pub headers: Vec<SavedResponseHeader>,
    pub body: String,
    pub body_truncated: bool,
    pub body_invalid_utf8: bool,
    pub body_bytes: DecimalU64,
    pub duration_ms: Option<DecimalU64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SavedExampleSummary {
    pub id: String,
    pub request_id: String,
    pub name: String,
    pub revision: String,
    pub order: u32,
    pub response_status: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SavedExampleListResponse {
    pub request_id: String,
    pub examples: Vec<SavedExampleSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SavedExample {
    pub format_version: u32,
    pub id: String,
    pub request_id: String,
    pub revision: String,
    pub order: u32,
    pub name: String,
    pub request: SavedExampleRequest,
    pub response: Option<SavedExampleResponse>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SavedExampleDraft {
    pub id: Option<String>,
    pub request_id: String,
    pub name: String,
    pub request: SavedExampleRequest,
    pub response: Option<SavedExampleResponse>,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExampleListParams {
    pub request_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExampleLoadParams {
    pub request_id: String,
    pub example_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExampleSaveParams {
    pub draft: SavedExampleDraft,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExampleDeleteParams {
    pub request_id: String,
    pub example_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CollectionCreateParams {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CollectionUpdateParams {
    pub collection_id: String,
    pub name: String,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CollectionDeleteParams {
    pub collection_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FolderCreateParams {
    pub collection_id: String,
    pub parent_folder_id: Option<String>,
    pub name: String,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FolderUpdateParams {
    pub collection_id: String,
    pub folder_id: String,
    pub name: String,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FolderDeleteParams {
    pub collection_id: String,
    pub folder_id: String,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TreeNodeKind {
    Folder,
    Request,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TreeMoveParams {
    pub collection_id: String,
    pub node_kind: TreeNodeKind,
    pub node_id: String,
    pub target_parent_folder_id: Option<String>,
    pub target_index: u32,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestExecuteParams {
    pub draft: RequestDraft,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteResponse {
    pub execution_id: ExecutionId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RequestCancelParams {
    pub execution_id: ExecutionId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum CancelOutcome {
    Requested,
    AlreadyRequested,
    AlreadyFinished,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CancelResponse {
    pub execution_id: ExecutionId,
    pub outcome: CancelOutcome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ExecutionStatus {
    Success,
    HttpError,
    TransportFailed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryListParams {
    pub cursor: Option<String>,
    pub limit: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub execution_id: ExecutionId,
    pub request_id: Option<String>,
    pub method: String,
    pub url: String,
    pub headers: Vec<KeyValue>,
    pub status: ExecutionStatus,
    pub http_status: Option<u16>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub started_at: UtcTimestamp,
    pub finished_at: UtcTimestamp,
    pub duration_ms: DecimalU64,
    pub body_size_bytes: DecimalU64,
    pub preview_truncated: bool,
    pub has_body: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPage {
    pub items: Vec<HistoryItem>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReadBodyParams {
    pub execution_id: ExecutionId,
    pub offset: DecimalU64,
    pub length: DecimalU64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BodySlice {
    pub execution_id: ExecutionId,
    pub offset: DecimalU64,
    pub returned_bytes: DecimalU64,
    pub total_bytes: DecimalU64,
    pub eof: bool,
    pub utf8_valid: bool,
    pub data_base64: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

/// Non-secret structured diagnostics; no raw request or credential fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub field_errors: Vec<FieldError>,
    pub details: Option<BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HealthStatus {
    Ready,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub status: HealthStatus,
    pub contract_version: String,
    pub timestamp: UtcTimestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ExecutionEventEnvelope {
    pub execution_id: ExecutionId,
    pub sequence: DecimalU64,
    pub timestamp: UtcTimestamp,
}

/// Single tagged union: `type` both discriminates the variant and owns its data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ExecutionEvent {
    Started {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
    },
    ResponseMetadata {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
        status_code: u16,
        headers: Vec<KeyValue>,
    },
    Progress {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
        received_bytes: DecimalU64,
    },
    Preview {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
        text: String,
        truncated: bool,
        invalid_utf8: bool,
    },
    Completed {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
        status_code: u16,
        duration_ms: DecimalU64,
        body_size_bytes: DecimalU64,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    },
    Failed {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
        error: ApiError,
        duration_ms: DecimalU64,
        body_size_bytes: DecimalU64,
        http_status: Option<u16>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    },
    Cancelled {
        #[serde(flatten)]
        envelope: ExecutionEventEnvelope,
        duration_ms: DecimalU64,
        body_size_bytes: DecimalU64,
        http_status: Option<u16>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    },
}

// ---------------------------------------------------------------------------
// Explicit domain <-> contract conversions
// ---------------------------------------------------------------------------

impl From<domain::KeyValue> for KeyValue {
    fn from(value: domain::KeyValue) -> Self {
        Self {
            key: value.key,
            value: value.value,
            enabled: value.enabled,
        }
    }
}

impl From<KeyValue> for domain::KeyValue {
    fn from(value: KeyValue) -> Self {
        Self {
            key: value.key,
            value: value.value,
            enabled: value.enabled,
        }
    }
}

impl From<domain::BodyKind> for BodyKind {
    fn from(value: domain::BodyKind) -> Self {
        match value {
            domain::BodyKind::None => Self::None,
            domain::BodyKind::Json => Self::Json,
            domain::BodyKind::Raw => Self::Raw,
            domain::BodyKind::FormUrlEncoded => Self::FormUrlEncoded,
            domain::BodyKind::Xml => Self::Xml,
            domain::BodyKind::Binary => Self::Binary,
            domain::BodyKind::Graphql => Self::Graphql,
            domain::BodyKind::FormData => Self::FormData,
        }
    }
}

impl From<BodyKind> for domain::BodyKind {
    fn from(value: BodyKind) -> Self {
        match value {
            BodyKind::None => Self::None,
            BodyKind::Json => Self::Json,
            BodyKind::Raw => Self::Raw,
            BodyKind::FormUrlEncoded => Self::FormUrlEncoded,
            BodyKind::Xml => Self::Xml,
            BodyKind::Binary => Self::Binary,
            BodyKind::Graphql => Self::Graphql,
            BodyKind::FormData => Self::FormData,
        }
    }
}

impl From<domain::MultipartFieldKind> for MultipartFieldKind {
    fn from(value: domain::MultipartFieldKind) -> Self {
        match value {
            domain::MultipartFieldKind::Text => Self::Text,
            domain::MultipartFieldKind::File => Self::File,
        }
    }
}

impl From<MultipartFieldKind> for domain::MultipartFieldKind {
    fn from(value: MultipartFieldKind) -> Self {
        match value {
            MultipartFieldKind::Text => Self::Text,
            MultipartFieldKind::File => Self::File,
        }
    }
}

impl From<domain::MultipartField> for MultipartField {
    fn from(value: domain::MultipartField) -> Self {
        Self {
            key: value.key,
            kind: value.kind.into(),
            value: value.value,
            file_name: value.file_name,
            content_type: value.content_type,
            enabled: value.enabled,
        }
    }
}

impl From<MultipartField> for domain::MultipartField {
    fn from(value: MultipartField) -> Self {
        Self {
            key: value.key,
            kind: value.kind.into(),
            value: value.value,
            file_name: value.file_name,
            content_type: value.content_type,
            enabled: value.enabled,
        }
    }
}

impl From<RequestDraft> for domain::RequestDraft {
    fn from(value: RequestDraft) -> Self {
        Self {
            id: value.id.map(domain::RequestId),
            name: value.name,
            method: value.method,
            url: value.url,
            query: value.query.into_iter().map(Into::into).collect(),
            headers: value.headers.into_iter().map(Into::into).collect(),
            body_kind: value.body_kind.into(),
            body: value.body,
            form_fields: value.form_fields.into_iter().map(Into::into).collect(),
            hooks: domain::RequestHooks {
                pre_request: value.pre_request_script,
                post_response: value.post_response_script,
            },
            timeout_ms: value.timeout_ms.get(),
            base_revision: value.base_revision,
            auth_ref: value.auth_ref,
            path_params: value.path_params.into_iter().map(Into::into).collect(),
            multipart_fields: value.multipart_fields.into_iter().map(Into::into).collect(),
            body_file_name: value.body_file_name,
            graphql_variables: value.graphql_variables,
            graphql_operation_name: value.graphql_operation_name,
        }
    }
}

impl From<domain::RequestDraft> for RequestDraft {
    fn from(value: domain::RequestDraft) -> Self {
        Self {
            id: value.id.map(|id| id.0),
            name: value.name,
            method: value.method,
            url: value.url,
            query: value.query.into_iter().map(Into::into).collect(),
            headers: value.headers.into_iter().map(Into::into).collect(),
            body_kind: value.body_kind.into(),
            body: value.body,
            form_fields: value.form_fields.into_iter().map(Into::into).collect(),
            pre_request_script: value.hooks.pre_request,
            post_response_script: value.hooks.post_response,
            timeout_ms: DecimalU64(value.timeout_ms),
            base_revision: value.base_revision,
            auth_ref: value.auth_ref,
            path_params: value.path_params.into_iter().map(Into::into).collect(),
            multipart_fields: value.multipart_fields.into_iter().map(Into::into).collect(),
            body_file_name: value.body_file_name,
            graphql_variables: value.graphql_variables,
            graphql_operation_name: value.graphql_operation_name,
        }
    }
}

impl From<domain::RequestDefinition> for RequestDefinition {
    fn from(value: domain::RequestDefinition) -> Self {
        Self {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: value.id.0,
            revision: value.revision,
            name: value.name,
            method: value.method,
            url: value.url,
            query: value.query.into_iter().map(Into::into).collect(),
            headers: value.headers.into_iter().map(Into::into).collect(),
            body_kind: value.body_kind.into(),
            body: value.body,
            form_fields: value.form_fields.into_iter().map(Into::into).collect(),
            pre_request_script: value.hooks.pre_request,
            post_response_script: value.hooks.post_response,
            timeout_ms: DecimalU64(value.timeout_ms),
            auth_ref: value.auth_ref,
            path_params: value.path_params.into_iter().map(Into::into).collect(),
            multipart_fields: value.multipart_fields.into_iter().map(Into::into).collect(),
            body_file_name: value.body_file_name,
            graphql_variables: value.graphql_variables,
            graphql_operation_name: value.graphql_operation_name,
        }
    }
}

impl From<domain::RequestSummary> for RequestSummary {
    fn from(value: domain::RequestSummary) -> Self {
        Self {
            id: value.id.0,
            name: value.name,
            method: value.method,
            url: value.url,
            revision: value.revision,
        }
    }
}

impl From<domain::SavedExampleRequest> for SavedExampleRequest {
    fn from(value: domain::SavedExampleRequest) -> Self {
        Self {
            method: value.method,
            url: value.url,
            query: value.query.into_iter().map(Into::into).collect(),
            headers: value.headers.into_iter().map(Into::into).collect(),
            body_kind: value.body_kind.into(),
            body: value.body,
            form_fields: value.form_fields.into_iter().map(Into::into).collect(),
            pre_request_script: value.pre_request_script,
            post_response_script: value.post_response_script,
            timeout_ms: DecimalU64(value.timeout_ms),
            auth_ref: value.auth_ref,
            path_params: value.path_params.into_iter().map(Into::into).collect(),
            multipart_fields: value.multipart_fields.into_iter().map(Into::into).collect(),
            body_file_name: value.body_file_name,
            graphql_variables: value.graphql_variables,
            graphql_operation_name: value.graphql_operation_name,
        }
    }
}

impl From<SavedExampleRequest> for domain::SavedExampleRequest {
    fn from(value: SavedExampleRequest) -> Self {
        Self {
            method: value.method,
            url: value.url,
            query: value.query.into_iter().map(Into::into).collect(),
            headers: value.headers.into_iter().map(Into::into).collect(),
            body_kind: value.body_kind.into(),
            body: value.body,
            form_fields: value.form_fields.into_iter().map(Into::into).collect(),
            pre_request_script: value.pre_request_script,
            post_response_script: value.post_response_script,
            timeout_ms: value.timeout_ms.get(),
            auth_ref: value.auth_ref,
            path_params: value.path_params.into_iter().map(Into::into).collect(),
            multipart_fields: value.multipart_fields.into_iter().map(Into::into).collect(),
            body_file_name: value.body_file_name,
            graphql_variables: value.graphql_variables,
            graphql_operation_name: value.graphql_operation_name,
        }
    }
}

impl From<domain::SavedResponseHeader> for SavedResponseHeader {
    fn from(value: domain::SavedResponseHeader) -> Self {
        Self {
            key: value.key,
            value: value.value,
        }
    }
}

impl From<SavedResponseHeader> for domain::SavedResponseHeader {
    fn from(value: SavedResponseHeader) -> Self {
        Self {
            key: value.key,
            value: value.value,
        }
    }
}

impl From<domain::SavedExampleResponse> for SavedExampleResponse {
    fn from(value: domain::SavedExampleResponse) -> Self {
        Self {
            status: value.status,
            headers: value.headers.into_iter().map(Into::into).collect(),
            body: value.body,
            body_truncated: value.body_truncated,
            body_invalid_utf8: value.body_invalid_utf8,
            body_bytes: DecimalU64(value.body_bytes),
            duration_ms: value.duration_ms.map(DecimalU64),
        }
    }
}

impl From<SavedExampleResponse> for domain::SavedExampleResponse {
    fn from(value: SavedExampleResponse) -> Self {
        Self {
            status: value.status,
            headers: value.headers.into_iter().map(Into::into).collect(),
            body: value.body,
            body_truncated: value.body_truncated,
            body_invalid_utf8: value.body_invalid_utf8,
            body_bytes: value.body_bytes.get(),
            duration_ms: value.duration_ms.map(DecimalU64::get),
        }
    }
}

impl From<domain::SavedExampleSummary> for SavedExampleSummary {
    fn from(value: domain::SavedExampleSummary) -> Self {
        Self {
            id: value.id,
            request_id: value.request_id,
            name: value.name,
            revision: value.revision,
            order: value.order,
            response_status: value.response_status,
        }
    }
}

impl From<domain::SavedExampleList> for SavedExampleListResponse {
    fn from(value: domain::SavedExampleList) -> Self {
        Self {
            request_id: value.request_id,
            examples: value.examples.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<domain::SavedExample> for SavedExample {
    fn from(value: domain::SavedExample) -> Self {
        Self {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: value.id,
            request_id: value.request_id,
            revision: value.revision,
            order: value.order,
            name: value.name,
            request: value.request.into(),
            response: value.response.map(Into::into),
        }
    }
}

impl From<SavedExampleDraft> for domain::SavedExampleDraft {
    fn from(value: SavedExampleDraft) -> Self {
        Self {
            id: value.id,
            request_id: value.request_id,
            name: value.name,
            request: value.request.into(),
            response: value.response.map(Into::into),
            base_revision: value.base_revision,
        }
    }
}

impl From<domain::CollectionNode> for CollectionNode {
    fn from(value: domain::CollectionNode) -> Self {
        match value {
            domain::CollectionNode::Folder { id, name, children } => Self::Folder {
                id,
                name,
                children: children.into_iter().map(Into::into).collect(),
            },
            domain::CollectionNode::Request { request_id } => Self::Request { request_id },
        }
    }
}

impl From<CollectionNode> for domain::CollectionNode {
    fn from(value: CollectionNode) -> Self {
        match value {
            CollectionNode::Folder { id, name, children } => Self::Folder {
                id,
                name,
                children: children.into_iter().map(Into::into).collect(),
            },
            CollectionNode::Request { request_id } => Self::Request { request_id },
        }
    }
}

impl From<domain::Collection> for CollectionSummary {
    fn from(value: domain::Collection) -> Self {
        Self {
            id: value.id,
            name: value.name,
            revision: value.revision,
            nodes: value.nodes.into_iter().map(Into::into).collect(),
            request_ids: value.request_ids,
        }
    }
}

impl From<RequestPlacement> for domain::RequestPlacement {
    fn from(value: RequestPlacement) -> Self {
        Self {
            collection_id: value.collection_id,
            parent_folder_id: value.parent_folder_id,
            index: value.index.map(|index| index as usize),
            base_revision: value.base_revision,
        }
    }
}

impl From<domain::WorkspaceView> for WorkspaceOpenResponse {
    fn from(value: domain::WorkspaceView) -> Self {
        Self {
            workspace_id: value.workspace_id,
            workspace_name: value.workspace_name,
            format_version: value.format_version,
            collections: value.collections.into_iter().map(Into::into).collect(),
            requests: value.requests.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<domain::EnvironmentVariableKind> for EnvironmentVariableKind {
    fn from(value: domain::EnvironmentVariableKind) -> Self {
        match value {
            domain::EnvironmentVariableKind::Plain => Self::Plain,
            domain::EnvironmentVariableKind::Secret => Self::Secret,
        }
    }
}

impl From<EnvironmentVariableKind> for domain::EnvironmentVariableKind {
    fn from(value: EnvironmentVariableKind) -> Self {
        match value {
            EnvironmentVariableKind::Plain => Self::Plain,
            EnvironmentVariableKind::Secret => Self::Secret,
        }
    }
}

impl From<domain::EnvironmentVariableView> for EnvironmentVariable {
    fn from(value: domain::EnvironmentVariableView) -> Self {
        let variable = value.variable;
        Self {
            key: variable.key,
            enabled: variable.enabled,
            value_kind: variable.value_kind.into(),
            value: variable.value,
            secret_ref: variable.secret_ref.map(|secret_ref| secret_ref.to_uri()),
            secret_configured: value.secret_configured,
        }
    }
}

fn domain_variable_from_dto(
    value: EnvironmentVariable,
    field_prefix: &str,
) -> Result<domain::EnvironmentVariable, Vec<FieldIssue>> {
    let mut issues = Vec::new();
    let secret_ref = match value.secret_ref.as_deref() {
        None => None,
        Some(raw) => match domain::SecretRef::parse(raw) {
            Ok(parsed) => Some(parsed),
            Err(_) => {
                issues.push(FieldIssue::new(
                    format!("{field_prefix}secretRef"),
                    "secretRef must be a valid keychain://apix-rust/<account> reference",
                ));
                None
            }
        },
    };
    if !issues.is_empty() {
        return Err(issues);
    }
    Ok(domain::EnvironmentVariable {
        key: value.key,
        enabled: value.enabled,
        value_kind: value.value_kind.into(),
        value: value.value,
        secret_ref,
    })
}

impl TryFrom<EnvironmentVariable> for domain::EnvironmentVariable {
    type Error = Vec<FieldIssue>;

    fn try_from(value: EnvironmentVariable) -> Result<Self, Self::Error> {
        domain_variable_from_dto(value, "")
    }
}

impl From<domain::EnvironmentView> for Environment {
    fn from(value: domain::EnvironmentView) -> Self {
        Self {
            id: value.id.0,
            name: value.name,
            revision: value.revision,
            variables: value.variables.into_iter().map(Into::into).collect(),
        }
    }
}

impl TryFrom<Environment> for domain::Environment {
    type Error = Vec<FieldIssue>;

    fn try_from(value: Environment) -> Result<Self, Self::Error> {
        let mut issues = Vec::new();
        let mut variables = Vec::with_capacity(value.variables.len());
        for (index, variable) in value.variables.into_iter().enumerate() {
            let prefix = format!("variables[{index}].");
            match domain_variable_from_dto(variable, &prefix) {
                Ok(parsed) => variables.push(parsed),
                Err(mut variable_issues) => issues.append(&mut variable_issues),
            }
        }
        if !issues.is_empty() {
            return Err(issues);
        }
        Ok(domain::Environment {
            id: domain::EnvironmentId(value.id),
            name: value.name,
            revision: value.revision,
            variables,
        })
    }
}

impl TryFrom<Environment> for domain::EnvironmentView {
    type Error = Vec<FieldIssue>;

    fn try_from(value: Environment) -> Result<Self, Self::Error> {
        let mut issues = Vec::new();
        let mut variables = Vec::with_capacity(value.variables.len());
        for (index, variable) in value.variables.into_iter().enumerate() {
            let prefix = format!("variables[{index}].");
            let secret_configured = variable.secret_configured;
            match domain_variable_from_dto(variable, &prefix) {
                Ok(parsed) => variables.push(domain::EnvironmentVariableView {
                    variable: parsed,
                    secret_configured,
                }),
                Err(mut variable_issues) => issues.append(&mut variable_issues),
            }
        }
        if !issues.is_empty() {
            return Err(issues);
        }
        Ok(domain::EnvironmentView {
            id: domain::EnvironmentId(value.id),
            name: value.name,
            revision: value.revision,
            variables,
        })
    }
}

impl From<domain::EnvironmentListView> for EnvironmentListResponse {
    fn from(value: domain::EnvironmentListView) -> Self {
        Self {
            environments: value.environments.into_iter().map(Into::into).collect(),
            active_environment_id: value.active_environment_id.map(|id| id.0),
        }
    }
}

impl TryFrom<EnvironmentListResponse> for domain::EnvironmentListView {
    type Error = Vec<FieldIssue>;

    fn try_from(value: EnvironmentListResponse) -> Result<Self, Self::Error> {
        let mut issues = Vec::new();
        let mut environments = Vec::with_capacity(value.environments.len());
        for (environment_index, environment) in value.environments.into_iter().enumerate() {
            let mut variables = Vec::with_capacity(environment.variables.len());
            for (index, variable) in environment.variables.into_iter().enumerate() {
                let prefix = format!("environments[{environment_index}].variables[{index}].");
                let secret_configured = variable.secret_configured;
                match domain_variable_from_dto(variable, &prefix) {
                    Ok(parsed) => variables.push(domain::EnvironmentVariableView {
                        variable: parsed,
                        secret_configured,
                    }),
                    Err(mut variable_issues) => issues.append(&mut variable_issues),
                }
            }
            environments.push(domain::EnvironmentView {
                id: domain::EnvironmentId(environment.id),
                name: environment.name,
                revision: environment.revision,
                variables,
            });
        }
        if !issues.is_empty() {
            return Err(issues);
        }
        Ok(domain::EnvironmentListView {
            environments,
            active_environment_id: value.active_environment_id.map(domain::EnvironmentId),
        })
    }
}

impl TryFrom<EnvironmentUpdateParams> for domain::EnvironmentDraft {
    type Error = Vec<FieldIssue>;

    fn try_from(value: EnvironmentUpdateParams) -> Result<Self, Self::Error> {
        let mut issues = Vec::new();
        let mut variables = Vec::with_capacity(value.variables.len());
        for (index, variable) in value.variables.into_iter().enumerate() {
            let prefix = format!("variables[{index}].");
            match domain_variable_from_dto(variable, &prefix) {
                Ok(parsed) => variables.push(parsed),
                Err(mut variable_issues) => issues.append(&mut variable_issues),
            }
        }
        if !issues.is_empty() {
            return Err(issues);
        }
        Ok(domain::EnvironmentDraft {
            id: domain::EnvironmentId(value.environment_id),
            name: value.name,
            variables,
            base_revision: value.base_revision,
        })
    }
}

impl From<domain::AuthType> for AuthType {
    fn from(value: domain::AuthType) -> Self {
        match value {
            domain::AuthType::Bearer => Self::Bearer,
            domain::AuthType::Basic => Self::Basic,
            domain::AuthType::ApiKey => Self::ApiKey,
        }
    }
}

impl From<AuthType> for domain::AuthType {
    fn from(value: AuthType) -> Self {
        match value {
            AuthType::Bearer => Self::Bearer,
            AuthType::Basic => Self::Basic,
            AuthType::ApiKey => Self::ApiKey,
        }
    }
}

impl From<domain::ApiKeyLocation> for ApiKeyLocation {
    fn from(value: domain::ApiKeyLocation) -> Self {
        match value {
            domain::ApiKeyLocation::Header => Self::Header,
            domain::ApiKeyLocation::Query => Self::Query,
        }
    }
}

impl From<ApiKeyLocation> for domain::ApiKeyLocation {
    fn from(value: ApiKeyLocation) -> Self {
        match value {
            ApiKeyLocation::Header => Self::Header,
            ApiKeyLocation::Query => Self::Query,
        }
    }
}

impl From<domain::AuthConfigView> for AuthConfig {
    fn from(value: domain::AuthConfigView) -> Self {
        let config = value.config;
        let mut dto = Self {
            id: config.id.0,
            name: config.name,
            auth_type: config.params.auth_type().into(),
            revision: config.revision,
            token_secret_ref: None,
            username: None,
            password_secret_ref: None,
            api_key_name: None,
            api_key_location: None,
            api_key_value_secret_ref: None,
            secret_configured: value.secret_configured,
        };
        match config.params {
            domain::AuthParams::Bearer { token_secret_ref } => {
                dto.token_secret_ref = Some(token_secret_ref.to_uri());
            }
            domain::AuthParams::Basic {
                username,
                password_secret_ref,
            } => {
                dto.username = Some(username);
                dto.password_secret_ref = Some(password_secret_ref.to_uri());
            }
            domain::AuthParams::ApiKey {
                api_key_name,
                api_key_location,
                api_key_value_secret_ref,
            } => {
                dto.api_key_name = Some(api_key_name);
                dto.api_key_location = Some(api_key_location.into());
                dto.api_key_value_secret_ref = Some(api_key_value_secret_ref.to_uri());
            }
        }
        dto
    }
}

/// Converts an auth configuration DTO back to the domain model while enforcing type/field
/// mutual exclusion and canonical SecretRef ownership.
impl TryFrom<AuthConfig> for domain::AuthConfigView {
    type Error = domain::AppError;

    fn try_from(value: AuthConfig) -> Result<Self, Self::Error> {
        let AuthConfig {
            id,
            name,
            auth_type,
            revision,
            token_secret_ref,
            username,
            password_secret_ref,
            api_key_name,
            api_key_location,
            api_key_value_secret_ref,
            secret_configured,
        } = value;
        let id = domain::AuthId(id);
        let auth_type: domain::AuthType = auth_type.into();
        let parse_ref = |raw: Option<String>| -> Result<domain::SecretRef, domain::AppError> {
            match raw {
                Some(raw) => domain::SecretRef::parse(&raw).map_err(|_| {
                    domain::AppError::validation(
                        "Authentication validation failed",
                        vec![domain::FieldIssue::new(
                            "secretRef",
                            "Invalid secret reference",
                        )],
                    )
                }),
                None => Err(domain::AppError::validation(
                    "Authentication validation failed",
                    vec![domain::FieldIssue::new(
                        "secretRef",
                        "Secret reference is required",
                    )],
                )),
            }
        };
        let extra_field = match auth_type {
            domain::AuthType::Bearer => {
                username.is_some()
                    || password_secret_ref.is_some()
                    || api_key_name.is_some()
                    || api_key_location.is_some()
                    || api_key_value_secret_ref.is_some()
            }
            domain::AuthType::Basic => {
                token_secret_ref.is_some()
                    || api_key_name.is_some()
                    || api_key_location.is_some()
                    || api_key_value_secret_ref.is_some()
            }
            domain::AuthType::ApiKey => {
                token_secret_ref.is_some() || username.is_some() || password_secret_ref.is_some()
            }
        };
        let params = match auth_type {
            domain::AuthType::Bearer => domain::AuthParams::Bearer {
                token_secret_ref: parse_ref(token_secret_ref)?,
            },
            domain::AuthType::Basic => domain::AuthParams::Basic {
                username: username.unwrap_or_default(),
                password_secret_ref: parse_ref(password_secret_ref)?,
            },
            domain::AuthType::ApiKey => {
                let location = api_key_location.ok_or_else(|| {
                    domain::AppError::validation(
                        "Authentication validation failed",
                        vec![domain::FieldIssue::new(
                            "apiKeyLocation",
                            "apiKeyLocation is required for apiKey authentication",
                        )],
                    )
                })?;
                domain::AuthParams::ApiKey {
                    api_key_name: api_key_name.unwrap_or_default(),
                    api_key_location: location.into(),
                    api_key_value_secret_ref: parse_ref(api_key_value_secret_ref)?,
                }
            }
        };
        let config = domain::AuthConfig {
            id,
            name,
            revision,
            params,
        };
        let mut issues = domain::validate_auth_config(&config);
        if extra_field {
            issues.push(domain::FieldIssue::new(
                "type",
                "Authentication type and fields are mutually exclusive",
            ));
        }
        if !issues.is_empty() {
            return Err(domain::AppError::validation(
                "Authentication validation failed",
                issues,
            ));
        }
        Ok(domain::AuthConfigView {
            config,
            secret_configured,
        })
    }
}

impl From<domain::AuthConfigList> for AuthListResponse {
    fn from(value: domain::AuthConfigList) -> Self {
        Self {
            auth_configs: value.auth_configs.into_iter().map(Into::into).collect(),
        }
    }
}

impl From<AuthCreateParams> for domain::AuthConfigCreate {
    fn from(value: AuthCreateParams) -> Self {
        Self {
            name: value.name,
            spec: domain::AuthConfigSpec {
                auth_type: value.auth_type.into(),
                username: value.username,
                api_key_name: value.api_key_name,
                api_key_location: value.api_key_location.map(Into::into),
            },
        }
    }
}

impl From<AuthUpdateParams> for domain::AuthConfigDraft {
    fn from(value: AuthUpdateParams) -> Self {
        Self {
            id: domain::AuthId(value.auth_id),
            name: value.name,
            spec: domain::AuthConfigSpec {
                auth_type: value.auth_type.into(),
                username: value.username,
                api_key_name: value.api_key_name,
                api_key_location: value.api_key_location.map(Into::into),
            },
            base_revision: value.base_revision,
        }
    }
}

impl From<domain::AppError> for ApiError {
    fn from(value: domain::AppError) -> Self {
        Self {
            code: value.code,
            message: value.message,
            retryable: value.retryable,
            field_errors: value
                .field_errors
                .into_iter()
                .map(|issue| FieldError {
                    field: issue.field,
                    message: issue.message,
                })
                .collect(),
            details: if value.details.is_empty() {
                None
            } else {
                Some(value.details)
            },
        }
    }
}

impl From<domain::ExecutionStatus> for ExecutionStatus {
    fn from(value: domain::ExecutionStatus) -> Self {
        match value {
            domain::ExecutionStatus::Success => Self::Success,
            domain::ExecutionStatus::HttpError => Self::HttpError,
            domain::ExecutionStatus::TransportFailed => Self::TransportFailed,
            domain::ExecutionStatus::Cancelled => Self::Cancelled,
        }
    }
}

impl From<ExecutionStatus> for domain::ExecutionStatus {
    fn from(value: ExecutionStatus) -> Self {
        match value {
            ExecutionStatus::Success => Self::Success,
            ExecutionStatus::HttpError => Self::HttpError,
            ExecutionStatus::TransportFailed => Self::TransportFailed,
            ExecutionStatus::Cancelled => Self::Cancelled,
        }
    }
}

impl From<domain::CancelOutcomeKind> for CancelOutcome {
    fn from(value: domain::CancelOutcomeKind) -> Self {
        match value {
            domain::CancelOutcomeKind::Requested => Self::Requested,
            domain::CancelOutcomeKind::AlreadyRequested => Self::AlreadyRequested,
            domain::CancelOutcomeKind::AlreadyFinished => Self::AlreadyFinished,
        }
    }
}

impl From<domain::CancelResult> for CancelResponse {
    fn from(value: domain::CancelResult) -> Self {
        Self {
            execution_id: ExecutionId(value.execution_id.0),
            outcome: value.outcome.into(),
        }
    }
}

impl From<domain::ExecutionRecord> for HistoryItem {
    fn from(value: domain::ExecutionRecord) -> Self {
        let has_body = value.blob_ref.is_some();
        Self {
            execution_id: ExecutionId(value.execution_id.0),
            request_id: value.request_id.map(|id| id.0),
            method: value.request.method,
            url: value.request.url,
            headers: value.request.headers.into_iter().map(Into::into).collect(),
            status: value.status.into(),
            http_status: value.http_status,
            error_code: value.error_code,
            error_message: value.error_message,
            started_at: UtcTimestamp::from(value.started_at),
            finished_at: UtcTimestamp::from(value.finished_at),
            duration_ms: DecimalU64(value.duration_ms),
            body_size_bytes: DecimalU64(value.body_size_bytes),
            preview_truncated: value.preview_truncated,
            has_body,
        }
    }
}

impl From<domain::HistoryPage> for HistoryPage {
    fn from(value: domain::HistoryPage) -> Self {
        Self {
            items: value.items.into_iter().map(Into::into).collect(),
            next_cursor: value.next_cursor,
        }
    }
}

impl From<domain::BodySlice> for BodySlice {
    fn from(value: domain::BodySlice) -> Self {
        let returned_bytes = value.data.len() as u64;
        Self {
            execution_id: ExecutionId(value.execution_id.0),
            offset: DecimalU64(value.offset),
            returned_bytes: DecimalU64(returned_bytes),
            total_bytes: DecimalU64(value.total_bytes),
            eof: value.eof,
            utf8_valid: value.utf8_valid,
            data_base64: base64::engine::general_purpose::STANDARD.encode(value.data),
        }
    }
}

impl From<Health> for HealthResponse {
    fn from(value: Health) -> Self {
        Self {
            status: HealthStatus::Ready,
            contract_version: IPC_CONTRACT_VERSION.to_owned(),
            timestamp: UtcTimestamp::from(value.timestamp),
        }
    }
}

impl From<domain::ExecutionEvent> for ExecutionEvent {
    fn from(value: domain::ExecutionEvent) -> Self {
        let envelope = ExecutionEventEnvelope {
            execution_id: ExecutionId(value.envelope.execution_id.0),
            sequence: DecimalU64(value.envelope.sequence),
            timestamp: UtcTimestamp::from(value.envelope.timestamp),
        };
        match value.kind {
            domain::ExecutionEventKind::Started => Self::Started { envelope },
            domain::ExecutionEventKind::ResponseMetadata {
                status_code,
                headers,
            } => Self::ResponseMetadata {
                envelope,
                status_code,
                headers: headers.into_iter().map(Into::into).collect(),
            },
            domain::ExecutionEventKind::Progress { received_bytes } => Self::Progress {
                envelope,
                received_bytes: DecimalU64(received_bytes),
            },
            domain::ExecutionEventKind::Preview {
                text,
                truncated,
                invalid_utf8,
            } => Self::Preview {
                envelope,
                text,
                truncated,
                invalid_utf8,
            },
            domain::ExecutionEventKind::Completed {
                status_code,
                duration_ms,
                body_size_bytes,
                preview_truncated,
                preview_invalid_utf8,
            } => Self::Completed {
                envelope,
                status_code,
                duration_ms: DecimalU64(duration_ms),
                body_size_bytes: DecimalU64(body_size_bytes),
                preview_truncated,
                preview_invalid_utf8,
            },
            domain::ExecutionEventKind::Failed {
                error,
                duration_ms,
                body_size_bytes,
                http_status,
                preview_truncated,
                preview_invalid_utf8,
            } => Self::Failed {
                envelope,
                error: error.into(),
                duration_ms: DecimalU64(duration_ms),
                body_size_bytes: DecimalU64(body_size_bytes),
                http_status,
                preview_truncated,
                preview_invalid_utf8,
            },
            domain::ExecutionEventKind::Cancelled {
                duration_ms,
                body_size_bytes,
                http_status,
                preview_truncated,
                preview_invalid_utf8,
            } => Self::Cancelled {
                envelope,
                duration_ms: DecimalU64(duration_ms),
                body_size_bytes: DecimalU64(body_size_bytes),
                http_status,
                preview_truncated,
                preview_invalid_utf8,
            },
        }
    }
}

fn api_error_to_domain(value: ApiError) -> domain::AppError {
    domain::AppError {
        code: value.code,
        message: value.message,
        retryable: value.retryable,
        field_errors: value
            .field_errors
            .into_iter()
            .map(|issue| domain::FieldIssue {
                field: issue.field,
                message: issue.message,
            })
            .collect(),
        details: value.details.unwrap_or_default(),
    }
}

impl From<ExecutionEvent> for domain::ExecutionEvent {
    fn from(value: ExecutionEvent) -> Self {
        let (envelope, kind) = match value {
            ExecutionEvent::Started { envelope } => (envelope, domain::ExecutionEventKind::Started),
            ExecutionEvent::ResponseMetadata {
                envelope,
                status_code,
                headers,
            } => (
                envelope,
                domain::ExecutionEventKind::ResponseMetadata {
                    status_code,
                    headers: headers.into_iter().map(Into::into).collect(),
                },
            ),
            ExecutionEvent::Progress {
                envelope,
                received_bytes,
            } => (
                envelope,
                domain::ExecutionEventKind::Progress {
                    received_bytes: received_bytes.get(),
                },
            ),
            ExecutionEvent::Preview {
                envelope,
                text,
                truncated,
                invalid_utf8,
            } => (
                envelope,
                domain::ExecutionEventKind::Preview {
                    text,
                    truncated,
                    invalid_utf8,
                },
            ),
            ExecutionEvent::Completed {
                envelope,
                status_code,
                duration_ms,
                body_size_bytes,
                preview_truncated,
                preview_invalid_utf8,
            } => (
                envelope,
                domain::ExecutionEventKind::Completed {
                    status_code,
                    duration_ms: duration_ms.get(),
                    body_size_bytes: body_size_bytes.get(),
                    preview_truncated,
                    preview_invalid_utf8,
                },
            ),
            ExecutionEvent::Failed {
                envelope,
                error,
                duration_ms,
                body_size_bytes,
                http_status,
                preview_truncated,
                preview_invalid_utf8,
            } => (
                envelope,
                domain::ExecutionEventKind::Failed {
                    error: api_error_to_domain(error),
                    duration_ms: duration_ms.get(),
                    body_size_bytes: body_size_bytes.get(),
                    http_status,
                    preview_truncated,
                    preview_invalid_utf8,
                },
            ),
            ExecutionEvent::Cancelled {
                envelope,
                duration_ms,
                body_size_bytes,
                http_status,
                preview_truncated,
                preview_invalid_utf8,
            } => (
                envelope,
                domain::ExecutionEventKind::Cancelled {
                    duration_ms: duration_ms.get(),
                    body_size_bytes: body_size_bytes.get(),
                    http_status,
                    preview_truncated,
                    preview_invalid_utf8,
                },
            ),
        };
        domain::ExecutionEvent {
            envelope: domain::EventEnvelope {
                execution_id: domain::ExecutionId(envelope.execution_id.0),
                sequence: envelope.sequence.get(),
                timestamp: envelope.timestamp.into(),
            },
            kind,
        }
    }
}

/// Deterministic single-file generator output; never hand-edited.
pub fn typescript_bindings() -> String {
    let config = Config::default();
    let declarations = [
        DecimalU64::decl(&config),
        UtcTimestamp::decl(&config),
        ExecutionId::decl(&config),
        KeyValue::decl(&config),
        MultipartFieldKind::decl(&config),
        MultipartField::decl(&config),
        BodyKind::decl(&config),
        RequestDraft::decl(&config),
        RequestDefinition::decl(&config),
        RequestSummary::decl(&config),
        CollectionSummary::decl(&config),
        CollectionNode::decl(&config),
        RequestPlacement::decl(&config),
        TreeNodeKind::decl(&config),
        WorkspaceOpenResponse::decl(&config),
        RequestDeleteParams::decl(&config),
        SavedExampleRequest::decl(&config),
        SavedResponseHeader::decl(&config),
        SavedExampleResponse::decl(&config),
        SavedExampleSummary::decl(&config),
        SavedExampleListResponse::decl(&config),
        SavedExample::decl(&config),
        SavedExampleDraft::decl(&config),
        ExampleListParams::decl(&config),
        ExampleLoadParams::decl(&config),
        ExampleSaveParams::decl(&config),
        ExampleDeleteParams::decl(&config),
        CollectionCreateParams::decl(&config),
        CollectionUpdateParams::decl(&config),
        CollectionDeleteParams::decl(&config),
        FolderCreateParams::decl(&config),
        FolderUpdateParams::decl(&config),
        FolderDeleteParams::decl(&config),
        TreeMoveParams::decl(&config),
        EnvironmentVariableKind::decl(&config),
        EnvironmentVariable::decl(&config),
        Environment::decl(&config),
        EnvironmentListResponse::decl(&config),
        EnvironmentCreateParams::decl(&config),
        EnvironmentUpdateParams::decl(&config),
        EnvironmentDeleteParams::decl(&config),
        EnvironmentSetActiveParams::decl(&config),
        EnvironmentSetSecretParams::decl(&config),
        EnvironmentClearSecretParams::decl(&config),
        AuthType::decl(&config),
        ApiKeyLocation::decl(&config),
        AuthConfig::decl(&config),
        AuthListResponse::decl(&config),
        AuthCreateParams::decl(&config),
        AuthUpdateParams::decl(&config),
        AuthDeleteParams::decl(&config),
        AuthSetSecretParams::decl(&config),
        AuthClearSecretParams::decl(&config),
        RequestLoadParams::decl(&config),
        RequestSaveParams::decl(&config),
        RequestExecuteParams::decl(&config),
        ExecuteResponse::decl(&config),
        RequestCancelParams::decl(&config),
        CancelOutcome::decl(&config),
        CancelResponse::decl(&config),
        ExecutionStatus::decl(&config),
        HistoryListParams::decl(&config),
        HistoryItem::decl(&config),
        HistoryPage::decl(&config),
        ReadBodyParams::decl(&config),
        BodySlice::decl(&config),
        FieldError::decl(&config),
        ApiError::decl(&config),
        HealthStatus::decl(&config),
        HealthResponse::decl(&config),
        ExecutionEventEnvelope::decl(&config),
        ExecutionEvent::decl(&config),
    ];
    let mut output = String::from(
        "// Generated by cargo run -p apix-core --bin generate-contract. DO NOT EDIT.\n",
    );
    for declaration in declarations {
        output.push_str("export ");
        output.push_str(&declaration);
        output.push('\n');
    }
    output.push('\n');
    for (name, value) in [
        ("HEALTH_CHECK_COMMAND", HEALTH_CHECK_COMMAND),
        ("WORKSPACE_OPEN_COMMAND", WORKSPACE_OPEN_COMMAND),
        ("REQUEST_LOAD_COMMAND", REQUEST_LOAD_COMMAND),
        ("REQUEST_SAVE_COMMAND", REQUEST_SAVE_COMMAND),
        ("REQUEST_EXECUTE_COMMAND", REQUEST_EXECUTE_COMMAND),
        ("REQUEST_CANCEL_COMMAND", REQUEST_CANCEL_COMMAND),
        ("HISTORY_LIST_COMMAND", HISTORY_LIST_COMMAND),
        ("EXECUTION_READ_BODY_COMMAND", EXECUTION_READ_BODY_COMMAND),
        ("ENVIRONMENT_LIST_COMMAND", ENVIRONMENT_LIST_COMMAND),
        ("ENVIRONMENT_CREATE_COMMAND", ENVIRONMENT_CREATE_COMMAND),
        ("ENVIRONMENT_UPDATE_COMMAND", ENVIRONMENT_UPDATE_COMMAND),
        ("ENVIRONMENT_DELETE_COMMAND", ENVIRONMENT_DELETE_COMMAND),
        (
            "ENVIRONMENT_SET_ACTIVE_COMMAND",
            ENVIRONMENT_SET_ACTIVE_COMMAND,
        ),
        (
            "ENVIRONMENT_SET_SECRET_COMMAND",
            ENVIRONMENT_SET_SECRET_COMMAND,
        ),
        (
            "ENVIRONMENT_CLEAR_SECRET_COMMAND",
            ENVIRONMENT_CLEAR_SECRET_COMMAND,
        ),
        ("AUTH_LIST_COMMAND", AUTH_LIST_COMMAND),
        ("AUTH_CREATE_COMMAND", AUTH_CREATE_COMMAND),
        ("AUTH_UPDATE_COMMAND", AUTH_UPDATE_COMMAND),
        ("AUTH_DELETE_COMMAND", AUTH_DELETE_COMMAND),
        ("AUTH_SET_SECRET_COMMAND", AUTH_SET_SECRET_COMMAND),
        ("AUTH_CLEAR_SECRET_COMMAND", AUTH_CLEAR_SECRET_COMMAND),
        ("COLLECTION_CREATE_COMMAND", COLLECTION_CREATE_COMMAND),
        ("COLLECTION_UPDATE_COMMAND", COLLECTION_UPDATE_COMMAND),
        ("COLLECTION_DELETE_COMMAND", COLLECTION_DELETE_COMMAND),
        ("FOLDER_CREATE_COMMAND", FOLDER_CREATE_COMMAND),
        ("FOLDER_UPDATE_COMMAND", FOLDER_UPDATE_COMMAND),
        ("FOLDER_DELETE_COMMAND", FOLDER_DELETE_COMMAND),
        ("TREE_MOVE_COMMAND", TREE_MOVE_COMMAND),
        ("REQUEST_DELETE_COMMAND", REQUEST_DELETE_COMMAND),
        ("EXAMPLE_LIST_COMMAND", EXAMPLE_LIST_COMMAND),
        ("EXAMPLE_LOAD_COMMAND", EXAMPLE_LOAD_COMMAND),
        ("EXAMPLE_SAVE_COMMAND", EXAMPLE_SAVE_COMMAND),
        ("EXAMPLE_DELETE_COMMAND", EXAMPLE_DELETE_COMMAND),
        ("IPC_CONTRACT_VERSION", IPC_CONTRACT_VERSION),
    ] {
        output.push_str(&format!("export const {name} = '{value}' as const;\n"));
    }
    output.push_str(&format!(
        "export const WORKSPACE_FORMAT_VERSION = {WORKSPACE_FORMAT_VERSION} as const;\n"
    ));
    for (name, value) in [
        ("PREVIEW_LIMIT_BYTES", PREVIEW_LIMIT_BYTES),
        ("PREVIEW_EVENT_MAX_BYTES", PREVIEW_EVENT_MAX_BYTES),
        ("BODY_PAGE_MAX_BYTES", BODY_PAGE_MAX_BYTES),
        ("MAX_PATH_PARAMS", MAX_PATH_PARAMS as u64),
        (
            "MAX_PATH_PARAM_VALUE_BYTES",
            MAX_PATH_PARAM_VALUE_BYTES as u64,
        ),
        ("MAX_MULTIPART_FIELDS", MAX_MULTIPART_FIELDS as u64),
        ("MAX_MULTIPART_TEXT_BYTES", MAX_MULTIPART_TEXT_BYTES as u64),
        ("MAX_MULTIPART_FILE_BYTES", MAX_MULTIPART_FILE_BYTES as u64),
        (
            "MAX_MULTIPART_TOTAL_FILE_BYTES",
            MAX_MULTIPART_TOTAL_FILE_BYTES as u64,
        ),
        ("MAX_BINARY_BODY_BYTES", MAX_BINARY_BODY_BYTES as u64),
        ("MAX_FILE_NAME_BYTES", MAX_FILE_NAME_BYTES as u64),
        (
            "MAX_GRAPHQL_VARIABLES_BYTES",
            MAX_GRAPHQL_VARIABLES_BYTES as u64,
        ),
        (
            "MAX_GRAPHQL_OPERATION_NAME_BYTES",
            MAX_GRAPHQL_OPERATION_NAME_BYTES as u64,
        ),
        ("MAX_MULTIPART_KEY_BYTES", MAX_MULTIPART_KEY_BYTES as u64),
    ] {
        output.push_str(&format!("export const {name} = {value} as const;\n"));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{from_value, json, to_value};

    fn envelope(execution_id: &str, sequence: u64) -> ExecutionEventEnvelope {
        ExecutionEventEnvelope {
            execution_id: ExecutionId(execution_id.into()),
            sequence: DecimalU64(sequence),
            timestamp: UtcTimestamp::parse_rfc3339("2026-12-21T00:00:00Z").unwrap(),
        }
    }

    #[test]
    fn versions_are_independent() {
        assert_eq!(WORKSPACE_FORMAT_VERSION, 1);
        assert_eq!(IPC_CONTRACT_VERSION, "2");
        let workspace = WorkspaceOpenResponse {
            workspace_id: "ws-1".into(),
            workspace_name: "Local".into(),
            format_version: 1,
            collections: vec![],
            requests: vec![],
        };
        assert_eq!(to_value(&workspace).unwrap()["formatVersion"], 1);
    }

    #[test]
    fn decimal_u64_roundtrips_above_js_safe_integer_and_max() {
        for value in [
            0_u64,
            9_007_199_254_740_991,
            9_007_199_254_740_993,
            u64::MAX,
        ] {
            let encoded = DecimalU64(value);
            let wire = to_value(encoded).unwrap();
            assert!(wire.is_string(), "u64 must be a JSON string");
            assert_eq!(wire.as_str().unwrap(), value.to_string());
            assert_eq!(from_value::<DecimalU64>(wire).unwrap(), encoded);
        }
    }

    #[test]
    fn decimal_u64_rejects_overflow_signs_floats_leading_zero_and_numbers() {
        for bad in [
            json!("18446744073709551616"),
            json!("-1"),
            json!("+1"),
            json!("01"),
            json!(""),
            json!(" 1"),
            json!("1 "),
            json!("12a"),
            json!("1.0"),
            json!(1),
            json!(9007199254740993_u64),
            json!(1.5),
            json!(-1),
            json!(null),
            json!(true),
        ] {
            assert!(
                from_value::<DecimalU64>(bad.clone()).is_err(),
                "expected rejection for {bad}"
            );
        }
    }

    #[test]
    fn utc_timestamp_normalizes_and_rejects_invalid_strings() {
        let parsed = UtcTimestamp::parse_rfc3339("2026-12-21T08:00:00+08:00").unwrap();
        assert_eq!(to_value(parsed).unwrap(), json!("2026-12-21T00:00:00Z"));
        let wire = json!({
            "status": "ready",
            "contractVersion": "2",
            "timestamp": "2026-12-21T00:00:00Z"
        });
        let health: HealthResponse = from_value(wire).unwrap();
        assert_eq!(health.timestamp.to_rfc3339(), "2026-12-21T00:00:00Z");

        for bad in [
            "not-a-time",
            "2026-12-21 00:00:00",
            "2026-12-21T00:00:00",
            "2026-13-40T00:00:00Z",
            "2026-12-21T25:00:00Z",
            "",
        ] {
            let payload = json!({
                "status": "ready",
                "contractVersion": "2",
                "timestamp": bad
            });
            assert!(
                from_value::<HealthResponse>(payload).is_err(),
                "expected rejection for {bad}"
            );
        }
    }

    #[test]
    fn execution_event_uses_single_tag_and_decimal_string_u64_fields() {
        let event = ExecutionEvent::Progress {
            envelope: envelope("exec-1", 9_007_199_254_740_993),
            received_bytes: DecimalU64(9_007_199_254_740_995),
        };
        let wire = to_value(&event).unwrap();
        assert_eq!(wire["type"], "progress");
        assert_eq!(wire["executionId"], "exec-1");
        assert_eq!(wire["sequence"], "9007199254740993");
        assert_eq!(wire["timestamp"], "2026-12-21T00:00:00Z");
        assert_eq!(wire["receivedBytes"], "9007199254740995");
        assert!(wire.get("payload").is_none());
        assert!(wire.get("kind").is_none());
        assert_eq!(from_value::<ExecutionEvent>(wire).unwrap(), event);

        let completed = ExecutionEvent::Completed {
            envelope: envelope("exec-1", 3),
            status_code: 200,
            duration_ms: DecimalU64(9_007_199_254_740_997),
            body_size_bytes: DecimalU64(u64::MAX),
            preview_truncated: true,
            preview_invalid_utf8: false,
        };
        let wire = to_value(&completed).unwrap();
        assert_eq!(wire["type"], "completed");
        assert_eq!(wire["durationMs"], "9007199254740997");
        assert_eq!(wire["bodySizeBytes"], u64::MAX.to_string());
        assert_eq!(from_value::<ExecutionEvent>(wire).unwrap(), completed);
    }

    #[test]
    fn execution_event_tag_is_the_only_discriminant_and_mismatch_fails() {
        let valid = to_value(ExecutionEvent::Preview {
            envelope: envelope("exec-2", 2),
            text: "hello".into(),
            truncated: false,
            invalid_utf8: false,
        })
        .unwrap();
        let mut missing_text = valid.clone();
        missing_text.as_object_mut().unwrap().remove("text");
        assert!(from_value::<ExecutionEvent>(missing_text).is_err());

        let mut unknown_tag = valid.clone();
        unknown_tag["type"] = json!("responseMetadata");
        assert!(from_value::<ExecutionEvent>(unknown_tag).is_err());

        let mut missing_envelope_field = valid.clone();
        missing_envelope_field
            .as_object_mut()
            .unwrap()
            .remove("executionId");
        assert!(from_value::<ExecutionEvent>(missing_envelope_field).is_err());

        let started = to_value(ExecutionEvent::Started {
            envelope: envelope("exec-2", 1),
        })
        .unwrap();
        assert_eq!(started["type"], "started");
        assert!(started.get("payload").is_none());
    }

    #[test]
    fn failed_event_carries_five_field_api_error_without_dual_discriminant() {
        let event = ExecutionEvent::Failed {
            envelope: envelope("exec-3", 4),
            error: ApiError {
                code: "TIMEOUT".into(),
                message: "Request timed out".into(),
                retryable: true,
                field_errors: vec![],
                details: None,
            },
            duration_ms: DecimalU64(200),
            body_size_bytes: DecimalU64(0),
            http_status: None,
            preview_truncated: false,
            preview_invalid_utf8: false,
        };
        let wire = to_value(&event).unwrap();
        assert_eq!(wire["type"], "failed");
        assert_eq!(wire["error"]["code"], "TIMEOUT");
        assert_eq!(wire["error"]["retryable"], serde_json::Value::Bool(true));
        assert!(wire["error"].get("fieldErrors").is_some());
        assert!(wire.get("payload").is_none());
        assert_eq!(from_value::<ExecutionEvent>(wire).unwrap(), event);
    }

    #[test]
    fn errors_have_five_required_non_secret_fields() {
        let error: ApiError = domain::AppError::validation(
            "Invalid input",
            vec![domain::FieldIssue::new("url", "Required")],
        )
        .into();
        let wire = to_value(error).unwrap();
        assert!(wire.get("code").is_some());
        assert!(wire.get("message").is_some());
        assert!(wire.get("retryable").is_some());
        assert_eq!(wire["fieldErrors"][0]["field"], "url");
        assert_eq!(wire["details"], json!(null));
    }

    #[test]
    fn explicit_contract_domain_conversions_preserve_order_duplicates_and_hooks() {
        let dto = RequestDraft {
            id: None,
            name: None,
            method: "POST".into(),
            url: "http://example.test/x".into(),
            query: vec![KeyValue {
                key: "a".into(),
                value: String::new(),
                enabled: true,
            }],
            headers: vec![
                KeyValue {
                    key: "X-Dup".into(),
                    value: "1".into(),
                    enabled: true,
                },
                KeyValue {
                    key: "X-Dup".into(),
                    value: "2".into(),
                    enabled: false,
                },
            ],
            body_kind: BodyKind::Json,
            body: "{\"a\": 1}".into(),
            form_fields: vec![KeyValue {
                key: "field".into(),
                value: "kept".into(),
                enabled: false,
            }],
            pre_request_script: Some("pre".into()),
            post_response_script: Some("post".into()),
            timeout_ms: DecimalU64(12_345),
            base_revision: None,
            auth_ref: None,
            path_params: vec![],
            multipart_fields: vec![],
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
        };
        let domain_draft: domain::RequestDraft = dto.clone().into();
        assert_eq!(domain_draft.headers.len(), 2);
        assert!(!domain_draft.headers[1].enabled);
        assert_eq!(domain_draft.form_fields.len(), 1);
        assert!(!domain_draft.form_fields[0].enabled);
        assert_eq!(domain_draft.hooks.pre_request.as_deref(), Some("pre"));
        assert_eq!(domain_draft.timeout_ms, 12_345);
        let roundtrip: RequestDraft = domain_draft.into();
        assert_eq!(roundtrip, dto);

        let definition = domain::RequestDefinition {
            id: domain::RequestId("req-1".into()),
            revision: "rev-1".into(),
            name: None,
            method: "GET".into(),
            url: "http://example.test/".into(),
            query: vec![],
            headers: vec![],
            body_kind: domain::BodyKind::None,
            body: String::new(),
            form_fields: vec![],
            path_params: vec![],
            multipart_fields: vec![],
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
            hooks: domain::RequestHooks::default(),
            timeout_ms: 30_000,
            auth_ref: None,
        };
        let definition_dto: RequestDefinition = definition.into();
        assert_eq!(definition_dto.format_version, WORKSPACE_FORMAT_VERSION);
        assert_eq!(to_value(&definition_dto).unwrap()["timeoutMs"], "30000");
    }

    #[test]
    fn form_url_encoded_body_kind_and_form_fields_roundtrip_and_default_for_legacy_payloads() {
        let wire = to_value(BodyKind::FormUrlEncoded).unwrap();
        assert_eq!(wire, json!("formUrlEncoded"));
        assert_eq!(
            from_value::<BodyKind>(json!("formUrlEncoded")).unwrap(),
            BodyKind::FormUrlEncoded
        );
        assert_eq!(to_value(BodyKind::None).unwrap(), json!("none"));
        assert_eq!(to_value(BodyKind::Json).unwrap(), json!("json"));
        assert_eq!(to_value(BodyKind::Raw).unwrap(), json!("raw"));

        let dto = RequestDraft {
            id: None,
            name: None,
            method: "PATCH".into(),
            url: "http://example.test/form".into(),
            query: vec![],
            headers: vec![],
            body_kind: BodyKind::FormUrlEncoded,
            body: String::new(),
            form_fields: vec![
                KeyValue {
                    key: "na me&=".into(),
                    value: "a b中文+%".into(),
                    enabled: true,
                },
                KeyValue {
                    key: "dup".into(),
                    value: "1".into(),
                    enabled: true,
                },
                KeyValue {
                    key: "dup".into(),
                    value: "2".into(),
                    enabled: false,
                },
            ],
            pre_request_script: None,
            post_response_script: None,
            timeout_ms: DecimalU64(30_000),
            base_revision: None,
            auth_ref: None,
            path_params: vec![],
            multipart_fields: vec![],
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
        };
        let wire = to_value(&dto).unwrap();
        assert_eq!(wire["bodyKind"], "formUrlEncoded");
        assert_eq!(wire["formFields"].as_array().unwrap().len(), 3);
        let domain_draft: domain::RequestDraft = dto.clone().into();
        assert_eq!(domain_draft.body_kind, domain::BodyKind::FormUrlEncoded);
        assert_eq!(domain_draft.form_fields.len(), 3);
        assert!(!domain_draft.form_fields[2].enabled);
        let roundtrip: RequestDraft = domain_draft.into();
        assert_eq!(roundtrip, dto);

        // Old DTO payloads without formFields still deserialize with an empty list.
        let mut legacy = wire;
        legacy.as_object_mut().unwrap().remove("formFields");
        let parsed: RequestDraft = from_value(legacy).unwrap();
        assert!(parsed.form_fields.is_empty());
        assert_eq!(parsed.body_kind, BodyKind::FormUrlEncoded);
    }

    #[test]
    fn domain_event_converts_to_wire_and_back() {
        let event = domain::ExecutionEvent {
            envelope: domain::EventEnvelope {
                execution_id: domain::ExecutionId("exec-9".into()),
                sequence: 5,
                timestamp: domain::Timestamp::parse_rfc3339("2026-12-21T08:00:00+08:00").unwrap(),
            },
            kind: domain::ExecutionEventKind::ResponseMetadata {
                status_code: 404,
                headers: vec![domain::KeyValue::enabled("X-A", "1")],
            },
        };
        let wire: ExecutionEvent = event.clone().into();
        let value = to_value(&wire).unwrap();
        assert_eq!(value["type"], "responseMetadata");
        assert_eq!(value["sequence"], "5");
        assert_eq!(value["statusCode"], 404);
        let back: domain::ExecutionEvent = from_value::<ExecutionEvent>(value).unwrap().into();
        assert_eq!(back, event);
    }

    #[test]
    fn body_slice_encodes_exact_bytes_base64() {
        let slice = domain::BodySlice {
            execution_id: domain::ExecutionId("exec-1".into()),
            offset: 2,
            data: vec![0xff, 0x00, b'a'],
            total_bytes: 5,
            eof: true,
            utf8_valid: false,
        };
        let dto: BodySlice = slice.into();
        assert_eq!(dto.returned_bytes, DecimalU64(3));
        assert!(!dto.utf8_valid);
        assert_eq!(
            base64::engine::general_purpose::STANDARD
                .decode(dto.data_base64)
                .unwrap(),
            vec![0xff, 0x00, b'a']
        );
    }

    #[test]
    fn generated_contract_has_single_tag_union_and_command_constants() {
        let generated = typescript_bindings();
        for name in [
            "DecimalU64",
            "UtcTimestamp",
            "WorkspaceOpenResponse",
            "RequestDraft",
            "RequestDefinition",
            "RequestSummary",
            "HistoryPage",
            "HistoryItem",
            "BodySlice",
            "ExecutionEvent",
            "ExecutionEventEnvelope",
            "ApiError",
            "HealthResponse",
        ] {
            assert!(
                generated.contains(&format!("export type {name}")),
                "missing {name}"
            );
        }
        assert!(generated.contains("export const HEALTH_CHECK_COMMAND = 'health_check'"));
        assert!(generated.contains("export const WORKSPACE_OPEN_COMMAND = 'workspace_open'"));
        assert!(generated.contains("export const REQUEST_SAVE_COMMAND = 'request_save'"));
        assert!(generated.contains("\"formUrlEncoded\""));
        assert!(generated.contains("formFields: Array<KeyValue>"));
        assert!(generated.contains("export const PREVIEW_LIMIT_BYTES = 65536"));
        assert!(generated.contains("export const BODY_PAGE_MAX_BYTES = 65536"));
        assert!(!generated.contains("ExecutionEventType"));
        assert!(!generated.contains("ExecutionPayload"));
        let event_decl = generated
            .lines()
            .find(|line| line.starts_with("export type ExecutionEvent ="))
            .unwrap();
        assert!(!event_decl.contains("\"kind\""));
    }

    #[test]
    fn workspace_locked_and_tls_error_codes_keep_frozen_api_error_shape() {
        let locked: ApiError = domain::AppError::workspace_locked().into();
        assert_eq!(locked.code, WORKSPACE_LOCKED_ERROR_CODE);
        assert_eq!(locked.code, "WORKSPACE_LOCKED");
        assert!(locked.retryable);
        assert_eq!(locked.message, "Workspace is locked by another process");
        assert!(locked.field_errors.is_empty());
        assert!(locked.details.is_none());
        let locked_wire = to_value(&locked).unwrap();
        let keys: std::collections::BTreeSet<&str> = locked_wire
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            std::collections::BTreeSet::from([
                "code",
                "message",
                "retryable",
                "fieldErrors",
                "details"
            ])
        );

        let tls: ApiError = domain::AppError::tls_failed().into();
        assert_eq!(tls.code, TLS_ERROR_CODE);
        assert_eq!(tls.code, "TLS_ERROR");
        assert!(!tls.retryable);
        assert_eq!(tls.message, "TLS handshake failed");
        assert!(!tls.message.contains("certificate"));
        assert!(!tls.message.contains("://"));
        assert!(tls.field_errors.is_empty());
        assert!(tls.details.is_none());

        // Contract version, format version and command set stay frozen.
        assert_eq!(IPC_CONTRACT_VERSION, "2");
        assert_eq!(WORKSPACE_FORMAT_VERSION, 1);
        let generated = typescript_bindings();
        assert!(!generated.contains("WORKSPACE_LOCKED"));
        assert!(!generated.contains("TLS_ERROR"));
    }

    #[test]
    fn environment_contract_roundtrips_domain_lists_and_keeps_legacy_open_shape() {
        let env_id = domain::EnvironmentId("env-0123456789abcdef0123456789abcdef".into());
        let secret_ref = domain::build_secret_ref(&env_id, "api_token").unwrap();
        let environment = domain::EnvironmentView {
            id: env_id.clone(),
            name: "Staging".into(),
            revision: "rev-1".into(),
            variables: vec![
                domain::EnvironmentVariableView {
                    variable: domain::EnvironmentVariable::plain("region", "eu-west", true),
                    secret_configured: false,
                },
                domain::EnvironmentVariableView {
                    variable: domain::EnvironmentVariable::plain(
                        "region",
                        "duplicate-disabled",
                        false,
                    ),
                    secret_configured: false,
                },
                domain::EnvironmentVariableView {
                    variable: domain::EnvironmentVariable::secret(
                        "api_token",
                        secret_ref.clone(),
                        true,
                    ),
                    secret_configured: true,
                },
            ],
        };
        let dto: Environment = environment.clone().into();
        let wire = to_value(&dto).unwrap();
        assert_eq!(wire["id"], "env-0123456789abcdef0123456789abcdef");
        assert_eq!(wire["name"], "Staging");
        assert_eq!(wire["revision"], "rev-1");
        assert_eq!(wire["variables"][0]["key"], "region");
        assert_eq!(wire["variables"][0]["value"], "eu-west");
        assert_eq!(wire["variables"][0]["valueKind"], "plain");
        assert_eq!(wire["variables"][0]["secretRef"], serde_json::Value::Null);
        assert_eq!(wire["variables"][0]["secretConfigured"], false);
        assert_eq!(wire["variables"][1]["enabled"], false);
        assert_eq!(wire["variables"][2]["valueKind"], "secret");
        assert_eq!(wire["variables"][2]["value"], serde_json::Value::Null);
        assert_eq!(
            wire["variables"][2]["secretRef"],
            secret_ref.to_uri().as_str()
        );
        assert_eq!(wire["variables"][2]["secretConfigured"], true);
        let back: domain::EnvironmentView =
            from_value::<Environment>(wire).unwrap().try_into().unwrap();
        assert_eq!(back, environment);

        // Legacy variable JSON without valueKind defaults to plain.
        let legacy_variable: EnvironmentVariable = from_value(json!({
            "key": "host", "value": "127.0.0.1", "enabled": true
        }))
        .unwrap();
        assert_eq!(legacy_variable.value_kind, EnvironmentVariableKind::Plain);
        assert_eq!(legacy_variable.value.as_deref(), Some("127.0.0.1"));
        assert_eq!(legacy_variable.secret_ref, None);
        assert!(!legacy_variable.secret_configured);

        let list = domain::EnvironmentListView {
            environments: vec![environment],
            active_environment_id: Some(env_id),
        };
        let list_dto: EnvironmentListResponse = list.clone().into();
        let list_wire = to_value(&list_dto).unwrap();
        assert_eq!(
            list_wire["activeEnvironmentId"],
            "env-0123456789abcdef0123456789abcdef"
        );
        assert_eq!(
            list_wire["environments"][0]["variables"]
                .as_array()
                .unwrap()
                .len(),
            3
        );
        let list_back: domain::EnvironmentListView =
            from_value::<EnvironmentListResponse>(list_wire)
                .unwrap()
                .try_into()
                .unwrap();
        assert_eq!(list_back, list);

        let params: EnvironmentUpdateParams = from_value(json!({
            "environmentId": "env-1",
            "name": "Local",
            "variables": [{"key": "host", "value": "127.0.0.1", "enabled": true}],
            "baseRevision": "rev-1"
        }))
        .unwrap();
        let draft: domain::EnvironmentDraft = params.try_into().unwrap();
        assert_eq!(draft.id.0, "env-1");
        assert_eq!(draft.base_revision.as_deref(), Some("rev-1"));
        assert_eq!(draft.variables[0].value.as_deref(), Some("127.0.0.1"));
        assert_eq!(
            draft.variables[0].value_kind,
            domain::EnvironmentVariableKind::Plain
        );

        // Secret update params keep null secretRef/value until the server derives the ref.
        let secret_params: EnvironmentUpdateParams = from_value(json!({
            "environmentId": "env-1",
            "name": "Local",
            "variables": [{"key": "api_token", "valueKind": "secret", "enabled": true}],
            "baseRevision": "rev-1"
        }))
        .unwrap();
        let secret_draft: domain::EnvironmentDraft = secret_params.try_into().unwrap();
        assert_eq!(
            secret_draft.variables[0].value_kind,
            domain::EnvironmentVariableKind::Secret
        );
        assert_eq!(secret_draft.variables[0].secret_ref, None);

        // Existing workspace_open response shape stays frozen (no environment fields added).
        let open: WorkspaceOpenResponse = domain::WorkspaceView {
            workspace_id: "ws-1".into(),
            workspace_name: "Local".into(),
            format_version: 1,
            collections: vec![],
            requests: vec![],
        }
        .into();
        let open_wire = to_value(open).unwrap();
        let keys: std::collections::BTreeSet<&str> = open_wire
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            std::collections::BTreeSet::from([
                "workspaceId",
                "workspaceName",
                "formatVersion",
                "collections",
                "requests"
            ])
        );
    }

    #[test]
    fn variable_unresolved_error_keeps_frozen_shape_and_names_only() {
        let error: ApiError = domain::AppError::variable_unresolved(vec![
            domain::FieldIssue::new("url", "Unresolved variable: host"),
            domain::FieldIssue::new("headers[0].value", "Unclosed variable reference"),
        ])
        .into();
        assert_eq!(error.code, VARIABLE_UNRESOLVED_ERROR_CODE);
        assert_eq!(error.code, "VARIABLE_UNRESOLVED");
        assert!(!error.retryable);
        assert_eq!(error.message, "Unresolved variable references");
        assert_eq!(error.field_errors[0].field, "url");
        assert_eq!(error.field_errors[0].message, "Unresolved variable: host");
        assert!(error.details.is_none());
        let wire = to_value(&error).unwrap();
        let keys: std::collections::BTreeSet<&str> = wire
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            std::collections::BTreeSet::from([
                "code",
                "message",
                "retryable",
                "fieldErrors",
                "details"
            ])
        );
        assert_eq!(
            environment_not_found_for_contract().code,
            ENVIRONMENT_NOT_FOUND_ERROR_CODE
        );
    }

    fn environment_not_found_for_contract() -> ApiError {
        domain::AppError::environment_not_found().into()
    }

    #[test]
    fn generated_contract_includes_environment_types_and_command_constants() {
        let generated = typescript_bindings();
        for name in [
            "Environment",
            "EnvironmentListResponse",
            "EnvironmentCreateParams",
            "EnvironmentUpdateParams",
            "EnvironmentDeleteParams",
            "EnvironmentSetActiveParams",
        ] {
            assert!(
                generated.contains(&format!("export type {name}")),
                "missing {name}"
            );
        }
        for command in [
            "environment_list",
            "environment_create",
            "environment_update",
            "environment_delete",
            "environment_set_active",
        ] {
            assert!(generated.contains(command), "missing command {command}");
        }
        assert!(generated.contains("activeEnvironmentId: string | null"));
        assert!(generated.contains("baseRevision: string | null"));
        // Environment CRUD uses new Commands; existing command constants unchanged.
        assert!(generated.contains("export const WORKSPACE_OPEN_COMMAND = 'workspace_open'"));
        assert!(generated.contains("export const REQUEST_SAVE_COMMAND = 'request_save'"));
        assert!(!generated.contains("VARIABLE_UNRESOLVED"));
    }

    fn auth_view(
        id: &str,
        spec: domain::AuthConfigSpec,
        secret_configured: bool,
    ) -> domain::AuthConfigView {
        let config = domain::build_auth_config(
            domain::AuthId(id.into()),
            "Config".into(),
            "rev-1".into(),
            &spec,
        )
        .unwrap();
        domain::AuthConfigView {
            config,
            secret_configured,
        }
    }

    #[test]
    fn auth_config_dto_roundtrips_all_types_with_type_wire_field_and_secret_refs_only() {
        let bearer_id = "auth-0123456789abcdef0123456789abcdef";
        let bearer = auth_view(bearer_id, domain::AuthConfigSpec::bearer(), true);
        let dto: AuthConfig = bearer.clone().into();
        let wire = to_value(&dto).unwrap();
        assert_eq!(wire["id"], bearer_id);
        assert_eq!(wire["name"], "Config");
        assert_eq!(wire["type"], "bearer");
        assert_eq!(wire["revision"], "rev-1");
        assert_eq!(
            wire["tokenSecretRef"],
            format!("keychain://apix-rust/auth/{bearer_id}/token")
        );
        assert_eq!(wire["secretConfigured"], true);
        assert!(wire.get("authType").is_none());
        assert!(wire["username"].is_null());
        assert!(wire["passwordSecretRef"].is_null());
        assert!(wire["apiKeyName"].is_null());
        assert!(wire["apiKeyLocation"].is_null());
        assert!(wire["apiKeyValueSecretRef"].is_null());
        let keys: std::collections::BTreeSet<&str> = wire
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(
            keys,
            std::collections::BTreeSet::from([
                "id",
                "name",
                "type",
                "revision",
                "tokenSecretRef",
                "username",
                "passwordSecretRef",
                "apiKeyName",
                "apiKeyLocation",
                "apiKeyValueSecretRef",
                "secretConfigured",
            ])
        );
        let back: domain::AuthConfigView =
            from_value::<AuthConfig>(wire).unwrap().try_into().unwrap();
        assert_eq!(back, bearer);

        let basic_id = "auth-11111111111111111111111111111111";
        let basic = auth_view(
            basic_id,
            domain::AuthConfigSpec {
                auth_type: domain::AuthType::Basic,
                username: Some("alice".into()),
                api_key_name: None,
                api_key_location: None,
            },
            false,
        );
        let wire = to_value(AuthConfig::from(basic.clone())).unwrap();
        assert_eq!(wire["type"], "basic");
        assert_eq!(wire["username"], "alice");
        assert_eq!(
            wire["passwordSecretRef"],
            format!("keychain://apix-rust/auth/{basic_id}/password")
        );
        assert!(wire["tokenSecretRef"].is_null());
        let back: domain::AuthConfigView =
            from_value::<AuthConfig>(wire).unwrap().try_into().unwrap();
        assert_eq!(back, basic);

        for (location, wire_location, id, secret_name) in [
            (
                domain::ApiKeyLocation::Header,
                "header",
                "auth-22222222222222222222222222222222",
                "X-Api-Key",
            ),
            (
                domain::ApiKeyLocation::Query,
                "query",
                "auth-33333333333333333333333333333333",
                "api_key",
            ),
        ] {
            let view = auth_view(
                id,
                domain::AuthConfigSpec {
                    auth_type: domain::AuthType::ApiKey,
                    username: None,
                    api_key_name: Some(secret_name.into()),
                    api_key_location: Some(location),
                },
                true,
            );
            let wire = to_value(AuthConfig::from(view.clone())).unwrap();
            assert_eq!(wire["type"], "apiKey");
            assert_eq!(wire["apiKeyName"], secret_name);
            assert_eq!(wire["apiKeyLocation"], wire_location);
            assert_eq!(
                wire["apiKeyValueSecretRef"],
                format!("keychain://apix-rust/auth/{id}/apiKey")
            );
            assert!(wire["username"].is_null());
            assert!(wire["passwordSecretRef"].is_null());
            let back: domain::AuthConfigView =
                from_value::<AuthConfig>(wire).unwrap().try_into().unwrap();
            assert_eq!(back, view);
        }

        let list: AuthListResponse = domain::AuthConfigList {
            auth_configs: vec![bearer],
        }
        .into();
        assert_eq!(to_value(&list).unwrap()["authConfigs"][0]["type"], "bearer");
    }

    #[test]
    fn auth_config_dto_back_conversion_rejects_type_field_mixups_and_foreign_refs() {
        let id = "auth-0123456789abcdef0123456789abcdef";
        let valid_bearer = serde_json::json!({
            "id": id,
            "name": "Config",
            "type": "bearer",
            "revision": "rev-1",
            "tokenSecretRef": format!("keychain://apix-rust/auth/{id}/token"),
            "username": null,
            "passwordSecretRef": null,
            "apiKeyName": null,
            "apiKeyLocation": null,
            "apiKeyValueSecretRef": null,
            "secretConfigured": false
        });

        let mut with_extra = valid_bearer.clone();
        with_extra["username"] = json!("alice");
        let error =
            <domain::AuthConfigView>::try_from(from_value::<AuthConfig>(with_extra).unwrap())
                .unwrap_err();
        assert_eq!(error.code, domain::error_codes::INVALID_INPUT);
        assert!(error.field_errors.iter().any(|issue| issue.field == "type"));

        let mut missing_ref = valid_bearer.clone();
        missing_ref["tokenSecretRef"] = json!(null);
        let error =
            <domain::AuthConfigView>::try_from(from_value::<AuthConfig>(missing_ref).unwrap())
                .unwrap_err();
        assert_eq!(error.field_errors[0].field, "secretRef");

        let mut foreign_ref = valid_bearer.clone();
        foreign_ref["tokenSecretRef"] =
            json!("keychain://apix-rust/auth/auth-ffffffffffffffffffffffffffffffff/token");
        let error =
            <domain::AuthConfigView>::try_from(from_value::<AuthConfig>(foreign_ref).unwrap())
                .unwrap_err();
        assert_eq!(error.code, domain::error_codes::INVALID_INPUT);
        assert!(error
            .field_errors
            .iter()
            .any(|issue| issue.field == "tokenSecretRef"));

        let mut malformed_ref = valid_bearer.clone();
        malformed_ref["tokenSecretRef"] = json!("keychain://other/auth/token");
        let error =
            <domain::AuthConfigView>::try_from(from_value::<AuthConfig>(malformed_ref).unwrap())
                .unwrap_err();
        assert_eq!(error.field_errors[0].field, "secretRef");

        let api_key_without_location = serde_json::json!({
            "id": id,
            "name": "Config",
            "type": "apiKey",
            "revision": "rev-1",
            "tokenSecretRef": null,
            "username": null,
            "passwordSecretRef": null,
            "apiKeyName": "X-Api-Key",
            "apiKeyLocation": null,
            "apiKeyValueSecretRef": format!("keychain://apix-rust/auth/{id}/apiKey"),
            "secretConfigured": false
        });
        let error = <domain::AuthConfigView>::try_from(
            from_value::<AuthConfig>(api_key_without_location).unwrap(),
        )
        .unwrap_err();
        assert_eq!(error.field_errors[0].field, "apiKeyLocation");

        let basic_with_token_ref = serde_json::json!({
            "id": id,
            "name": "Config",
            "type": "basic",
            "revision": "rev-1",
            "tokenSecretRef": format!("keychain://apix-rust/auth/{id}/token"),
            "username": "alice",
            "passwordSecretRef": format!("keychain://apix-rust/auth/{id}/password"),
            "apiKeyName": null,
            "apiKeyLocation": null,
            "apiKeyValueSecretRef": null,
            "secretConfigured": false
        });
        let error = <domain::AuthConfigView>::try_from(
            from_value::<AuthConfig>(basic_with_token_ref).unwrap(),
        )
        .unwrap_err();
        assert!(error.field_errors.iter().any(|issue| issue.field == "type"));
    }

    #[test]
    fn auth_params_convert_to_domain_and_request_auth_ref_is_optional_on_the_wire() {
        let create: AuthCreateParams = from_value(json!({
            "name": "Basic auth",
            "type": "basic",
            "username": "alice"
        }))
        .unwrap();
        let create_domain: domain::AuthConfigCreate = create.into();
        assert_eq!(create_domain.name, "Basic auth");
        assert_eq!(create_domain.spec.auth_type, domain::AuthType::Basic);
        assert_eq!(create_domain.spec.username.as_deref(), Some("alice"));

        let update: AuthUpdateParams = from_value(json!({
            "authId": "auth-0123456789abcdef0123456789abcdef",
            "name": "API key",
            "type": "apiKey",
            "apiKeyName": "X-Api-Key",
            "apiKeyLocation": "header",
            "baseRevision": "rev-1"
        }))
        .unwrap();
        let update_domain: domain::AuthConfigDraft = update.into();
        assert_eq!(update_domain.id.0, "auth-0123456789abcdef0123456789abcdef");
        assert_eq!(update_domain.spec.auth_type, domain::AuthType::ApiKey);
        assert_eq!(
            update_domain.spec.api_key_name.as_deref(),
            Some("X-Api-Key")
        );
        assert_eq!(
            update_domain.spec.api_key_location,
            Some(domain::ApiKeyLocation::Header)
        );
        assert_eq!(update_domain.base_revision.as_deref(), Some("rev-1"));

        let delete: AuthDeleteParams = from_value(json!({
            "authId": "auth-0123456789abcdef0123456789abcdef"
        }))
        .unwrap();
        assert_eq!(delete.auth_id, "auth-0123456789abcdef0123456789abcdef");
        let set: AuthSetSecretParams = from_value(json!({
            "authId": "auth-0123456789abcdef0123456789abcdef",
            "value": "synthetic-value"
        }))
        .unwrap();
        assert_eq!(set.value, "synthetic-value");
        let clear: AuthClearSecretParams = from_value(json!({
            "authId": "auth-0123456789abcdef0123456789abcdef"
        }))
        .unwrap();
        assert_eq!(clear.auth_id, "auth-0123456789abcdef0123456789abcdef");

        let legacy = json!({
            "id": null,
            "method": "GET",
            "url": "http://example.test/",
            "query": [],
            "headers": [],
            "bodyKind": "none",
            "body": "",
            "preRequestScript": null,
            "postResponseScript": null,
            "timeoutMs": "30000",
            "baseRevision": null
        });
        let legacy_draft: RequestDraft = from_value(legacy.clone()).unwrap();
        assert_eq!(legacy_draft.auth_ref, None);
        let mut with_auth = legacy;
        with_auth["authRef"] = json!("auth-0123456789abcdef0123456789abcdef");
        let auth_draft: RequestDraft = from_value(with_auth).unwrap();
        assert_eq!(
            auth_draft.auth_ref.as_deref(),
            Some("auth-0123456789abcdef0123456789abcdef")
        );
        let domain_draft: domain::RequestDraft = auth_draft.into();
        assert_eq!(
            domain_draft.auth_ref.as_deref(),
            Some("auth-0123456789abcdef0123456789abcdef")
        );
        let roundtrip: RequestDraft = domain_draft.into();
        assert_eq!(
            to_value(&roundtrip).unwrap()["authRef"],
            "auth-0123456789abcdef0123456789abcdef"
        );

        let legacy_definition = json!({
            "formatVersion": 1,
            "id": "req-1",
            "revision": "rev-1",
            "method": "GET",
            "url": "http://example.test/",
            "query": [],
            "headers": [],
            "bodyKind": "none",
            "body": "",
            "preRequestScript": null,
            "postResponseScript": null,
            "timeoutMs": "30000"
        });
        let definition: RequestDefinition = from_value(legacy_definition).unwrap();
        assert_eq!(definition.auth_ref, None);
    }

    #[test]
    fn generated_contract_includes_auth_types_commands_and_error_codes() {
        let generated = typescript_bindings();
        for name in [
            "AuthType",
            "ApiKeyLocation",
            "AuthConfig",
            "AuthListResponse",
            "AuthCreateParams",
            "AuthUpdateParams",
            "AuthDeleteParams",
            "AuthSetSecretParams",
            "AuthClearSecretParams",
        ] {
            assert!(
                generated.contains(&format!("export type {name}")),
                "missing {name}"
            );
        }
        for command in [
            "auth_list",
            "auth_create",
            "auth_update",
            "auth_delete",
            "auth_set_secret",
            "auth_clear_secret",
        ] {
            assert!(generated.contains(command), "missing command {command}");
        }
        assert!(generated.contains("export type AuthType = \"bearer\" | \"basic\" | \"apiKey\";"));
        assert!(generated.contains("export type ApiKeyLocation = \"header\" | \"query\";"));
        assert!(generated.contains("authRef: string | null"));
        assert!(generated.contains("type: AuthType"));
        // Error codes stay in Rust constants (they are dynamic code strings on the wire).
        assert_eq!(AUTH_NOT_FOUND_ERROR_CODE, "AUTH_NOT_FOUND");
        assert_eq!(KEYCHAIN_UNAVAILABLE_ERROR_CODE, "KEYCHAIN_UNAVAILABLE");
        assert_eq!(SECRET_NOT_FOUND_ERROR_CODE, "SECRET_NOT_FOUND");
        let error: ApiError = domain::AppError::keychain_unavailable().into();
        assert_eq!(error.code, KEYCHAIN_UNAVAILABLE_ERROR_CODE);
        assert!(!error.retryable);
        let error: ApiError = domain::AppError::secret_not_found().into();
        assert_eq!(error.code, SECRET_NOT_FOUND_ERROR_CODE);
        assert!(!error.retryable);
        let error: ApiError = domain::AppError::auth_not_found().into();
        assert_eq!(error.code, AUTH_NOT_FOUND_ERROR_CODE);
        assert!(!error.retryable);
        // Existing constants and versions are unchanged.
        assert_eq!(IPC_CONTRACT_VERSION, "2");
        assert_eq!(WORKSPACE_FORMAT_VERSION, 1);
    }

    #[test]
    fn environment_secret_contract_exposes_command_params_types_and_rejects_bad_refs() {
        let generated = typescript_bindings();
        for needle in [
            "export type EnvironmentVariableKind = \"plain\" | \"secret\";",
            "valueKind: EnvironmentVariableKind",
            "value: string | null",
            "secretRef: string | null",
            "secretConfigured: boolean",
            "export type EnvironmentSetSecretParams = { environmentId: string, key: string, value: string, };",
            "export type EnvironmentClearSecretParams = { environmentId: string, key: string, };",
            "ENVIRONMENT_SET_SECRET_COMMAND = 'environment_set_secret'",
            "ENVIRONMENT_CLEAR_SECRET_COMMAND = 'environment_clear_secret'",
        ] {
            assert!(generated.contains(needle), "missing: {needle}");
        }

        let set_params: EnvironmentSetSecretParams = from_value(json!({
            "environmentId": "env-1",
            "key": "api_token",
            "value": "synthetic-value"
        }))
        .unwrap();
        assert_eq!(set_params.key, "api_token");
        let set_wire = to_value(&set_params).unwrap();
        assert_eq!(set_wire["environmentId"], "env-1");
        assert_eq!(set_wire["key"], "api_token");
        let clear_params: EnvironmentClearSecretParams = from_value(json!({
            "environmentId": "env-1",
            "key": "api_token"
        }))
        .unwrap();
        assert_eq!(clear_params.environment_id, "env-1");

        let vars = vec![
            EnvironmentVariable {
                key: "api_token".into(),
                enabled: true,
                value_kind: EnvironmentVariableKind::Secret,
                value: None,
                secret_ref: None,
                secret_configured: false,
            },
            EnvironmentVariable {
                key: "plain".into(),
                enabled: true,
                value_kind: EnvironmentVariableKind::Plain,
                value: Some("x".into()),
                secret_ref: None,
                secret_configured: false,
            },
        ];
        let params = EnvironmentUpdateParams {
            environment_id: "env-1".into(),
            name: "S".into(),
            variables: vars,
            base_revision: Some("rev-1".into()),
        };
        let draft: domain::EnvironmentDraft = params.try_into().unwrap();
        assert_eq!(
            draft.variables[0].value_kind,
            domain::EnvironmentVariableKind::Secret
        );
        assert_eq!(draft.variables[0].value, None);
        assert_eq!(draft.variables[0].secret_ref, None);
        assert_eq!(draft.variables[1].value.as_deref(), Some("x"));

        let bad_params: EnvironmentUpdateParams = from_value(json!({
            "environmentId": "env-1",
            "name": "S",
            "variables": [{
                "key": "api_token",
                "enabled": true,
                "valueKind": "secret",
                "secretRef": "keychain://other/evil"
            }],
            "baseRevision": "rev-1"
        }))
        .unwrap();
        let result: Result<domain::EnvironmentDraft, Vec<domain::FieldIssue>> =
            bad_params.try_into();
        let issues = result.unwrap_err();
        assert_eq!(issues[0].field, "variables[0].secretRef");
    }

    #[test]
    fn collection_tree_contract_roundtrips_nodes_placement_params_and_commands() {
        let folder_id = "fld-0123456789abcdef0123456789abcdef";
        let request_id = "req-0123456789abcdef0123456789abcdef";
        let revision = "rev-0123456789abcdef0123456789abcdef";
        let collection = domain::Collection::new(
            "col-default".into(),
            "Default".into(),
            Some(revision.into()),
            vec![domain::CollectionNode::Folder {
                id: folder_id.into(),
                name: "Auth".into(),
                children: vec![domain::CollectionNode::Request {
                    request_id: request_id.into(),
                }],
            }],
        );
        let view = domain::WorkspaceView {
            workspace_id: "ws-1".into(),
            workspace_name: "Local".into(),
            format_version: 1,
            collections: vec![collection],
            requests: vec![domain::RequestSummary {
                id: domain::RequestId(request_id.into()),
                name: Some("Login".into()),
                method: "POST".into(),
                url: "http://example.test/login".into(),
                revision: "rev-req".into(),
            }],
        };
        let dto: WorkspaceOpenResponse = view.into();
        let wire = to_value(&dto).unwrap();
        assert_eq!(wire["collections"][0]["id"], "col-default");
        assert_eq!(wire["collections"][0]["revision"], revision);
        assert_eq!(wire["collections"][0]["requestIds"][0], request_id);
        assert_eq!(wire["collections"][0]["nodes"][0]["kind"], "folder");
        assert_eq!(
            wire["collections"][0]["nodes"][0]["children"][0]["kind"],
            "request"
        );
        assert_eq!(
            wire["collections"][0]["nodes"][0]["children"][0]["requestId"],
            request_id
        );
        assert_eq!(wire["requests"][0]["name"], "Login");
        let back: WorkspaceOpenResponse = from_value(wire.clone()).unwrap();
        assert_eq!(to_value(back).unwrap(), wire);

        // Legacy open payload without revision/nodes still deserializes? CollectionSummary
        // requires the new fields, so old consumers only read requestIds; old collection files
        // are mapped by the adapter to revision=null and root request nodes.
        let legacy_collection = to_value(CollectionSummary::from(domain::Collection::new(
            "col-default".into(),
            "Default".into(),
            None,
            vec![domain::CollectionNode::Request {
                request_id: request_id.into(),
            }],
        )))
        .unwrap();
        assert!(legacy_collection["revision"].is_null());
        assert_eq!(legacy_collection["nodes"][0]["kind"], "request");
        assert_eq!(legacy_collection["requestIds"][0], request_id);

        // RequestDraft name is optional on the wire; definition/summary omit None.
        let legacy_draft = json!({
            "id": null,
            "method": "GET",
            "url": "http://example.test/",
            "query": [],
            "headers": [],
            "bodyKind": "none",
            "body": "",
            "preRequestScript": null,
            "postResponseScript": null,
            "timeoutMs": "30000",
            "baseRevision": null
        });
        let parsed: RequestDraft = from_value(legacy_draft.clone()).unwrap();
        assert_eq!(parsed.name, None);
        let with_name: RequestDraft = from_value({
            let mut value = legacy_draft;
            value["name"] = json!("Login");
            value
        })
        .unwrap();
        assert_eq!(with_name.name.as_deref(), Some("Login"));
        let domain_draft: domain::RequestDraft = with_name.clone().into();
        assert_eq!(domain_draft.name.as_deref(), Some("Login"));
        let roundtrip: RequestDraft = domain_draft.into();
        assert_eq!(roundtrip.name.as_deref(), Some("Login"));
        let unnamed_definition = RequestDefinition {
            format_version: 1,
            id: request_id.into(),
            revision: "rev-req".into(),
            name: None,
            method: "GET".into(),
            url: "http://example.test/".into(),
            query: vec![],
            headers: vec![],
            body_kind: BodyKind::None,
            body: String::new(),
            form_fields: vec![],
            pre_request_script: None,
            post_response_script: None,
            timeout_ms: DecimalU64(30_000),
            auth_ref: None,
            path_params: vec![],
            multipart_fields: vec![],
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
        };
        assert!(to_value(&unnamed_definition).unwrap().get("name").is_none());
        let named_definition = RequestDefinition {
            name: Some("Named".into()),
            ..unnamed_definition
        };
        assert_eq!(to_value(&named_definition).unwrap()["name"], "Named");

        // RequestSaveParams placement is optional; placement keys are camelCase.
        let save_without_placement: RequestSaveParams = from_value(json!({
            "draft": legacy_draft_or_default()
        }))
        .unwrap();
        assert_eq!(save_without_placement.placement, None);
        let placement: RequestPlacement = from_value(json!({
            "collectionId": "col-default",
            "parentFolderId": folder_id,
            "index": 2,
            "baseRevision": revision
        }))
        .unwrap();
        let placement_domain: domain::RequestPlacement = placement.clone().into();
        assert_eq!(placement_domain.collection_id, "col-default");
        assert_eq!(
            placement_domain.parent_folder_id.as_deref(),
            Some(folder_id)
        );
        assert_eq!(placement_domain.index, Some(2));
        let save_with_placement: RequestSaveParams = from_value(json!({
            "draft": legacy_draft_or_default(),
            "placement": to_value(&placement).unwrap()
        }))
        .unwrap();
        assert_eq!(save_with_placement.placement, Some(placement));
        let wire = to_value(save_with_placement).unwrap();
        assert_eq!(wire["placement"]["collectionId"], "col-default");
        assert_eq!(wire["placement"]["parentFolderId"], folder_id);
        assert!(wire["placement"].get("index").is_some());

        let tree_move: TreeMoveParams = from_value(json!({
            "collectionId": "col-default",
            "nodeKind": "folder",
            "nodeId": folder_id,
            "targetParentFolderId": null,
            "targetIndex": 0,
            "baseRevision": revision
        }))
        .unwrap();
        assert_eq!(tree_move.node_kind, TreeNodeKind::Folder);
        let wire = to_value(TreeMoveParams {
            node_kind: TreeNodeKind::Request,
            ..tree_move
        })
        .unwrap();
        assert_eq!(wire["nodeKind"], "request");
        assert!(from_value::<CollectionNode>(json!({"kind": "unknown"})).is_err());

        // All DTO param shapes accept the frozen JSON keys.
        let _: CollectionCreateParams = from_value(json!({"name": "X"})).unwrap();
        let _: CollectionUpdateParams = from_value(json!({
            "collectionId": "col-default", "name": "X", "baseRevision": null
        }))
        .unwrap();
        let _: CollectionDeleteParams = from_value(json!({"collectionId": "col-default"})).unwrap();
        let _: FolderCreateParams = from_value(json!({
            "collectionId": "col-default",
            "parentFolderId": null,
            "name": "Auth",
            "baseRevision": revision
        }))
        .unwrap();
        let _: FolderUpdateParams = from_value(json!({
            "collectionId": "col-default",
            "folderId": folder_id,
            "name": "Auth2",
            "baseRevision": revision
        }))
        .unwrap();
        let _: FolderDeleteParams = from_value(json!({
            "collectionId": "col-default",
            "folderId": folder_id,
            "baseRevision": revision
        }))
        .unwrap();
        let _: RequestDeleteParams = from_value(json!({"requestId": request_id})).unwrap();

        let generated = typescript_bindings();
        for needle in [
            "export type CollectionNode =",
            "\"kind\": \"folder\"",
            "requestId: string",
            "export type RequestPlacement =",
            "parentFolderId: string | null",
            "index: number | null",
            "export type TreeNodeKind = \"folder\" | \"request\";",
            "export type RequestSaveParams = { draft: RequestDraft, placement?: RequestPlacement, };",
            "export type CollectionSummary = { id: string, name: string, revision: string | null, nodes: Array<CollectionNode>, ",
            "name?: string",
            "COLLECTION_CREATE_COMMAND = 'collection_create'",
            "COLLECTION_UPDATE_COMMAND = 'collection_update'",
            "COLLECTION_DELETE_COMMAND = 'collection_delete'",
            "FOLDER_CREATE_COMMAND = 'folder_create'",
            "FOLDER_UPDATE_COMMAND = 'folder_update'",
            "FOLDER_DELETE_COMMAND = 'folder_delete'",
            "TREE_MOVE_COMMAND = 'tree_move'",
            "REQUEST_DELETE_COMMAND = 'request_delete'",
        ] {
            assert!(generated.contains(needle), "missing: {needle}");
        }
        assert_eq!(COLLECTION_NOT_FOUND_ERROR_CODE, "COLLECTION_NOT_FOUND");
        assert_eq!(FOLDER_NOT_FOUND_ERROR_CODE, "FOLDER_NOT_FOUND");
        assert!(!domain::AppError::collection_not_found().retryable);
        assert!(!domain::AppError::folder_not_found().retryable);
        assert_eq!(
            domain::AppError::collection_not_found().message,
            "Collection was not found"
        );
        assert_eq!(
            domain::AppError::folder_not_found().message,
            "Folder was not found"
        );
        assert_eq!(IPC_CONTRACT_VERSION, "2");
        assert_eq!(WORKSPACE_FORMAT_VERSION, 1);
    }

    fn legacy_draft_or_default() -> serde_json::Value {
        json!({
            "id": null,
            "method": "GET",
            "url": "http://example.test/",
            "query": [],
            "headers": [],
            "bodyKind": "none",
            "body": "",
            "preRequestScript": null,
            "postResponseScript": null,
            "timeoutMs": "30000",
            "baseRevision": null
        })
    }

    #[test]
    fn saved_example_contract_roundtrips_dtos_decimals_and_commands() {
        let request_id = "req-0123456789abcdef0123456789abcdef";
        let example_id = "ex-0123456789abcdef0123456789abcdef";
        let revision = "rev-0123456789abcdef0123456789abcdef";
        let draft_json = json!({
            "id": null,
            "requestId": request_id,
            "name": "Login success",
            "request": {
                "method": "POST",
                "url": "http://127.0.0.1:8787/login",
                "query": [],
                "headers": [{"key": "Accept", "value": "application/json", "enabled": true}],
                "bodyKind": "json",
                "body": "{\"user\":\"demo\"}",
                "formFields": [],
                "preRequestScript": null,
                "postResponseScript": null,
                "timeoutMs": "5000",
                "authRef": null,
                "pathParams": [],
                "multipartFields": [],
                "bodyFileName": null,
                "graphqlVariables": "",
                "graphqlOperationName": null
            },
            "response": {
                "status": 200,
                "headers": [{"key": "Content-Type", "value": "application/json"}],
                "body": "{\"ok\":true,\"userId\":1001}",
                "bodyTruncated": false,
                "bodyInvalidUtf8": false,
                "bodyBytes": "42",
                "durationMs": "8"
            },
            "baseRevision": null
        });
        let draft: SavedExampleDraft = from_value(draft_json.clone()).unwrap();
        let wire = to_value(&draft).unwrap();
        assert_eq!(wire, draft_json);
        assert_eq!(wire["request"]["timeoutMs"], "5000");
        assert_eq!(wire["response"]["bodyBytes"], "42");
        assert_eq!(wire["response"]["durationMs"], "8");
        let domain_draft: domain::SavedExampleDraft = draft.clone().into();
        assert_eq!(domain_draft.request.timeout_ms, 5000);
        assert_eq!(domain_draft.request.body_kind, domain::BodyKind::Json);
        assert_eq!(domain_draft.response.as_ref().unwrap().body_bytes, 42);
        assert_eq!(domain_draft.response.as_ref().unwrap().duration_ms, Some(8));

        // The request snapshot DTO on its own roundtrips and rejects non-canonical decimals.
        let request_dto: SavedExampleRequest = from_value(wire["request"].clone()).unwrap();
        let request_back: domain::SavedExampleRequest = request_dto.clone().into();
        assert_eq!(request_back.timeout_ms, 5000);
        let mut bad_timeout = wire["request"].clone();
        bad_timeout["timeoutMs"] = json!("05000");
        assert!(from_value::<SavedExampleRequest>(bad_timeout).is_err());

        // Nullable response and nullable durationMs.
        let mut no_response = draft_json.clone();
        no_response["response"] = serde_json::Value::Null;
        let parsed: SavedExampleDraft = from_value(no_response).unwrap();
        assert!(parsed.response.is_none());
        let no_duration = json!({
            "status": 204,
            "headers": [],
            "body": "",
            "bodyTruncated": false,
            "bodyInvalidUtf8": false,
            "bodyBytes": "0",
            "durationMs": null
        });
        let response: SavedExampleResponse = from_value(no_duration).unwrap();
        assert!(response.duration_ms.is_none());
        let mut bad_bytes = to_value(&response).unwrap();
        bad_bytes["bodyBytes"] = json!("-1");
        assert!(from_value::<SavedExampleResponse>(bad_bytes).is_err());
        let response: SavedExampleResponse = from_value(json!({
            "status": 200,
            "headers": [{"key": "Content-Type", "value": "application/json"}],
            "body": "{\"ok\":true,\"userId\":1001}",
            "bodyTruncated": false,
            "bodyInvalidUtf8": false,
            "bodyBytes": "42",
            "durationMs": "8"
        }))
        .unwrap();

        let list_json = json!({
            "requestId": request_id,
            "examples": [
                {
                    "id": example_id,
                    "requestId": request_id,
                    "name": "Login success",
                    "revision": revision,
                    "order": 1,
                    "responseStatus": 200
                },
                {
                    "id": "ex-ffffffffffffffffffffffffffffffff",
                    "requestId": request_id,
                    "name": "No response",
                    "revision": revision,
                    "order": 2,
                    "responseStatus": null
                }
            ]
        });
        let list: SavedExampleListResponse = from_value(list_json.clone()).unwrap();
        assert_eq!(to_value(&list).unwrap(), list_json);
        assert_eq!(list.examples[0].order, 1);
        assert_eq!(list.examples[1].response_status, None);

        let domain_list = domain::SavedExampleList {
            request_id: request_id.into(),
            examples: vec![domain::SavedExampleSummary {
                id: example_id.into(),
                request_id: request_id.into(),
                name: "Login success".into(),
                revision: revision.into(),
                order: 1,
                response_status: Some(200),
            }],
        };
        let converted: SavedExampleListResponse = domain_list.into();
        assert_eq!(converted.examples[0].id, example_id);

        let example_dto: SavedExample = SavedExample {
            format_version: WORKSPACE_FORMAT_VERSION,
            id: example_id.into(),
            request_id: request_id.into(),
            revision: revision.into(),
            order: 1,
            name: "Login success".into(),
            request: request_dto,
            response: Some(response.clone()),
        };
        let example_wire = to_value(&example_dto).unwrap();
        assert_eq!(example_wire["formatVersion"], 1);
        assert_eq!(example_wire["request"]["method"], "POST");
        assert_eq!(example_wire["response"]["status"], 200);
        let parsed_example: SavedExample = from_value(example_wire).unwrap();
        assert_eq!(parsed_example, example_dto);
        let domain_example: domain::SavedExample = domain::SavedExample {
            id: example_id.into(),
            request_id: request_id.into(),
            revision: revision.into(),
            order: 1,
            name: "Login success".into(),
            request: request_back,
            response: Some(example_dto.response.clone().unwrap().into()),
        };
        let converted_example: SavedExample = domain_example.into();
        assert_eq!(converted_example.format_version, 1);
        assert_eq!(converted_example.order, 1);
        assert_eq!(converted_example.request.timeout_ms, DecimalU64(5000));

        let _: ExampleListParams = from_value(json!({"requestId": request_id})).unwrap();
        let _: ExampleLoadParams = from_value(json!({
            "requestId": request_id, "exampleId": example_id
        }))
        .unwrap();
        let _: ExampleSaveParams = from_value(json!({"draft": draft_json})).unwrap();
        let _: ExampleDeleteParams = from_value(json!({
            "requestId": request_id, "exampleId": example_id
        }))
        .unwrap();

        assert_eq!(EXAMPLE_NOT_FOUND_ERROR_CODE, "EXAMPLE_NOT_FOUND");
        assert!(!domain::AppError::example_not_found().retryable);
        assert_eq!(
            domain::AppError::example_not_found().message,
            "Saved example was not found"
        );
        let generated = typescript_bindings();
        for needle in [
            "export type SavedExampleRequest = {",
            "export type SavedResponseHeader = { key: string, value: string, };",
            "export type SavedExampleResponse = { status: number, headers: Array<SavedResponseHeader>, body: string, bodyTruncated: boolean, bodyInvalidUtf8: boolean, bodyBytes: DecimalU64, durationMs: DecimalU64 | null, };",
            "export type SavedExampleSummary = { id: string, requestId: string, name: string, revision: string, order: number, responseStatus: number | null, };",
            "export type SavedExampleListResponse = { requestId: string, examples: Array<SavedExampleSummary>, };",
            "export type SavedExample = { formatVersion: number, id: string, requestId: string, revision: string, order: number, name: string, request: SavedExampleRequest, response: SavedExampleResponse | null, };",
            "export type SavedExampleDraft = { id: string | null, requestId: string, name: string, request: SavedExampleRequest, response: SavedExampleResponse | null, baseRevision: string | null, };",
            "export type ExampleListParams = { requestId: string, };",
            "export type ExampleLoadParams = { requestId: string, exampleId: string, };",
            "export type ExampleSaveParams = { draft: SavedExampleDraft, };",
            "export type ExampleDeleteParams = { requestId: string, exampleId: string, };",
            "EXAMPLE_LIST_COMMAND = 'example_list'",
            "EXAMPLE_LOAD_COMMAND = 'example_load'",
            "EXAMPLE_SAVE_COMMAND = 'example_save'",
            "EXAMPLE_DELETE_COMMAND = 'example_delete'",
        ] {
            assert!(generated.contains(needle), "missing: {needle}");
        }
        assert_eq!(IPC_CONTRACT_VERSION, "2");
        assert_eq!(WORKSPACE_FORMAT_VERSION, 1);
    }
    #[test]
    fn request_builder_contract_roundtrips_new_fields_body_kinds_and_legacy_defaults() {
        for (wire, kind) in [
            ("none", BodyKind::None),
            ("json", BodyKind::Json),
            ("raw", BodyKind::Raw),
            ("formUrlEncoded", BodyKind::FormUrlEncoded),
            ("xml", BodyKind::Xml),
            ("binary", BodyKind::Binary),
            ("graphql", BodyKind::Graphql),
            ("formData", BodyKind::FormData),
        ] {
            assert_eq!(to_value(kind).unwrap(), json!(wire));
            assert_eq!(from_value::<BodyKind>(json!(wire)).unwrap(), kind);
        }
        let multipart = MultipartField {
            key: "file".into(),
            kind: MultipartFieldKind::File,
            value: "aGVsbG8=".into(),
            file_name: Some("hello.txt".into()),
            content_type: Some("text/plain".into()),
            enabled: true,
        };
        let draft_json = json!({
            "id": "req-1",
            "name": "Builder",
            "method": "POST",
            "url": "http://127.0.0.1:8787/users/:id",
            "query": [],
            "headers": [{"key": "Content-Type", "value": "application/json", "enabled": true}],
            "bodyKind": "graphql",
            "body": "query Q { ok }",
            "formFields": [],
            "preRequestScript": null,
            "postResponseScript": null,
            "timeoutMs": "5000",
            "baseRevision": "rev-1",
            "authRef": null,
            "pathParams": [{"key": "id", "value": "42", "enabled": true}],
            "multipartFields": [multipart],
            "bodyFileName": "payload.bin",
            "graphqlVariables": "{\"a\":1}",
            "graphqlOperationName": "Q"
        });
        let draft: RequestDraft = from_value(draft_json.clone()).unwrap();
        let wire = to_value(&draft).unwrap();
        assert_eq!(wire["pathParams"][0]["key"], "id");
        assert_eq!(wire["multipartFields"][0]["kind"], "file");
        assert_eq!(wire["multipartFields"][0]["fileName"], "hello.txt");
        assert_eq!(wire["multipartFields"][0]["contentType"], "text/plain");
        assert_eq!(wire["bodyFileName"], "payload.bin");
        assert_eq!(wire["graphqlVariables"], "{\"a\":1}");
        assert_eq!(wire["graphqlOperationName"], "Q");
        let domain_draft: domain::RequestDraft = draft.clone().into();
        assert_eq!(domain_draft.path_params[0].key, "id");
        assert_eq!(
            domain_draft.multipart_fields[0].kind,
            domain::MultipartFieldKind::File
        );
        assert_eq!(domain_draft.body_file_name.as_deref(), Some("payload.bin"));
        assert_eq!(domain_draft.graphql_variables, "{\"a\":1}");
        assert_eq!(domain_draft.graphql_operation_name.as_deref(), Some("Q"));
        let roundtrip: RequestDraft = domain_draft.into();
        assert_eq!(roundtrip, draft);

        // Legacy DTO payloads without new fields deserialize with defaults.
        let mut legacy = draft_json.clone();
        for key in [
            "pathParams",
            "multipartFields",
            "bodyFileName",
            "graphqlVariables",
            "graphqlOperationName",
        ] {
            legacy.as_object_mut().unwrap().remove(key);
        }
        let legacy_draft: RequestDraft = from_value(legacy).unwrap();
        assert!(legacy_draft.path_params.is_empty());
        assert!(legacy_draft.multipart_fields.is_empty());
        assert_eq!(legacy_draft.body_file_name, None);
        assert_eq!(legacy_draft.graphql_variables, "");
        assert_eq!(legacy_draft.graphql_operation_name, None);

        let definition_json = json!({
            "formatVersion": 1,
            "id": "req-1",
            "revision": "rev-1",
            "method": "POST",
            "url": "http://127.0.0.1:8787/upload",
            "query": [],
            "headers": [],
            "bodyKind": "formData",
            "body": "",
            "formFields": [],
            "preRequestScript": null,
            "postResponseScript": null,
            "timeoutMs": "5000",
            "authRef": null,
            "pathParams": [],
            "multipartFields": [multipart],
            "bodyFileName": null,
            "graphqlVariables": "",
            "graphqlOperationName": null
        });
        let definition: RequestDefinition = from_value(definition_json.clone()).unwrap();
        assert_eq!(definition.body_kind, BodyKind::FormData);
        assert_eq!(definition.multipart_fields.len(), 1);
        let definition_wire = to_value(&definition).unwrap();
        assert_eq!(definition_wire["multipartFields"][0]["key"], "file");
        assert_eq!(definition_wire["pathParams"], json!([]));
        let mut legacy_definition_json = definition_json;
        for key in [
            "pathParams",
            "multipartFields",
            "bodyFileName",
            "graphqlVariables",
            "graphqlOperationName",
        ] {
            legacy_definition_json.as_object_mut().unwrap().remove(key);
        }
        let legacy_definition: RequestDefinition = from_value(legacy_definition_json).unwrap();
        assert!(legacy_definition.path_params.is_empty());
        assert!(legacy_definition.multipart_fields.is_empty());
        assert_eq!(legacy_definition.body_file_name, None);
        assert_eq!(legacy_definition.graphql_variables, "");
        assert_eq!(legacy_definition.graphql_operation_name, None);

        let saved_domain = domain::SavedExampleRequest {
            method: "POST".into(),
            url: "http://127.0.0.1:8787/upload".into(),
            query: vec![],
            headers: vec![],
            body_kind: domain::BodyKind::Graphql,
            body: "query Q { ok }".into(),
            form_fields: vec![],
            path_params: vec![domain::KeyValue::enabled("id", "42")],
            multipart_fields: vec![domain::MultipartField {
                key: "file".into(),
                kind: domain::MultipartFieldKind::File,
                value: "aGVsbG8=".into(),
                file_name: Some("hello.txt".into()),
                content_type: Some("text/plain".into()),
                enabled: true,
            }],
            body_file_name: Some("payload.bin".into()),
            graphql_variables: "{\"a\":1}".into(),
            graphql_operation_name: Some("Q".into()),
            pre_request_script: None,
            post_response_script: None,
            timeout_ms: 5000,
            auth_ref: None,
        };
        let saved_dto: SavedExampleRequest = saved_domain.into();
        let saved_wire = to_value(&saved_dto).unwrap();
        assert_eq!(saved_wire["pathParams"][0]["value"], "42");
        assert_eq!(saved_wire["multipartFields"][0]["fileName"], "hello.txt");
        assert_eq!(saved_wire["graphqlOperationName"], "Q");
        let saved_back: domain::SavedExampleRequest = saved_dto.into();
        assert_eq!(saved_back.path_params[0].key, "id");
        assert_eq!(
            saved_back.multipart_fields[0].kind,
            domain::MultipartFieldKind::File
        );

        let generated = typescript_bindings();
        for needle in [
            "export type MultipartFieldKind = \"text\" | \"file\";",
            "export type MultipartField = { key: string, kind: MultipartFieldKind, value: string, fileName: string | null, contentType: string | null, enabled: boolean, };",
            "export type BodyKind = \"none\" | \"json\" | \"raw\" | \"formUrlEncoded\" | \"xml\" | \"binary\" | \"graphql\" | \"formData\";",
            "pathParams: Array<KeyValue>",
            "multipartFields: Array<MultipartField>",
            "bodyFileName: string | null",
            "graphqlVariables: string",
            "graphqlOperationName: string | null",
        ] {
            assert!(generated.contains(needle), "missing: {needle}");
        }
        assert_eq!(IPC_CONTRACT_VERSION, "2");
        assert_eq!(WORKSPACE_FORMAT_VERSION, 1);
    }
}
