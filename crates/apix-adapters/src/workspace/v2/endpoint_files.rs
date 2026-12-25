//! Strict YAML file models for v2 endpoint files and the collection endpoint tree
//! (`collections/<id>/endpoints.yaml`). Reuses the S1a request content file shape.

use apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2;
use apix_core::domain::{
    validate_endpoint_tree_v2, validate_endpoint_v2, AppError, AuthMode, Endpoint, EndpointFolder,
    EndpointId, EndpointMetadataV2, EndpointNodeV2, EndpointTreeV2, FieldIssue, Override,
    RequestNetwork, ScriptSlots,
};
use serde::de::Deserializer;
use serde::ser::Serializer;
use serde::{Deserialize, Serialize};

use super::super::network::{request_network_file_from_domain, RequestNetworkFile};
use super::super::*;
use super::request_files::{MetadataFileV2, ProtocolTypeFile, RequestContentFileV2};

pub(super) fn override_is_inherit<T>(value: &Override<T>) -> bool {
    value.is_inherit()
}

pub(super) fn deserialize_override<'de, D, T>(deserializer: D) -> Result<Override<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Ok(match Option::<T>::deserialize(deserializer)? {
        Some(value) => Override::Set(value),
        None => Override::Clear,
    })
}

pub(super) fn serialize_override<S, T>(
    value: &Override<T>,
    serializer: S,
) -> Result<S::Ok, S::Error>
where
    S: Serializer,
    T: Serialize,
{
    match value {
        Override::Inherit | Override::Clear => serializer.serialize_none(),
        Override::Set(inner) => inner.serialize(serializer),
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ScriptSlotsFileV2 {
    #[serde(
        default,
        skip_serializing_if = "override_is_inherit",
        deserialize_with = "deserialize_override",
        serialize_with = "serialize_override"
    )]
    pub(super) pre_request: Override<String>,
    #[serde(
        default,
        skip_serializing_if = "override_is_inherit",
        deserialize_with = "deserialize_override",
        serialize_with = "serialize_override"
    )]
    pub(super) post_response: Override<String>,
}

impl ScriptSlotsFileV2 {
    fn from_domain(slots: &ScriptSlots) -> Self {
        Self {
            pre_request: slots.pre_request.clone(),
            post_response: slots.post_response.clone(),
        }
    }

    fn into_domain(self) -> ScriptSlots {
        ScriptSlots {
            pre_request: self.pre_request,
            post_response: self.post_response,
        }
    }
}

fn variables_from_domain(value: &Override<Vec<KeyValue>>) -> Override<Vec<KeyValueFile>> {
    match value {
        Override::Inherit => Override::Inherit,
        Override::Clear => Override::Clear,
        Override::Set(rows) => Override::Set(rows.iter().map(Into::into).collect()),
    }
}

fn variables_into_domain(value: Override<Vec<KeyValueFile>>) -> Override<Vec<KeyValue>> {
    match value {
        Override::Inherit => Override::Inherit,
        Override::Clear => Override::Clear,
        Override::Set(rows) => Override::Set(rows.into_iter().map(Into::into).collect()),
    }
}

fn scripts_from_domain(value: &Override<ScriptSlots>) -> Override<ScriptSlotsFileV2> {
    match value {
        Override::Inherit => Override::Inherit,
        Override::Clear => Override::Clear,
        Override::Set(slots) => Override::Set(ScriptSlotsFileV2::from_domain(slots)),
    }
}

fn scripts_into_domain(value: Override<ScriptSlotsFileV2>) -> Override<ScriptSlots> {
    match value {
        Override::Inherit => Override::Inherit,
        Override::Clear => Override::Clear,
        Override::Set(slots) => Override::Set(slots.into_domain()),
    }
}

fn network_from_domain(value: &Override<RequestNetwork>) -> Override<RequestNetworkFile> {
    match value {
        Override::Inherit => Override::Inherit,
        Override::Clear => Override::Clear,
        Override::Set(network) => {
            Override::Set(request_network_file_from_domain(Some(network)).unwrap_or_default())
        }
    }
}

fn network_into_domain(
    value: Override<RequestNetworkFile>,
) -> Result<Override<RequestNetwork>, AppError> {
    match value {
        Override::Inherit => Ok(Override::Inherit),
        Override::Clear => Ok(Override::Clear),
        Override::Set(file) => file.into_domain().map(Override::Set),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum EndpointNodeFileV2 {
    Folder {
        id: String,
        name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        auth_mode: Option<AuthModeFile>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        auth_ref: Option<String>,
        #[serde(
            default,
            skip_serializing_if = "override_is_inherit",
            deserialize_with = "deserialize_override",
            serialize_with = "serialize_override"
        )]
        variables: Override<Vec<KeyValueFile>>,
        #[serde(
            default,
            skip_serializing_if = "override_is_inherit",
            deserialize_with = "deserialize_override",
            serialize_with = "serialize_override"
        )]
        scripts: Override<ScriptSlotsFileV2>,
        #[serde(
            default,
            skip_serializing_if = "override_is_inherit",
            deserialize_with = "deserialize_override",
            serialize_with = "serialize_override"
        )]
        network: Override<RequestNetworkFile>,
        #[serde(
            default,
            skip_serializing_if = "override_is_inherit",
            deserialize_with = "deserialize_override",
            serialize_with = "serialize_override"
        )]
        timeout_ms: Override<u64>,
        children: Vec<EndpointNodeFileV2>,
    },
    Endpoint {
        endpoint_id: String,
    },
}

impl EndpointNodeFileV2 {
    fn from_domain(node: &EndpointNodeV2) -> Self {
        match node {
            EndpointNodeV2::Endpoint { endpoint_id } => Self::Endpoint {
                endpoint_id: endpoint_id.clone(),
            },
            EndpointNodeV2::Folder(folder) => Self::Folder {
                id: folder.id.clone(),
                name: folder.name.clone(),
                auth_mode: (folder.auth_mode != AuthMode::Inherit).then(|| folder.auth_mode.into()),
                auth_ref: folder.auth_ref.clone(),
                variables: variables_from_domain(&folder.variables),
                scripts: scripts_from_domain(&folder.scripts),
                network: network_from_domain(&folder.network),
                timeout_ms: folder.timeout_ms.clone(),
                children: folder.children.iter().map(Self::from_domain).collect(),
            },
        }
    }

    fn into_domain(self) -> Result<EndpointNodeV2, AppError> {
        match self {
            Self::Endpoint { endpoint_id } => Ok(EndpointNodeV2::Endpoint { endpoint_id }),
            Self::Folder {
                id,
                name,
                auth_mode,
                auth_ref,
                variables,
                scripts,
                network,
                timeout_ms,
                children,
            } => {
                let mut converted = Vec::with_capacity(children.len());
                for child in children {
                    converted.push(child.into_domain()?);
                }
                Ok(EndpointNodeV2::Folder(EndpointFolder {
                    id,
                    name,
                    auth_mode: auth_mode.map(Into::into).unwrap_or(AuthMode::Inherit),
                    auth_ref,
                    variables: variables_into_domain(variables),
                    scripts: scripts_into_domain(scripts),
                    network: network_into_domain(network)?,
                    timeout_ms,
                    children: converted,
                }))
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EndpointFileV2 {
    pub(super) format_version: u32,
    pub(super) id: String,
    pub(super) revision: String,
    pub(super) name: String,
    pub(super) protocol: ProtocolTypeFile,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub(super) path: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) params: Vec<KeyValueFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) description: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) tags: Vec<String>,
    #[serde(default, skip_serializing_if = "MetadataFileV2::is_empty")]
    pub(super) metadata: MetadataFileV2,
    pub(super) operation: RequestContentFileV2,
}

impl EndpointFileV2 {
    pub(super) fn parse(raw: &str) -> Result<Self, AppError> {
        serde_yaml_ng::from_str(raw)
            .map_err(|_| AppError::storage("Endpoint file is not valid YAML"))
    }

    pub(super) fn to_yaml(&self) -> Result<String, AppError> {
        serde_yaml_ng::to_string(self)
            .map_err(|_| AppError::storage("Failed to serialize endpoint file"))
    }

    pub(super) fn from_domain(endpoint: &Endpoint) -> Self {
        Self {
            format_version: WORKSPACE_FORMAT_VERSION_V2,
            id: endpoint.id.0.clone(),
            revision: endpoint.revision.clone(),
            name: endpoint.name.clone(),
            protocol: endpoint.protocol.into(),
            path: endpoint.path.clone(),
            params: endpoint.params.iter().map(Into::into).collect(),
            description: endpoint.description.clone(),
            tags: endpoint.tags.clone(),
            metadata: MetadataFileV2::from_domain(&endpoint.metadata.to_metadata_v2(Vec::new())),
            operation: RequestContentFileV2::from_domain(&endpoint.operation),
        }
    }

    pub(super) fn into_domain(self) -> Result<Endpoint, AppError> {
        if self.format_version != WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Endpoint file formatVersion is not supported",
                false,
            ));
        }
        if !self.metadata.tags.is_empty() {
            return Err(AppError::storage_with_issues(
                "Stored endpoint file is invalid",
                vec![FieldIssue::new(
                    "metadata.tags",
                    "Endpoint tags must use the top-level tags field",
                )],
            ));
        }
        let metadata = self.metadata.into_domain()?;
        let endpoint = Endpoint {
            id: EndpointId(self.id),
            revision: self.revision,
            name: self.name,
            protocol: self.protocol.into(),
            path: self.path,
            params: self.params.into_iter().map(Into::into).collect(),
            operation: self.operation.into_domain()?,
            description: self.description,
            tags: self.tags,
            metadata: EndpointMetadataV2::from_metadata_v2(metadata),
        };
        let issues = validate_endpoint_v2(&endpoint);
        if !issues.is_empty() {
            return Err(AppError::storage_with_issues(
                "Stored endpoint file is invalid",
                issues,
            ));
        }
        Ok(endpoint)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct EndpointTreeFileV2 {
    pub(super) format_version: u32,
    pub(super) collection_id: String,
    pub(super) revision: String,
    pub(super) nodes: Vec<EndpointNodeFileV2>,
}

impl EndpointTreeFileV2 {
    pub(super) fn parse(raw: &str) -> Result<Self, AppError> {
        serde_yaml_ng::from_str(raw)
            .map_err(|_| AppError::storage("Endpoint tree file is not valid YAML"))
    }

    pub(super) fn to_yaml(&self) -> Result<String, AppError> {
        serde_yaml_ng::to_string(self)
            .map_err(|_| AppError::storage("Failed to serialize endpoint tree file"))
    }

    pub(super) fn from_domain(tree: &EndpointTreeV2) -> Self {
        Self {
            format_version: WORKSPACE_FORMAT_VERSION_V2,
            collection_id: tree.collection_id.clone(),
            revision: tree.revision.clone(),
            nodes: tree
                .nodes
                .iter()
                .map(EndpointNodeFileV2::from_domain)
                .collect(),
        }
    }

    pub(super) fn into_domain(
        self,
        expected_collection_id: &str,
    ) -> Result<EndpointTreeV2, AppError> {
        if self.format_version != WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Endpoint tree formatVersion is not supported",
                false,
            ));
        }
        if self.collection_id != expected_collection_id {
            return Err(AppError::storage(
                "Endpoint tree collectionId does not match its collection layout",
            ));
        }
        let mut nodes = Vec::with_capacity(self.nodes.len());
        for node in self.nodes {
            nodes.push(node.into_domain()?);
        }
        let tree = EndpointTreeV2 {
            collection_id: self.collection_id,
            revision: self.revision,
            nodes,
        };
        let issues = validate_endpoint_tree_v2(&tree, expected_collection_id);
        if !issues.is_empty() {
            return Err(AppError::storage_with_issues(
                "Stored endpoint tree file is invalid",
                issues,
            ));
        }
        Ok(tree)
    }
}
