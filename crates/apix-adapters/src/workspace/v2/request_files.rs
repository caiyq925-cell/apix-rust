//! Strict YAML file models for v2 request envelopes, example snapshots and protocol extensions.

use apix_core::domain::limits::DEFAULT_TIMEOUT_MS;
use apix_core::domain::{
    normalize_method, validate_request_definition_v2, validate_saved_example_v2, AppError,
    ExecutionV2, HttpExtensionV2, MetadataV2, ProtocolExtensionV2, ProtocolType, RequestContentV2,
    RequestDefinitionV2, RequestId, SavedExampleV2, ScriptsV2, UpdatedByV2,
};
use serde::de::{self, Deserializer};
use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};

use super::super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum ProtocolTypeFile {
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

impl From<ProtocolType> for ProtocolTypeFile {
    fn from(value: ProtocolType) -> Self {
        match value {
            ProtocolType::Http => Self::Http,
            ProtocolType::WebSocket => Self::WebSocket,
            ProtocolType::Graphql => Self::Graphql,
            ProtocolType::Grpc => Self::Grpc,
            ProtocolType::Sse => Self::Sse,
            ProtocolType::Mqtt => Self::Mqtt,
            ProtocolType::Tcp => Self::Tcp,
            ProtocolType::Udp => Self::Udp,
            ProtocolType::Soap => Self::Soap,
        }
    }
}

impl From<ProtocolTypeFile> for ProtocolType {
    fn from(value: ProtocolTypeFile) -> Self {
        match value {
            ProtocolTypeFile::Http => Self::Http,
            ProtocolTypeFile::WebSocket => Self::WebSocket,
            ProtocolTypeFile::Graphql => Self::Graphql,
            ProtocolTypeFile::Grpc => Self::Grpc,
            ProtocolTypeFile::Sse => Self::Sse,
            ProtocolTypeFile::Mqtt => Self::Mqtt,
            ProtocolTypeFile::Tcp => Self::Tcp,
            ProtocolTypeFile::Udp => Self::Udp,
            ProtocolTypeFile::Soap => Self::Soap,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct AuthEnvelopeFileV2 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) mode: Option<AuthModeFile>,
    #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
    pub(super) reference: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ScriptsFileV2 {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) pre_request: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) post_response: Option<String>,
}

impl ScriptsFileV2 {
    pub(super) fn is_empty(&self) -> bool {
        self.pre_request.is_none() && self.post_response.is_none()
    }

    pub(super) fn from_domain(scripts: &ScriptsV2) -> Self {
        Self {
            pre_request: scripts.pre_request.clone(),
            post_response: scripts.post_response.clone(),
        }
    }

    pub(super) fn into_domain(self) -> ScriptsV2 {
        ScriptsV2 {
            pre_request: self.pre_request,
            post_response: self.post_response,
        }
    }
}

fn default_timeout_ms() -> u64 {
    DEFAULT_TIMEOUT_MS
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ExecutionFileV2 {
    #[serde(default = "default_timeout_ms")]
    pub(super) timeout_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) network: Option<network::RequestNetworkFile>,
}

impl Default for ExecutionFileV2 {
    fn default() -> Self {
        Self {
            timeout_ms: DEFAULT_TIMEOUT_MS,
            network: None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum UpdatedByFileV2 {
    User,
    Agent,
    Import,
    Mcp,
}

impl From<UpdatedByV2> for UpdatedByFileV2 {
    fn from(value: UpdatedByV2) -> Self {
        match value {
            UpdatedByV2::User => Self::User,
            UpdatedByV2::Agent => Self::Agent,
            UpdatedByV2::Import => Self::Import,
            UpdatedByV2::Mcp => Self::Mcp,
        }
    }
}

impl From<UpdatedByFileV2> for UpdatedByV2 {
    fn from(value: UpdatedByFileV2) -> Self {
        match value {
            UpdatedByFileV2::User => Self::User,
            UpdatedByFileV2::Agent => Self::Agent,
            UpdatedByFileV2::Import => Self::Import,
            UpdatedByFileV2::Mcp => Self::Mcp,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct MetadataFileV2 {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) source: Option<ImportSourceFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) operation_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) created_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) updated_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) updated_by: Option<UpdatedByFileV2>,
}

impl MetadataFileV2 {
    pub(super) fn is_empty(&self) -> bool {
        self.tags.is_empty()
            && self.source.is_none()
            && self.operation_key.is_none()
            && self.created_at.is_none()
            && self.updated_at.is_none()
            && self.updated_by.is_none()
    }

    pub(super) fn from_domain(metadata: &MetadataV2) -> Self {
        Self {
            tags: metadata.tags.clone(),
            source: metadata.source.as_ref().map(ImportSourceFile::from_domain),
            operation_key: metadata.operation_key.clone(),
            created_at: metadata.created_at.clone(),
            updated_at: metadata.updated_at.clone(),
            updated_by: metadata.updated_by.map(Into::into),
        }
    }

    pub(super) fn into_domain(self) -> Result<MetadataV2, AppError> {
        Ok(MetadataV2 {
            tags: self.tags,
            source: match self.source {
                Some(source) => Some(source.into_domain()?),
                None => None,
            },
            operation_key: self.operation_key,
            created_at: self.created_at,
            updated_at: self.updated_at,
            updated_by: self.updated_by.map(Into::into),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct HttpExtensionFileV2 {
    pub(super) method: String,
    pub(super) url: String,
    pub(super) query: Vec<KeyValueFile>,
    pub(super) headers: Vec<KeyValueFile>,
    #[serde(default)]
    pub(super) body_kind: BodyKindFile,
    pub(super) body: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) form_fields: Vec<KeyValueFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) path_params: Vec<KeyValueFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) multipart_fields: Vec<MultipartFieldFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) body_file_name: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(super) graphql_variables: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) graphql_operation_name: Option<String>,
}

impl HttpExtensionFileV2 {
    fn from_domain(http: &HttpExtensionV2) -> Self {
        Self {
            method: normalize_method(&http.method),
            url: http.url.clone(),
            query: http.query.iter().map(Into::into).collect(),
            headers: http.headers.iter().map(Into::into).collect(),
            body_kind: http.body_kind.into(),
            body: http.body.clone(),
            form_fields: http.form_fields.iter().map(Into::into).collect(),
            path_params: http.path_params.iter().map(Into::into).collect(),
            multipart_fields: http.multipart_fields.iter().map(Into::into).collect(),
            body_file_name: http.body_file_name.clone(),
            graphql_variables: http.graphql_variables.clone(),
            graphql_operation_name: http.graphql_operation_name.clone(),
        }
    }

    fn into_domain(self) -> HttpExtensionV2 {
        HttpExtensionV2 {
            method: normalize_method(&self.method),
            url: self.url,
            query: self.query.into_iter().map(Into::into).collect(),
            headers: self.headers.into_iter().map(Into::into).collect(),
            body_kind: self.body_kind.into(),
            body: self.body,
            form_fields: self.form_fields.into_iter().map(Into::into).collect(),
            path_params: self.path_params.into_iter().map(Into::into).collect(),
            multipart_fields: self.multipart_fields.into_iter().map(Into::into).collect(),
            body_file_name: self.body_file_name,
            graphql_variables: self.graphql_variables,
            graphql_operation_name: self.graphql_operation_name,
        }
    }
}

/// Internally tagged `extension: { kind: http, ... }`. Deserialized manually so unknown fields
/// inside the extension are strictly rejected.
#[derive(Debug, Clone)]
pub(super) enum ProtocolExtensionFileV2 {
    Http(HttpExtensionFileV2),
}

impl Serialize for ProtocolExtensionFileV2 {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::Http(inner) => {
                let mut map = serializer.serialize_map(None)?;
                map.serialize_entry("kind", "http")?;
                let value = serde_yaml_ng::to_value(inner).map_err(serde::ser::Error::custom)?;
                if let serde_yaml_ng::Value::Mapping(entries) = value {
                    for (key, item) in entries {
                        map.serialize_entry(&key, &item)?;
                    }
                }
                map.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for ProtocolExtensionFileV2 {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = serde_yaml_ng::Value::deserialize(deserializer)?;
        let serde_yaml_ng::Value::Mapping(mut mapping) = value else {
            return Err(de::Error::custom("extension must be a mapping"));
        };
        let kind_key = serde_yaml_ng::Value::String("kind".to_owned());
        let kind = mapping
            .remove(&kind_key)
            .ok_or_else(|| de::Error::custom("extension kind is required"))?;
        let Some(kind) = kind.as_str() else {
            return Err(de::Error::custom("extension kind must be a string"));
        };
        if kind != "http" {
            return Err(de::Error::custom("unsupported protocol extension kind"));
        }
        let http: HttpExtensionFileV2 =
            serde_yaml_ng::from_value(serde_yaml_ng::Value::Mapping(mapping))
                .map_err(de::Error::custom)?;
        Ok(Self::Http(http))
    }
}

impl ProtocolExtensionFileV2 {
    fn from_domain(extension: &ProtocolExtensionV2) -> Self {
        match extension {
            ProtocolExtensionV2::Http(http) => Self::Http(HttpExtensionFileV2::from_domain(http)),
        }
    }

    fn into_domain(self) -> ProtocolExtensionV2 {
        match self {
            Self::Http(http) => ProtocolExtensionV2::Http(http.into_domain()),
        }
    }
}

impl AuthEnvelopeFileV2 {
    pub(super) fn from_domain(auth: &apix_core::domain::AuthEnvelopeV2) -> Self {
        Self {
            mode: auth.mode.map(Into::into),
            reference: auth.reference.clone(),
        }
    }

    pub(super) fn into_domain(self) -> apix_core::domain::AuthEnvelopeV2 {
        apix_core::domain::AuthEnvelopeV2 {
            mode: self.mode.map(Into::into),
            reference: self.reference,
        }
    }
}

fn content_from_domain(content: &RequestContentV2) -> RequestContentFileV2 {
    RequestContentFileV2 {
        protocol: content.protocol.into(),
        auth: content.auth.as_ref().map(AuthEnvelopeFileV2::from_domain),
        variables: content.variables.iter().map(Into::into).collect(),
        scripts: ScriptsFileV2::from_domain(&content.scripts),
        execution: ExecutionFileV2 {
            timeout_ms: content.execution.timeout_ms,
            network: network::request_network_file_from_domain(content.execution.network.as_ref()),
        },
        extension: ProtocolExtensionFileV2::from_domain(&content.extension),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RequestContentFileV2 {
    pub(super) protocol: ProtocolTypeFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) auth: Option<AuthEnvelopeFileV2>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) variables: Vec<KeyValueFile>,
    #[serde(default, skip_serializing_if = "ScriptsFileV2::is_empty")]
    pub(super) scripts: ScriptsFileV2,
    #[serde(default)]
    pub(super) execution: ExecutionFileV2,
    pub(super) extension: ProtocolExtensionFileV2,
}

impl RequestContentFileV2 {
    pub(super) fn from_domain(content: &RequestContentV2) -> Self {
        content_from_domain(content)
    }

    pub(super) fn into_domain(self) -> Result<RequestContentV2, AppError> {
        Ok(RequestContentV2 {
            protocol: self.protocol.into(),
            auth: self.auth.map(AuthEnvelopeFileV2::into_domain),
            variables: self.variables.into_iter().map(Into::into).collect(),
            scripts: self.scripts.into_domain(),
            execution: ExecutionV2 {
                timeout_ms: self.execution.timeout_ms,
                network: network::request_network_from_file(self.execution.network)?,
            },
            extension: self.extension.into_domain(),
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RequestFileV2 {
    pub(super) format_version: u32,
    pub(super) id: String,
    pub(super) revision: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) description: Option<String>,
    pub(super) protocol: ProtocolTypeFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) auth: Option<AuthEnvelopeFileV2>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) variables: Vec<KeyValueFile>,
    #[serde(default, skip_serializing_if = "ScriptsFileV2::is_empty")]
    pub(super) scripts: ScriptsFileV2,
    #[serde(default)]
    pub(super) execution: ExecutionFileV2,
    #[serde(default, skip_serializing_if = "MetadataFileV2::is_empty")]
    pub(super) metadata: MetadataFileV2,
    pub(super) extension: ProtocolExtensionFileV2,
}

impl RequestFileV2 {
    pub(super) fn parse(raw: &str) -> Result<Self, AppError> {
        serde_yaml_ng::from_str(raw)
            .map_err(|_| AppError::storage("Request file is not valid YAML"))
    }

    pub(super) fn to_yaml(&self) -> Result<String, AppError> {
        serde_yaml_ng::to_string(self)
            .map_err(|_| AppError::storage("Failed to serialize request file"))
    }

    pub(super) fn from_domain(request: &RequestDefinitionV2) -> Self {
        let content = &request.content;
        Self {
            format_version: apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2,
            id: request.id.0.clone(),
            revision: request.revision.clone(),
            name: request.name.clone(),
            description: request.description.clone(),
            protocol: content.protocol.into(),
            auth: content.auth.as_ref().map(AuthEnvelopeFileV2::from_domain),
            variables: content.variables.iter().map(Into::into).collect(),
            scripts: ScriptsFileV2::from_domain(&content.scripts),
            execution: ExecutionFileV2 {
                timeout_ms: content.execution.timeout_ms,
                network: network::request_network_file_from_domain(
                    content.execution.network.as_ref(),
                ),
            },
            metadata: MetadataFileV2::from_domain(&request.metadata),
            extension: ProtocolExtensionFileV2::from_domain(&content.extension),
        }
    }

    pub(super) fn into_domain(self) -> Result<RequestDefinitionV2, AppError> {
        if self.format_version != apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Request file formatVersion is not supported",
                false,
            ));
        }
        let content = RequestContentV2 {
            protocol: self.protocol.into(),
            auth: self.auth.map(AuthEnvelopeFileV2::into_domain),
            variables: self.variables.into_iter().map(Into::into).collect(),
            scripts: self.scripts.into_domain(),
            execution: ExecutionV2 {
                timeout_ms: self.execution.timeout_ms,
                network: network::request_network_from_file(self.execution.network)?,
            },
            extension: self.extension.into_domain(),
        };
        let definition = RequestDefinitionV2 {
            id: RequestId(self.id),
            revision: self.revision,
            name: self.name,
            description: self.description,
            metadata: self.metadata.into_domain()?,
            content,
        };
        let issues = validate_request_definition_v2(&definition);
        if !issues.is_empty() {
            return Err(AppError::storage_with_issues(
                "Stored request file is invalid",
                issues,
            ));
        }
        Ok(definition)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct SavedExampleFileV2 {
    pub(super) format_version: u32,
    pub(super) id: String,
    pub(super) request_id: String,
    pub(super) revision: String,
    pub(super) order: u32,
    pub(super) name: String,
    pub(super) request: RequestContentFileV2,
    #[serde(default)]
    pub(super) response: Option<SavedExampleResponseFile>,
}

impl SavedExampleFileV2 {
    pub(super) fn parse(raw: &str) -> Result<Self, AppError> {
        serde_yaml_ng::from_str(raw)
            .map_err(|_| AppError::storage("Saved example file is not valid YAML"))
    }

    pub(super) fn to_yaml(&self) -> Result<String, AppError> {
        serde_yaml_ng::to_string(self)
            .map_err(|_| AppError::storage("Failed to serialize saved example file"))
    }

    pub(super) fn from_domain(example: &SavedExampleV2) -> Self {
        Self {
            format_version: apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2,
            id: example.id.clone(),
            request_id: example.request_id.clone(),
            revision: example.revision.clone(),
            order: example.order,
            name: example.name.clone(),
            request: RequestContentFileV2::from_domain(&example.request),
            response: example
                .response
                .as_ref()
                .map(SavedExampleResponseFile::from_domain),
        }
    }

    pub(super) fn into_domain(
        self,
        expected_request_id: &str,
        expected_example_id: &str,
    ) -> Result<SavedExampleV2, AppError> {
        if self.format_version != apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Saved example file formatVersion is not supported",
                false,
            ));
        }
        if self.id != expected_example_id {
            return Err(AppError::storage(
                "Saved example file id does not match its filename",
            ));
        }
        if self.request_id != expected_request_id {
            return Err(AppError::storage(
                "Saved example requestId does not match its location",
            ));
        }
        let response = match self.response {
            Some(response) => Some(response.into_domain()?),
            None => None,
        };
        let example = SavedExampleV2 {
            id: self.id,
            request_id: self.request_id,
            revision: self.revision,
            order: self.order,
            name: self.name,
            request: self.request.into_domain()?,
            response,
        };
        let issues = validate_saved_example_v2(&example);
        if !issues.is_empty() {
            return Err(AppError::storage_with_issues(
                "Stored saved example file is invalid",
                issues,
            ));
        }
        Ok(example)
    }
}
