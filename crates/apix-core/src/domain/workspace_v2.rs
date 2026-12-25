//! Workspace formatVersion 2 domain model: request envelope, protocol extension, collection and
//! saved example models plus pure validation. No filesystem or IPC dependencies.

#[path = "endpoint.rs"]
mod endpoint;
pub use endpoint::*;

#[path = "datamodel.rs"]
mod datamodel;
pub use datamodel::*;

use std::collections::BTreeSet;

use super::*;
use crate::domain::limits::{
    DEFAULT_TIMEOUT_MS, MAX_HEADERS, MAX_TIMEOUT_MS, MAX_URL_BYTES, MIN_TIMEOUT_MS,
};
pub const MAX_REQUEST_DESCRIPTION_BYTES: usize = 4096;
pub const MAX_REQUEST_TAGS: usize = 32;
pub const MAX_REQUEST_TAG_BYTES: usize = 64;
pub const MAX_OPERATION_KEY_BYTES: usize = 256;

/// Protocol discriminator carried by the v2 request envelope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

impl ProtocolType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::WebSocket => "websocket",
            Self::Graphql => "graphql",
            Self::Grpc => "grpc",
            Self::Sse => "sse",
            Self::Mqtt => "mqtt",
            Self::Tcp => "tcp",
            Self::Udp => "udp",
            Self::Soap => "soap",
        }
    }

    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw {
            "http" => Some(Self::Http),
            "websocket" => Some(Self::WebSocket),
            "graphql" => Some(Self::Graphql),
            "grpc" => Some(Self::Grpc),
            "sse" => Some(Self::Sse),
            "mqtt" => Some(Self::Mqtt),
            "tcp" => Some(Self::Tcp),
            "udp" => Some(Self::Udp),
            "soap" => Some(Self::Soap),
            _ => None,
        }
    }
}

/// Versioned protocol extension; only `http` is concrete in S1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolExtensionV2 {
    Http(HttpExtensionV2),
}

impl ProtocolExtensionV2 {
    pub fn kind(&self) -> ProtocolType {
        match self {
            Self::Http(_) => ProtocolType::Http,
        }
    }
}

/// HTTP extension body, preserving the exact v1 request field names and semantics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpExtensionV2 {
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    pub form_fields: Vec<KeyValue>,
    pub path_params: Vec<KeyValue>,
    pub multipart_fields: Vec<MultipartField>,
    pub body_file_name: Option<String>,
    pub graphql_variables: String,
    pub graphql_operation_name: Option<String>,
}

/// Request auth reference. Field presence mirrors v1 authMode/authRef: `None` means the whole
/// `auth` key is omitted; `Some` keeps explicit mode/reference presence.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AuthEnvelopeV2 {
    pub mode: Option<AuthMode>,
    pub reference: Option<String>,
}

impl AuthEnvelopeV2 {
    pub fn is_empty(&self) -> bool {
        self.mode.is_none() && self.reference.is_none()
    }
}

/// Reserved script slots (kept as text, never executed).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScriptsV2 {
    pub pre_request: Option<String>,
    pub post_response: Option<String>,
}

impl ScriptsV2 {
    pub fn is_empty(&self) -> bool {
        self.pre_request.is_none() && self.post_response.is_none()
    }
}

/// Request execution defaults and sparse network overrides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionV2 {
    pub timeout_ms: u64,
    pub network: Option<RequestNetwork>,
}

impl Default for ExecutionV2 {
    fn default() -> Self {
        Self {
            timeout_ms: DEFAULT_TIMEOUT_MS,
            network: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdatedByV2 {
    User,
    Agent,
    Import,
    Mcp,
}

impl UpdatedByV2 {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Agent => "agent",
            Self::Import => "import",
            Self::Mcp => "mcp",
        }
    }

    pub fn parse_str(raw: &str) -> Option<Self> {
        match raw {
            "user" => Some(Self::User),
            "agent" => Some(Self::Agent),
            "import" => Some(Self::Import),
            "mcp" => Some(Self::Mcp),
            _ => None,
        }
    }
}

/// Request metadata reserved for later asset layers; defaults never fabricate values.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MetadataV2 {
    pub tags: Vec<String>,
    pub source: Option<ImportSource>,
    pub operation_key: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub updated_by: Option<UpdatedByV2>,
}

impl MetadataV2 {
    pub fn is_empty(&self) -> bool {
        self.tags.is_empty()
            && self.source.is_none()
            && self.operation_key.is_none()
            && self.created_at.is_none()
            && self.updated_at.is_none()
            && self.updated_by.is_none()
    }
}

/// Shared request content used by both request envelopes and saved example snapshots.
/// It deliberately carries no id/revision/name/metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestContentV2 {
    pub protocol: ProtocolType,
    pub auth: Option<AuthEnvelopeV2>,
    pub variables: Vec<KeyValue>,
    pub scripts: ScriptsV2,
    pub execution: ExecutionV2,
    pub extension: ProtocolExtensionV2,
}

impl RequestContentV2 {
    pub fn http_extension(&self) -> Option<&HttpExtensionV2> {
        match &self.extension {
            ProtocolExtensionV2::Http(http) => Some(http),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestDefinitionV2 {
    pub id: RequestId,
    pub revision: String,
    pub name: Option<String>,
    pub description: Option<String>,
    pub metadata: MetadataV2,
    pub content: RequestContentV2,
}

impl RequestDefinitionV2 {
    pub fn http_extension(&self) -> Option<&HttpExtensionV2> {
        self.content.http_extension()
    }

    pub fn summary(&self) -> RequestSummary {
        let http = self.http_extension();
        RequestSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            method: http.map(|value| value.method.clone()).unwrap_or_default(),
            url: http.map(|value| value.url.clone()).unwrap_or_default(),
            revision: self.revision.clone(),
        }
    }
}

/// V2 collection model with a mandatory revision (legacy `requestIds` upgraded on mapping).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectionV2 {
    pub id: String,
    pub name: String,
    pub revision: String,
    pub auth_mode: AuthMode,
    pub auth_ref: Option<String>,
    pub nodes: Vec<CollectionNode>,
}

/// Saved example in v2 shape: request content is the shared content body; response is unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedExampleV2 {
    pub id: String,
    pub request_id: String,
    pub revision: String,
    pub order: u32,
    pub name: String,
    pub request: RequestContentV2,
    pub response: Option<SavedExampleResponse>,
}

impl AppError {
    pub fn workspace_read_only() -> Self {
        Self::new(
            error_codes::WORKSPACE_READ_ONLY,
            "Workspace formatVersion 1 is read-only; migrate to formatVersion 2 before writing",
            false,
        )
    }

    pub fn migration_conflict() -> Self {
        Self::new(
            error_codes::MIGRATION_CONFLICT,
            "Workspace migration plan has conflicts",
            false,
        )
    }

    pub fn storage_with_issues(message: impl Into<String>, issues: Vec<FieldIssue>) -> Self {
        Self {
            code: error_codes::STORAGE_ERROR.to_owned(),
            message: message.into(),
            retryable: false,
            field_errors: issues,
            details: BTreeMap::new(),
        }
    }
}

fn prefix_issue(issue: FieldIssue, field_prefix: &str) -> FieldIssue {
    if field_prefix.is_empty() {
        issue
    } else {
        FieldIssue::new(format!("{field_prefix}{}", issue.field), issue.message)
    }
}

fn auth_issue_v2(mut issue: FieldIssue) -> FieldIssue {
    issue.field = match issue.field.as_str() {
        "authRef" => "auth.ref".to_owned(),
        "authMode" => "auth.mode".to_owned(),
        other => other.to_owned(),
    };
    issue
}

fn validate_http_extension(http: &HttpExtensionV2) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_supported_method(&http.method) {
        issues.push(FieldIssue::new(
            "extension.method",
            "Method must be one of GET, POST, PUT, DELETE, PATCH, HEAD or OPTIONS",
        ));
    }
    if http.url.is_empty() {
        issues.push(FieldIssue::new("extension.url", "URL is required"));
    } else if http.url.len() > MAX_URL_BYTES {
        issues.push(FieldIssue::new(
            "extension.url",
            format!("URL must be at most {MAX_URL_BYTES} bytes"),
        ));
    }
    if http.headers.len() > MAX_HEADERS {
        issues.push(FieldIssue::new(
            "extension.headers",
            format!("At most {MAX_HEADERS} header rows are allowed"),
        ));
    }
    for (index, header) in http.headers.iter().enumerate() {
        if !header.enabled {
            continue;
        }
        if header.key.is_empty() || header.key.chars().any(char::is_control) {
            issues.push(FieldIssue::new(
                format!("extension.headers[{index}].key"),
                "Header names must not be empty or contain control characters",
            ));
        }
        if !is_valid_header_value(&header.value) {
            issues.push(FieldIssue::new(
                format!("extension.headers[{index}].value"),
                "Header values must not contain CR, LF or NUL",
            ));
        }
    }
    for issue in validate_request_extension_fields(
        &http.path_params,
        &http.multipart_fields,
        http.body_kind,
        &http.body,
        http.body_file_name.as_deref(),
        &http.graphql_variables,
        http.graphql_operation_name.as_deref(),
    ) {
        issues.push(prefix_issue(issue, "extension."));
    }
    issues
}

pub fn validate_metadata_v2(metadata: &MetadataV2) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if metadata.tags.len() > MAX_REQUEST_TAGS {
        issues.push(FieldIssue::new(
            "metadata.tags",
            format!("At most {MAX_REQUEST_TAGS} tags are allowed"),
        ));
    }
    let mut seen_tags = BTreeSet::new();
    for (index, tag) in metadata.tags.iter().enumerate() {
        if tag.is_empty()
            || tag.len() > MAX_REQUEST_TAG_BYTES
            || tag.trim() != tag
            || tag.chars().any(char::is_control)
        {
            issues.push(FieldIssue::new(
                format!("metadata.tags[{index}]"),
                format!(
                    "Tag must be 1-{MAX_REQUEST_TAG_BYTES} bytes without surrounding whitespace or control characters"
                ),
            ));
        } else if !seen_tags.insert(tag.as_str()) {
            issues.push(FieldIssue::new(
                format!("metadata.tags[{index}]"),
                "Duplicate tag",
            ));
        }
    }
    if let Some(source) = &metadata.source {
        if !source.is_valid() {
            issues.push(FieldIssue::new(
                "metadata.source",
                "Import source must contain a non-empty control-free key within the limit",
            ));
        }
    }
    if let Some(operation_key) = &metadata.operation_key {
        if operation_key.is_empty()
            || operation_key.len() > MAX_OPERATION_KEY_BYTES
            || operation_key.trim() != operation_key
            || operation_key.chars().any(char::is_control)
        {
            issues.push(FieldIssue::new(
                "metadata.operationKey",
                format!(
                    "Operation key must be 1-{MAX_OPERATION_KEY_BYTES} bytes without surrounding whitespace or control characters"
                ),
            ));
        }
    }
    for (field, value) in [
        ("metadata.createdAt", metadata.created_at.as_ref()),
        ("metadata.updatedAt", metadata.updated_at.as_ref()),
    ] {
        if let Some(raw) = value {
            if Timestamp::parse_rfc3339(raw).is_err() {
                issues.push(FieldIssue::new(
                    field,
                    "Timestamp must be a valid RFC 3339 date-time",
                ));
            }
        }
    }
    issues
}

/// Structural validation for v2 request content. Mirrors v1 storage semantics: templates such as
/// `{{baseUrl}}` remain valid on disk; resolved URL/scheme checks stay at save/execute time.
pub fn validate_request_content_v2(
    content: &RequestContentV2,
    field_prefix: &str,
) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if content.protocol != ProtocolType::Http {
        issues.push(FieldIssue::new(
            "protocol",
            "Only the http protocol extension is supported in formatVersion 2",
        ));
    }
    if content.extension.kind() != content.protocol {
        issues.push(FieldIssue::new(
            "protocol",
            "protocol must match extension.kind",
        ));
    }
    let ProtocolExtensionV2::Http(http) = &content.extension;
    issues.extend(validate_http_extension(http));
    if let Some(auth) = &content.auth {
        if let Err(issue) = validate_request_auth_fields(auth.mode, &auth.reference, "") {
            issues.push(auth_issue_v2(issue));
        }
    }
    issues.extend(validate_plain_variable_rows(
        &content.variables,
        "variables",
    ));
    if content.execution.timeout_ms < MIN_TIMEOUT_MS
        || content.execution.timeout_ms > MAX_TIMEOUT_MS
    {
        issues.push(FieldIssue::new(
            "execution.timeoutMs",
            format!("Timeout must be between {MIN_TIMEOUT_MS} and {MAX_TIMEOUT_MS} ms"),
        ));
    }
    if let Some(network) = &content.execution.network {
        for mut issue in validate_request_network(network) {
            issue.field = issue.field.replacen("network.", "execution.network.", 1);
            issues.push(issue);
        }
    }
    issues
        .into_iter()
        .map(|issue| prefix_issue(issue, field_prefix))
        .collect()
}

pub fn validate_request_definition_v2(request: &RequestDefinitionV2) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_safe_local_id(&request.id.0) || !request.id.0.starts_with("req-") {
        issues.push(FieldIssue::new(
            "id",
            "Request id must be a stable req- identifier containing only ASCII letters, digits, '-' or '_'",
        ));
    }
    if request.revision.trim().is_empty()
        || request.revision.chars().any(char::is_control)
        || request.revision.trim() != request.revision
    {
        issues.push(FieldIssue::new(
            "revision",
            "Revision must be a non-empty control-free string without surrounding whitespace",
        ));
    }
    if let Some(name) = &request.name {
        if normalize_request_name(name).map_or(true, |normalized| normalized != *name) {
            issues.push(FieldIssue::new(
                "name",
                "Name must be 1-128 bytes after trimming whitespace and contain no control characters",
            ));
        }
    }
    if let Some(description) = &request.description {
        if description.len() > MAX_REQUEST_DESCRIPTION_BYTES || description.contains('\0') {
            issues.push(FieldIssue::new(
                "description",
                format!(
                    "Description must be at most {MAX_REQUEST_DESCRIPTION_BYTES} bytes and must not contain NUL"
                ),
            ));
        }
    }
    issues.extend(validate_metadata_v2(&request.metadata));
    issues.extend(validate_request_content_v2(&request.content, ""));
    issues
}

fn validate_folder_nodes(nodes: &[CollectionNode], prefix: &str, issues: &mut Vec<FieldIssue>) {
    for (index, node) in nodes.iter().enumerate() {
        let CollectionNode::Folder {
            name,
            auth_mode,
            auth_ref,
            children,
            ..
        } = node
        else {
            continue;
        };
        let field = format!("{prefix}[{index}]");
        if normalize_folder_name(name).map_or(true, |normalized| normalized != *name) {
            issues.push(FieldIssue::new(
                format!("{field}.name"),
                "Folder name must be 1-128 bytes after trimming whitespace and contain no control characters",
            ));
        }
        if let Err(mut issue) = validate_folder_auth_fields(*auth_mode, auth_ref, "") {
            issue.field = format!("{field}.{}", issue.field);
            issues.push(issue);
        }
        validate_folder_nodes(children, &format!("{field}.children"), issues);
    }
}

pub fn validate_collection_v2(collection: &CollectionV2) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_safe_collection_id(&collection.id) {
        issues.push(FieldIssue::new(
            "id",
            "Collection id must be col-default or col- followed by 32 lowercase hex characters",
        ));
    }
    if normalize_collection_name(&collection.name).map_or(true, |value| value != collection.name) {
        issues.push(FieldIssue::new(
            "name",
            "Collection name must be 1-128 bytes after trimming whitespace and contain no control characters",
        ));
    }
    if !is_safe_revision(&collection.revision) {
        issues.push(FieldIssue::new(
            "revision",
            "Collection revision must be rev- followed by 32 lowercase hex characters",
        ));
    }
    if let Err(issue) = validate_collection_auth_fields(collection.auth_mode, &collection.auth_ref)
    {
        issues.push(issue);
    }
    issues.extend(validate_collection_tree(&collection.nodes));
    validate_folder_nodes(&collection.nodes, "nodes", &mut issues);
    issues
}

pub fn validate_saved_example_v2(example: &SavedExampleV2) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_safe_example_id(&example.id) {
        issues.push(FieldIssue::new(
            "id",
            "Example id must be ex- followed by 32 lowercase hex characters",
        ));
    }
    if !is_safe_local_id(&example.request_id) || !example.request_id.starts_with("req-") {
        issues.push(FieldIssue::new(
            "requestId",
            "requestId must be a stable req- identifier",
        ));
    }
    if !is_safe_revision(&example.revision) {
        issues.push(FieldIssue::new(
            "revision",
            "Example revision must be rev- followed by 32 lowercase hex characters",
        ));
    }
    if example.order == 0 {
        issues.push(FieldIssue::new("order", "Order must be at least 1"));
    }
    if normalize_example_name(&example.name).map_or(true, |value| value != example.name) {
        issues.push(FieldIssue::new(
            "name",
            "Example name must be 1-128 bytes after trimming whitespace and contain no control characters",
        ));
    }
    issues.extend(validate_request_content_v2(&example.request, "request."));
    if let Some(response) = &example.response {
        issues.extend(validate_saved_example_response(response));
    }
    issues
}
