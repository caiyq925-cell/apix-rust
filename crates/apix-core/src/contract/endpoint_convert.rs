//! Domain/contract conversions for the endpoint layer.

use super::*;
use crate::domain;

impl From<domain::ProtocolType> for ProtocolType {
    fn from(value: domain::ProtocolType) -> Self {
        match value {
            domain::ProtocolType::Http => Self::Http,
            domain::ProtocolType::WebSocket => Self::WebSocket,
            domain::ProtocolType::Graphql => Self::Graphql,
            domain::ProtocolType::Grpc => Self::Grpc,
            domain::ProtocolType::Sse => Self::Sse,
            domain::ProtocolType::Mqtt => Self::Mqtt,
            domain::ProtocolType::Tcp => Self::Tcp,
            domain::ProtocolType::Udp => Self::Udp,
            domain::ProtocolType::Soap => Self::Soap,
        }
    }
}

impl From<ProtocolType> for domain::ProtocolType {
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

impl From<domain::AuthEnvelopeV2> for EndpointAuthEnvelopeDto {
    fn from(value: domain::AuthEnvelopeV2) -> Self {
        Self {
            mode: value.mode.map(Into::into),
            reference: value.reference,
        }
    }
}

impl From<EndpointAuthEnvelopeDto> for domain::AuthEnvelopeV2 {
    fn from(value: EndpointAuthEnvelopeDto) -> Self {
        Self {
            mode: value.mode.map(Into::into),
            reference: value.reference,
        }
    }
}

impl From<domain::ScriptsV2> for EndpointScriptsDto {
    fn from(value: domain::ScriptsV2) -> Self {
        Self {
            pre_request: value.pre_request,
            post_response: value.post_response,
        }
    }
}

impl From<EndpointScriptsDto> for domain::ScriptsV2 {
    fn from(value: EndpointScriptsDto) -> Self {
        Self {
            pre_request: value.pre_request,
            post_response: value.post_response,
        }
    }
}

impl From<domain::ExecutionV2> for EndpointExecutionDto {
    fn from(value: domain::ExecutionV2) -> Self {
        Self {
            timeout_ms: DecimalU64(value.timeout_ms),
            network: value.network.map(Into::into),
        }
    }
}

impl From<EndpointExecutionDto> for domain::ExecutionV2 {
    fn from(value: EndpointExecutionDto) -> Self {
        Self {
            timeout_ms: value.timeout_ms.get(),
            network: value.network.map(Into::into),
        }
    }
}

impl From<&domain::HttpExtensionV2> for EndpointHttpExtensionDto {
    fn from(value: &domain::HttpExtensionV2) -> Self {
        Self {
            method: value.method.clone(),
            url: value.url.clone(),
            query: value.query.iter().cloned().map(Into::into).collect(),
            headers: value.headers.iter().cloned().map(Into::into).collect(),
            body_kind: value.body_kind.into(),
            body: value.body.clone(),
            form_fields: value.form_fields.iter().cloned().map(Into::into).collect(),
            path_params: value.path_params.iter().cloned().map(Into::into).collect(),
            multipart_fields: value
                .multipart_fields
                .iter()
                .cloned()
                .map(Into::into)
                .collect(),
            body_file_name: value.body_file_name.clone(),
            graphql_variables: value.graphql_variables.clone(),
            graphql_operation_name: value.graphql_operation_name.clone(),
        }
    }
}

impl From<EndpointHttpExtensionDto> for domain::HttpExtensionV2 {
    fn from(value: EndpointHttpExtensionDto) -> Self {
        Self {
            method: domain::normalize_method(&value.method),
            url: value.url,
            query: value.query.into_iter().map(Into::into).collect(),
            headers: value.headers.into_iter().map(Into::into).collect(),
            body_kind: value.body_kind.into(),
            body: value.body,
            form_fields: value.form_fields.into_iter().map(Into::into).collect(),
            path_params: value.path_params.into_iter().map(Into::into).collect(),
            multipart_fields: value.multipart_fields.into_iter().map(Into::into).collect(),
            body_file_name: value.body_file_name,
            graphql_variables: value.graphql_variables,
            graphql_operation_name: value.graphql_operation_name,
        }
    }
}

impl From<&domain::RequestContentV2> for EndpointOperationDto {
    fn from(value: &domain::RequestContentV2) -> Self {
        let domain::ProtocolExtensionV2::Http(http) = &value.extension;
        Self {
            protocol: value.protocol.into(),
            auth: value.auth.clone().map(Into::into),
            variables: value.variables.iter().cloned().map(Into::into).collect(),
            scripts: value.scripts.clone().into(),
            execution: value.execution.clone().into(),
            extension: http.into(),
        }
    }
}

impl From<EndpointOperationDto> for domain::RequestContentV2 {
    fn from(value: EndpointOperationDto) -> Self {
        let protocol: domain::ProtocolType = value.protocol.into();
        Self {
            protocol,
            auth: value.auth.map(Into::into),
            variables: value.variables.into_iter().map(Into::into).collect(),
            scripts: value.scripts.into(),
            execution: value.execution.into(),
            extension: domain::ProtocolExtensionV2::Http(value.extension.into()),
        }
    }
}

impl From<domain::UpdatedByV2> for EndpointUpdatedBy {
    fn from(value: domain::UpdatedByV2) -> Self {
        match value {
            domain::UpdatedByV2::User => Self::User,
            domain::UpdatedByV2::Agent => Self::Agent,
            domain::UpdatedByV2::Import => Self::Import,
            domain::UpdatedByV2::Mcp => Self::Mcp,
        }
    }
}

impl From<EndpointUpdatedBy> for domain::UpdatedByV2 {
    fn from(value: EndpointUpdatedBy) -> Self {
        match value {
            EndpointUpdatedBy::User => Self::User,
            EndpointUpdatedBy::Agent => Self::Agent,
            EndpointUpdatedBy::Import => Self::Import,
            EndpointUpdatedBy::Mcp => Self::Mcp,
        }
    }
}

impl From<domain::EndpointMetadataV2> for EndpointMetadataDto {
    fn from(value: domain::EndpointMetadataV2) -> Self {
        Self {
            source: value.source.map(Into::into),
            operation_key: value.operation_key,
            created_at: value.created_at,
            updated_at: value.updated_at,
            updated_by: value.updated_by.map(Into::into),
        }
    }
}

impl From<EndpointMetadataDto> for domain::EndpointMetadataV2 {
    fn from(value: EndpointMetadataDto) -> Self {
        Self {
            source: value
                .source
                .map(|source| domain::ImportSource::new(source.kind.into(), source.key)),
            operation_key: value.operation_key,
            created_at: value.created_at,
            updated_at: value.updated_at,
            updated_by: value.updated_by.map(Into::into),
        }
    }
}

impl From<domain::Endpoint> for EndpointDto {
    fn from(value: domain::Endpoint) -> Self {
        Self {
            id: value.id.0,
            revision: value.revision,
            name: value.name,
            protocol: value.protocol.into(),
            path: value.path,
            params: value.params.into_iter().map(Into::into).collect(),
            description: value.description,
            tags: value.tags,
            metadata: value.metadata.into(),
            operation: (&value.operation).into(),
        }
    }
}

impl From<EndpointDto> for domain::Endpoint {
    fn from(value: EndpointDto) -> Self {
        Self {
            id: domain::EndpointId(value.id),
            revision: value.revision,
            name: value.name,
            protocol: value.protocol.into(),
            path: value.path,
            params: value.params.into_iter().map(Into::into).collect(),
            operation: value.operation.into(),
            description: value.description,
            tags: value.tags,
            metadata: value.metadata.into(),
        }
    }
}

impl From<EndpointDraftDto> for domain::EndpointDraft {
    fn from(value: EndpointDraftDto) -> Self {
        Self {
            name: value.name,
            protocol: value.protocol.into(),
            path: value.path,
            params: value.params.into_iter().map(Into::into).collect(),
            operation: value.operation.into(),
            description: value.description,
            tags: value.tags,
            metadata: value.metadata.into(),
        }
    }
}
