//! Workspace formatVersion 2 Endpoint/Operation domain model, recursive folder tree,
//! inheritance override primitives and pure validation. No filesystem or IPC dependencies.

use std::collections::BTreeSet;

use super::*;
use crate::domain::limits::{
    MAX_COLLECTION_NODES, MAX_FOLDER_DEPTH, MAX_PATH_PARAMS, MAX_PATH_PARAM_VALUE_BYTES,
    MAX_TIMEOUT_MS, MAX_URL_BYTES,
};

pub const ENDPOINT_NOT_FOUND: &str = "ENDPOINT_NOT_FOUND";
pub const ENDPOINT_FOLDER_NOT_FOUND: &str = "ENDPOINT_FOLDER_NOT_FOUND";

/// Stable endpoint identifier grammar: exactly `ep-<32 lowercase hex>`.
pub fn is_safe_endpoint_id(value: &str) -> bool {
    let Some(hex) = value.strip_prefix("ep-") else {
        return false;
    };
    hex.len() == 32
        && hex
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Tri-state override used by endpoint folders and the endpoint tree files:
/// omitted -> `Inherit`, explicit YAML `null` -> `Clear` (blocks outer layers),
/// any value -> `Set`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Override<T> {
    #[default]
    Inherit,
    Clear,
    Set(T),
}

impl<T> Override<T> {
    pub fn is_inherit(&self) -> bool {
        matches!(self, Self::Inherit)
    }

    pub fn as_set(&self) -> Option<&T> {
        match self {
            Self::Set(value) => Some(value),
            Self::Inherit | Self::Clear => None,
        }
    }
}

/// Script slot overrides for a folder (each slot resolves independently).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScriptSlots {
    pub pre_request: Override<String>,
    pub post_response: Override<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct EndpointId(pub String);

/// Endpoint metadata (tags live at the endpoint top level, mirroring the request metadata rules).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EndpointMetadataV2 {
    pub source: Option<ImportSource>,
    pub operation_key: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub updated_by: Option<UpdatedByV2>,
}

impl EndpointMetadataV2 {
    pub fn is_empty(&self) -> bool {
        self.source.is_none()
            && self.operation_key.is_none()
            && self.created_at.is_none()
            && self.updated_at.is_none()
            && self.updated_by.is_none()
    }

    pub fn to_metadata_v2(&self, tags: Vec<String>) -> MetadataV2 {
        MetadataV2 {
            tags,
            source: self.source.clone(),
            operation_key: self.operation_key.clone(),
            created_at: self.created_at.clone(),
            updated_at: self.updated_at.clone(),
            updated_by: self.updated_by,
        }
    }

    pub fn from_metadata_v2(metadata: MetadataV2) -> Self {
        Self {
            source: metadata.source,
            operation_key: metadata.operation_key,
            created_at: metadata.created_at,
            updated_at: metadata.updated_at,
            updated_by: metadata.updated_by,
        }
    }
}

/// Endpoint/Operation asset. `operation` embeds the shared v2 request content envelope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    pub id: EndpointId,
    pub revision: String,
    pub name: String,
    pub protocol: ProtocolType,
    pub path: String,
    pub params: Vec<KeyValue>,
    pub operation: RequestContentV2,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub metadata: EndpointMetadataV2,
}

/// Draft used to create a new endpoint; the store assigns the stable id and revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointDraft {
    pub name: String,
    pub protocol: ProtocolType,
    pub path: String,
    pub params: Vec<KeyValue>,
    pub operation: RequestContentV2,
    pub description: Option<String>,
    pub tags: Vec<String>,
    pub metadata: EndpointMetadataV2,
}

impl EndpointDraft {
    pub fn into_endpoint(self, id: EndpointId, revision: String) -> Endpoint {
        Endpoint {
            id,
            revision,
            name: self.name,
            protocol: self.protocol,
            path: self.path,
            params: self.params,
            operation: self.operation,
            description: self.description,
            tags: self.tags,
            metadata: self.metadata,
        }
    }
}

/// Recursive folder that may override auth/variables/scripts/network/timeout for descendants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointFolder {
    pub id: String,
    pub name: String,
    pub auth_mode: AuthMode,
    pub auth_ref: Option<String>,
    pub variables: Override<Vec<KeyValue>>,
    pub scripts: Override<ScriptSlots>,
    pub network: Override<RequestNetwork>,
    pub timeout_ms: Override<u64>,
    pub children: Vec<EndpointNodeV2>,
}

impl EndpointFolder {
    pub fn new(id: String, name: String) -> Self {
        Self {
            id,
            name,
            auth_mode: AuthMode::Inherit,
            auth_ref: None,
            variables: Override::Inherit,
            scripts: Override::Inherit,
            network: Override::Inherit,
            timeout_ms: Override::Inherit,
            children: Vec::new(),
        }
    }
}

/// Mixed collection endpoint tree node: recursive folder or reference to an endpoint file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EndpointNodeV2 {
    Folder(EndpointFolder),
    Endpoint { endpoint_id: String },
}

/// Collection endpoint tree persisted at `collections/<id>/endpoints.yaml`.
/// `revision` is the tree-level optimistic lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointTreeV2 {
    pub collection_id: String,
    pub revision: String,
    pub nodes: Vec<EndpointNodeV2>,
}

impl AppError {
    pub fn endpoint_not_found() -> Self {
        Self::new(ENDPOINT_NOT_FOUND, "Endpoint was not found", false)
    }

    pub fn endpoint_folder_not_found() -> Self {
        Self::new(
            ENDPOINT_FOLDER_NOT_FOUND,
            "Endpoint folder was not found",
            false,
        )
    }

    pub fn endpoint_conflict(current_revision: &str) -> Self {
        let mut details = BTreeMap::new();
        details.insert("currentRevision".to_owned(), current_revision.to_owned());
        Self {
            code: error_codes::SAVE_CONFLICT.to_owned(),
            message: "The endpoint was changed after this draft was loaded".to_owned(),
            retryable: false,
            field_errors: Vec::new(),
            details,
        }
    }

    pub fn endpoint_tree_conflict(current_revision: Option<&str>) -> Self {
        let mut details = BTreeMap::new();
        details.insert(
            "currentRevision".to_owned(),
            current_revision.unwrap_or("null").to_owned(),
        );
        Self {
            code: error_codes::SAVE_CONFLICT.to_owned(),
            message: "The endpoint tree was changed after it was loaded".to_owned(),
            retryable: false,
            field_errors: Vec::new(),
            details,
        }
    }
}

fn map_endpoint_metadata_issue(issue: FieldIssue) -> FieldIssue {
    match issue.field.strip_prefix("metadata.tags") {
        Some(rest) => FieldIssue::new(format!("tags{rest}"), issue.message),
        None => issue,
    }
}

/// Structural validation for an endpoint; see `validate_metadata_v2` / `validate_request_content_v2`.
pub fn validate_endpoint_v2(endpoint: &Endpoint) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_safe_endpoint_id(&endpoint.id.0) {
        issues.push(FieldIssue::new(
            "id",
            "Endpoint id must be ep- followed by 32 lowercase hex characters",
        ));
    }
    if !is_safe_revision(&endpoint.revision) {
        issues.push(FieldIssue::new(
            "revision",
            "Endpoint revision must be rev- followed by 32 lowercase hex characters",
        ));
    }
    if normalize_request_name(&endpoint.name).map_or(true, |value| value != endpoint.name) {
        issues.push(FieldIssue::new(
            "name",
            "Endpoint name must be 1-128 bytes after trimming whitespace and contain no control characters",
        ));
    }
    if endpoint.protocol != endpoint.operation.protocol {
        issues.push(FieldIssue::new(
            "protocol",
            "Endpoint protocol must match operation protocol",
        ));
    }
    if endpoint.path.len() > MAX_URL_BYTES || endpoint.path.contains('\0') {
        issues.push(FieldIssue::new(
            "path",
            format!("Endpoint path must be at most {MAX_URL_BYTES} bytes and must not contain NUL"),
        ));
    }
    if endpoint.params.len() > MAX_PATH_PARAMS {
        issues.push(FieldIssue::new(
            "params",
            format!("At most {MAX_PATH_PARAMS} endpoint params are allowed"),
        ));
    }
    for (index, param) in endpoint.params.iter().enumerate() {
        if !is_valid_path_param_key(&param.key) {
            issues.push(FieldIssue::new(
                format!("params[{index}].key"),
                "Param names must start with an ASCII letter or '_' and contain only ASCII letters, digits and '_'",
            ));
        }
        if param.value.len() > MAX_PATH_PARAM_VALUE_BYTES {
            issues.push(FieldIssue::new(
                format!("params[{index}].value"),
                format!("Param value must be at most {MAX_PATH_PARAM_VALUE_BYTES} bytes"),
            ));
        }
    }
    if let Some(description) = &endpoint.description {
        if description.len() > MAX_REQUEST_DESCRIPTION_BYTES || description.contains('\0') {
            issues.push(FieldIssue::new(
                "description",
                format!(
                    "Description must be at most {MAX_REQUEST_DESCRIPTION_BYTES} bytes and must not contain NUL"
                ),
            ));
        }
    }
    let metadata = endpoint.metadata.to_metadata_v2(endpoint.tags.clone());
    issues.extend(
        validate_metadata_v2(&metadata)
            .into_iter()
            .map(map_endpoint_metadata_issue),
    );
    issues.extend(validate_request_content_v2(
        &endpoint.operation,
        "operation.",
    ));
    issues
}

fn endpoint_tree_node_count(nodes: &[EndpointNodeV2]) -> usize {
    nodes
        .iter()
        .map(|node| match node {
            EndpointNodeV2::Endpoint { .. } => 1,
            EndpointNodeV2::Folder(folder) => 1 + endpoint_tree_node_count(&folder.children),
        })
        .sum()
}

/// Validates the recursive endpoint folder tree: ids, names, auth, overrides, depth and bounds.
pub fn validate_endpoint_tree_v2(
    tree: &EndpointTreeV2,
    expected_collection_id: &str,
) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if tree.collection_id != expected_collection_id || !is_safe_collection_id(&tree.collection_id) {
        issues.push(FieldIssue::new(
            "collectionId",
            "Endpoint tree collectionId must match its collection layout",
        ));
    }
    if !is_safe_revision(&tree.revision) {
        issues.push(FieldIssue::new(
            "revision",
            "Endpoint tree revision must be rev- followed by 32 lowercase hex characters",
        ));
    }
    if endpoint_tree_node_count(&tree.nodes) > MAX_COLLECTION_NODES {
        issues.push(FieldIssue::new(
            "nodes",
            format!("An endpoint tree may contain at most {MAX_COLLECTION_NODES} nodes"),
        ));
    }
    let mut folder_ids = BTreeSet::new();
    let mut endpoint_ids = BTreeSet::new();
    visit_tree_nodes(
        &tree.nodes,
        "nodes",
        0,
        &mut folder_ids,
        &mut endpoint_ids,
        &mut issues,
    );
    issues
}

fn visit_tree_nodes(
    nodes: &[EndpointNodeV2],
    prefix: &str,
    parent_depth: usize,
    folder_ids: &mut BTreeSet<String>,
    endpoint_ids: &mut BTreeSet<String>,
    issues: &mut Vec<FieldIssue>,
) {
    for (index, node) in nodes.iter().enumerate() {
        let field = format!("{prefix}[{index}]");
        match node {
            EndpointNodeV2::Endpoint { endpoint_id } => {
                if !is_safe_endpoint_id(endpoint_id) {
                    issues.push(FieldIssue::new(
                        format!("{field}.endpointId"),
                        "Endpoint reference must be ep- followed by 32 lowercase hex characters",
                    ));
                } else if !endpoint_ids.insert(endpoint_id.clone()) {
                    issues.push(FieldIssue::new(
                        format!("{field}.endpointId"),
                        "Endpoint appears more than once in the endpoint tree",
                    ));
                }
            }
            EndpointNodeV2::Folder(folder) => {
                let depth = parent_depth + 1;
                if depth > MAX_FOLDER_DEPTH {
                    issues.push(FieldIssue::new(
                        field.clone(),
                        format!("Folder nesting depth must not exceed {MAX_FOLDER_DEPTH}"),
                    ));
                }
                if !is_safe_folder_id(&folder.id) {
                    issues.push(FieldIssue::new(
                        format!("{field}.id"),
                        "Folder id must be fld- followed by 32 lowercase hex characters",
                    ));
                } else if !folder_ids.insert(folder.id.clone()) {
                    issues.push(FieldIssue::new(
                        format!("{field}.id"),
                        "Folder id appears more than once in the endpoint tree",
                    ));
                }
                if normalize_folder_name(&folder.name).map_or(true, |value| value != folder.name) {
                    issues.push(FieldIssue::new(
                        format!("{field}.name"),
                        "Folder name must be 1-128 bytes after trimming whitespace and contain no control characters",
                    ));
                }
                if let Err(issue) = validate_folder_auth_fields(
                    folder.auth_mode,
                    &folder.auth_ref,
                    &format!("{field}."),
                ) {
                    issues.push(issue);
                }
                if let Override::Set(rows) = &folder.variables {
                    issues.extend(validate_plain_variable_rows(
                        rows,
                        &format!("{field}.variables"),
                    ));
                }
                if let Override::Set(rows) = &folder.network {
                    for mut issue in validate_request_network(rows) {
                        issue.field =
                            issue
                                .field
                                .replacen("network.", &format!("{field}.network."), 1);
                        issues.push(issue);
                    }
                }
                if let Override::Set(timeout_ms) = folder.timeout_ms {
                    if !(MIN_TIMEOUT_MS..=MAX_TIMEOUT_MS).contains(&timeout_ms) {
                        issues.push(FieldIssue::new(
                            format!("{field}.timeoutMs"),
                            format!(
                                "Timeout must be between {MIN_TIMEOUT_MS} and {MAX_TIMEOUT_MS} ms"
                            ),
                        ));
                    }
                }
                visit_tree_nodes(
                    &folder.children,
                    &format!("{field}.children"),
                    depth,
                    folder_ids,
                    endpoint_ids,
                    issues,
                );
            }
        }
    }
}

pub fn endpoint_tree_endpoint_ids(tree: &EndpointTreeV2) -> Vec<String> {
    fn visit(nodes: &[EndpointNodeV2], output: &mut Vec<String>) {
        for node in nodes {
            match node {
                EndpointNodeV2::Endpoint { endpoint_id } => output.push(endpoint_id.clone()),
                EndpointNodeV2::Folder(folder) => visit(&folder.children, output),
            }
        }
    }
    let mut output = Vec::new();
    visit(&tree.nodes, &mut output);
    output
}

pub fn endpoint_tree_folder_ids(tree: &EndpointTreeV2) -> Vec<String> {
    fn visit(nodes: &[EndpointNodeV2], output: &mut Vec<String>) {
        for node in nodes {
            if let EndpointNodeV2::Folder(folder) = node {
                output.push(folder.id.clone());
                visit(&folder.children, output);
            }
        }
    }
    let mut output = Vec::new();
    visit(&tree.nodes, &mut output);
    output
}

pub fn endpoint_tree_contains_endpoint(tree: &EndpointTreeV2, endpoint_id: &str) -> bool {
    fn visit(nodes: &[EndpointNodeV2], endpoint_id: &str) -> bool {
        nodes.iter().any(|node| match node {
            EndpointNodeV2::Endpoint { endpoint_id: id } => id == endpoint_id,
            EndpointNodeV2::Folder(folder) => visit(&folder.children, endpoint_id),
        })
    }
    visit(&tree.nodes, endpoint_id)
}

pub fn find_endpoint_folder<'a>(
    tree: &'a EndpointTreeV2,
    folder_id: &str,
) -> Option<&'a EndpointFolder> {
    fn visit<'a>(nodes: &'a [EndpointNodeV2], folder_id: &str) -> Option<&'a EndpointFolder> {
        for node in nodes {
            if let EndpointNodeV2::Folder(folder) = node {
                if folder.id == folder_id {
                    return Some(folder);
                }
                if let Some(found) = visit(&folder.children, folder_id) {
                    return Some(found);
                }
            }
        }
        None
    }
    visit(&tree.nodes, folder_id)
}

/// Returns the containing folder chain for an endpoint, nearest parent first.
pub fn endpoint_parent_folder_chain<'a>(
    tree: &'a EndpointTreeV2,
    endpoint_id: &str,
) -> Option<Vec<&'a EndpointFolder>> {
    fn visit<'a>(
        nodes: &'a [EndpointNodeV2],
        endpoint_id: &str,
        trail: &mut Vec<&'a EndpointFolder>,
    ) -> bool {
        for node in nodes {
            match node {
                EndpointNodeV2::Endpoint { endpoint_id: id } => {
                    if id == endpoint_id {
                        return true;
                    }
                }
                EndpointNodeV2::Folder(folder) => {
                    trail.push(folder);
                    if visit(&folder.children, endpoint_id, trail) {
                        return true;
                    }
                    trail.pop();
                }
            }
        }
        false
    }
    let mut trail = Vec::new();
    if visit(&tree.nodes, endpoint_id, &mut trail) {
        trail.reverse();
        Some(trail)
    } else {
        None
    }
}

/// Removes an endpoint node from the tree, returning true when it was present.
pub fn remove_endpoint_node(tree: &mut EndpointTreeV2, endpoint_id: &str) -> bool {
    fn visit(nodes: &mut Vec<EndpointNodeV2>, endpoint_id: &str) -> bool {
        if let Some(index) = nodes.iter().position(|node| match node {
            EndpointNodeV2::Endpoint { endpoint_id: id } => id == endpoint_id,
            EndpointNodeV2::Folder(_) => false,
        }) {
            nodes.remove(index);
            return true;
        }
        for node in nodes.iter_mut() {
            if let EndpointNodeV2::Folder(folder) = node {
                if visit(&mut folder.children, endpoint_id) {
                    return true;
                }
            }
        }
        false
    }
    visit(&mut tree.nodes, endpoint_id)
}

/// Replaces a folder in place by id (including its children), returning true when found.
pub fn replace_endpoint_folder(tree: &mut EndpointTreeV2, folder: &EndpointFolder) -> bool {
    fn visit(nodes: &mut [EndpointNodeV2], folder: &EndpointFolder) -> bool {
        for node in nodes.iter_mut() {
            if let EndpointNodeV2::Folder(current) = node {
                if current.id == folder.id {
                    *current = folder.clone();
                    return true;
                }
                if visit(&mut current.children, folder) {
                    return true;
                }
            }
        }
        false
    }
    visit(&mut tree.nodes, folder)
}

/// Removes a folder node (and therefore its children) by id, returning true when found.
pub fn remove_endpoint_folder(tree: &mut EndpointTreeV2, folder_id: &str) -> bool {
    fn visit(nodes: &mut Vec<EndpointNodeV2>, folder_id: &str) -> bool {
        if let Some(index) = nodes.iter().position(
            |node| matches!(node, EndpointNodeV2::Folder(folder) if folder.id == folder_id),
        ) {
            nodes.remove(index);
            return true;
        }
        for node in nodes.iter_mut() {
            if let EndpointNodeV2::Folder(folder) = node {
                if visit(&mut folder.children, folder_id) {
                    return true;
                }
            }
        }
        false
    }
    visit(&mut tree.nodes, folder_id)
}

#[path = "endpoint/inheritance.rs"]
mod inheritance;
pub use inheritance::*;

#[cfg(test)]
#[path = "endpoint/tests.rs"]
mod tests;
