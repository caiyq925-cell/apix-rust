//! Domain/contract conversions for endpoint folders, overrides, effective settings and summaries.

use super::*;
use crate::domain;

impl From<domain::EndpointAuthSource> for EffectiveEndpointAuthSource {
    fn from(value: domain::EndpointAuthSource) -> Self {
        match value {
            domain::EndpointAuthSource::Endpoint => Self::Endpoint,
            domain::EndpointAuthSource::Folder => Self::Folder,
            domain::EndpointAuthSource::Collection => Self::Collection,
            domain::EndpointAuthSource::None => Self::None,
        }
    }
}

impl From<domain::EffectiveEndpoint> for EffectiveEndpointDto {
    fn from(value: domain::EffectiveEndpoint) -> Self {
        Self {
            auth: EffectiveEndpointAuthDto {
                auth_id: value.auth.auth_id.map(|id| id.0),
                source: value.auth.source.into(),
            },
            variables: value.variables.into_iter().map(Into::into).collect(),
            scripts: value.scripts.into(),
            execution: value.execution.into(),
            network_settings: value.network_settings.into(),
        }
    }
}

impl From<(domain::Endpoint, domain::EffectiveEndpoint)> for EndpointLoadResponse {
    fn from((endpoint, effective): (domain::Endpoint, domain::EffectiveEndpoint)) -> Self {
        Self {
            endpoint: endpoint.into(),
            effective: effective.into(),
        }
    }
}

impl From<domain::Endpoint> for EndpointSummary {
    fn from(value: domain::Endpoint) -> Self {
        let method = value
            .operation
            .http_extension()
            .map(|http| domain::normalize_method(&http.method))
            .unwrap_or_default();
        Self {
            id: value.id.0,
            name: value.name,
            method,
            path: value.path,
            revision: value.revision,
        }
    }
}

impl From<domain::Override<Vec<domain::KeyValue>>> for EndpointVariablesOverride {
    fn from(value: domain::Override<Vec<domain::KeyValue>>) -> Self {
        match value {
            domain::Override::Inherit => Self::Inherit,
            domain::Override::Clear => Self::Clear,
            domain::Override::Set(rows) => Self::Set {
                value: rows.into_iter().map(Into::into).collect(),
            },
        }
    }
}

impl From<EndpointVariablesOverride> for domain::Override<Vec<domain::KeyValue>> {
    fn from(value: EndpointVariablesOverride) -> Self {
        match value {
            EndpointVariablesOverride::Inherit => Self::Inherit,
            EndpointVariablesOverride::Clear => Self::Clear,
            EndpointVariablesOverride::Set { value } => {
                Self::Set(value.into_iter().map(Into::into).collect())
            }
        }
    }
}

impl From<domain::Override<String>> for EndpointScriptSlotOverride {
    fn from(value: domain::Override<String>) -> Self {
        match value {
            domain::Override::Inherit => Self::Inherit,
            domain::Override::Clear => Self::Clear,
            domain::Override::Set(value) => Self::Set { value },
        }
    }
}

impl From<EndpointScriptSlotOverride> for domain::Override<String> {
    fn from(value: EndpointScriptSlotOverride) -> Self {
        match value {
            EndpointScriptSlotOverride::Inherit => Self::Inherit,
            EndpointScriptSlotOverride::Clear => Self::Clear,
            EndpointScriptSlotOverride::Set { value } => Self::Set(value),
        }
    }
}

impl From<domain::Override<domain::ScriptSlots>> for EndpointScriptsOverride {
    fn from(value: domain::Override<domain::ScriptSlots>) -> Self {
        match value {
            domain::Override::Inherit => Self::Inherit,
            domain::Override::Clear => Self::Clear,
            domain::Override::Set(slots) => Self::Set {
                value: EndpointScriptsOverrideDto {
                    pre_request: slots.pre_request.into(),
                    post_response: slots.post_response.into(),
                },
            },
        }
    }
}

impl From<EndpointScriptsOverride> for domain::Override<domain::ScriptSlots> {
    fn from(value: EndpointScriptsOverride) -> Self {
        match value {
            EndpointScriptsOverride::Inherit => Self::Inherit,
            EndpointScriptsOverride::Clear => Self::Clear,
            EndpointScriptsOverride::Set { value } => Self::Set(domain::ScriptSlots {
                pre_request: value.pre_request.into(),
                post_response: value.post_response.into(),
            }),
        }
    }
}

impl From<domain::Override<domain::RequestNetwork>> for EndpointNetworkOverride {
    fn from(value: domain::Override<domain::RequestNetwork>) -> Self {
        match value {
            domain::Override::Inherit => Self::Inherit,
            domain::Override::Clear => Self::Clear,
            domain::Override::Set(network) => Self::Set {
                value: network.into(),
            },
        }
    }
}

impl From<EndpointNetworkOverride> for domain::Override<domain::RequestNetwork> {
    fn from(value: EndpointNetworkOverride) -> Self {
        match value {
            EndpointNetworkOverride::Inherit => Self::Inherit,
            EndpointNetworkOverride::Clear => Self::Clear,
            EndpointNetworkOverride::Set { value } => Self::Set(value.into()),
        }
    }
}

impl From<domain::Override<u64>> for EndpointTimeoutOverride {
    fn from(value: domain::Override<u64>) -> Self {
        match value {
            domain::Override::Inherit => Self::Inherit,
            domain::Override::Clear => Self::Clear,
            domain::Override::Set(value) => Self::Set {
                value: DecimalU64(value),
            },
        }
    }
}

impl From<EndpointTimeoutOverride> for domain::Override<u64> {
    fn from(value: EndpointTimeoutOverride) -> Self {
        match value {
            EndpointTimeoutOverride::Inherit => Self::Inherit,
            EndpointTimeoutOverride::Clear => Self::Clear,
            EndpointTimeoutOverride::Set { value } => Self::Set(value.get()),
        }
    }
}

fn folder_from_domain(folder: &domain::EndpointFolder) -> EndpointFolderDto {
    EndpointFolderDto {
        id: folder.id.clone(),
        name: folder.name.clone(),
        auth_mode: folder.auth_mode.into(),
        auth_ref: folder.auth_ref.clone(),
        variables: folder.variables.clone().into(),
        scripts: folder.scripts.clone().into(),
        network: folder.network.clone().into(),
        timeout_ms: folder.timeout_ms.clone().into(),
        children: folder.children.iter().map(node_from_domain).collect(),
    }
}

fn node_from_domain(node: &domain::EndpointNodeV2) -> EndpointNodeDto {
    match node {
        domain::EndpointNodeV2::Endpoint { endpoint_id } => EndpointNodeDto::Endpoint {
            endpoint_id: endpoint_id.clone(),
        },
        domain::EndpointNodeV2::Folder(folder) => {
            let value = folder_from_domain(folder);
            EndpointNodeDto::Folder {
                id: value.id,
                name: value.name,
                auth_mode: value.auth_mode,
                auth_ref: value.auth_ref,
                variables: value.variables,
                scripts: value.scripts,
                network: value.network,
                timeout_ms: value.timeout_ms,
                children: value.children,
            }
        }
    }
}

impl From<&domain::EndpointFolder> for EndpointFolderDto {
    fn from(folder: &domain::EndpointFolder) -> Self {
        folder_from_domain(folder)
    }
}

fn node_from_dto(node: EndpointNodeDto) -> domain::EndpointNodeV2 {
    match node {
        EndpointNodeDto::Endpoint { endpoint_id } => {
            domain::EndpointNodeV2::Endpoint { endpoint_id }
        }
        EndpointNodeDto::Folder {
            id,
            name,
            auth_mode,
            auth_ref,
            variables,
            scripts,
            network,
            timeout_ms,
            children,
        } => domain::EndpointNodeV2::Folder(domain::EndpointFolder {
            id,
            name,
            auth_mode: auth_mode.into(),
            auth_ref,
            variables: variables.into(),
            scripts: scripts.into(),
            network: network.into(),
            timeout_ms: timeout_ms.into(),
            children: children.into_iter().map(node_from_dto).collect(),
        }),
    }
}

impl From<EndpointNodeDto> for domain::EndpointNodeV2 {
    fn from(value: EndpointNodeDto) -> Self {
        node_from_dto(value)
    }
}

impl From<EndpointFolderDto> for domain::EndpointFolder {
    fn from(value: EndpointFolderDto) -> Self {
        let node = node_from_dto(EndpointNodeDto::Folder {
            id: value.id,
            name: value.name,
            auth_mode: value.auth_mode,
            auth_ref: value.auth_ref,
            variables: value.variables,
            scripts: value.scripts,
            network: value.network,
            timeout_ms: value.timeout_ms,
            children: value.children,
        });
        match node {
            domain::EndpointNodeV2::Folder(folder) => folder,
            domain::EndpointNodeV2::Endpoint { .. } => unreachable!(),
        }
    }
}

fn summary_node(
    node: &domain::EndpointNodeV2,
    endpoints: &BTreeMap<String, &domain::Endpoint>,
) -> EndpointTreeNodeSummary {
    match node {
        domain::EndpointNodeV2::Folder(folder) => EndpointTreeNodeSummary::Folder {
            id: folder.id.clone(),
            name: folder.name.clone(),
            children: folder
                .children
                .iter()
                .map(|child| summary_node(child, endpoints))
                .collect(),
        },
        domain::EndpointNodeV2::Endpoint { endpoint_id } => {
            let endpoint = endpoints.get(endpoint_id);
            EndpointTreeNodeSummary::Endpoint {
                endpoint_id: endpoint_id.clone(),
                name: endpoint
                    .map(|endpoint| endpoint.name.clone())
                    .unwrap_or_else(|| endpoint_id.clone()),
                method: endpoint
                    .and_then(|endpoint| endpoint.operation.http_extension())
                    .map(|http| domain::normalize_method(&http.method))
                    .unwrap_or_default(),
                path: endpoint
                    .map(|endpoint| endpoint.path.clone())
                    .unwrap_or_default(),
            }
        }
    }
}

/// Builds the sidebar tree summary, resolving endpoint display fields from loaded endpoints.
pub fn endpoint_tree_summary(
    tree: &domain::EndpointTreeV2,
    endpoints: &[domain::Endpoint],
) -> EndpointTreeSummary {
    let map: BTreeMap<String, &domain::Endpoint> = endpoints
        .iter()
        .map(|endpoint| (endpoint.id.0.clone(), endpoint))
        .collect();
    EndpointTreeSummary {
        collection_id: tree.collection_id.clone(),
        revision: tree.revision.clone(),
        nodes: tree
            .nodes
            .iter()
            .map(|node| summary_node(node, &map))
            .collect(),
    }
}
