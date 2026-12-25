//! Read-only workspace loader with formatVersion dispatch (1 → V1ReadOnly, 2 → v2 view) and the
//! shared write guard. S1b migration orchestration is in `super::migration`; single-file v2
//! writes remain out of scope until S2.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use apix_core::domain::{
    collection_request_ids, endpoint_tree_endpoint_ids, endpoint_tree_folder_ids, error_codes,
    is_safe_example_id, is_safe_local_id, migrate_request_v1_to_v2, migrate_saved_example_v1_to_v2,
    tree_contains_request, AppError, CollectionNode, CollectionV2, FieldIssue, RequestDefinitionV2,
    SavedExampleV2, WorkspaceView,
};
use apix_core::ports::IdGenerator;
use serde::Deserialize;

use super::super::*;
use super::files::{collection_view_from_v2, CollectionFileV2, EnvironmentFileV2, WorkspaceFileV2};
use super::request_files::{RequestFileV2, SavedExampleFileV2};

struct ReadOnlyIds;

impl IdGenerator for ReadOnlyIds {
    fn next_id(&self, _prefix: &str) -> String {
        unreachable!("read-only v2 loader never generates ids")
    }
}

fn read_only_repository(root: &Path) -> FileWorkspaceRepository {
    FileWorkspaceRepository::new(root.to_path_buf(), Arc::new(ReadOnlyIds))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FormatVersionProbe {
    format_version: u32,
}

/// Opened workspace handle. The root formatVersion selects the read-only v1 compatibility path
/// or the v2 loader; writes are always gated by `ensure_writable`.
#[derive(Debug)]
pub struct V2Workspace {
    root: PathBuf,
    format_version: u32,
    view: WorkspaceView,
}

impl V2Workspace {
    pub fn open(root: impl AsRef<Path>) -> Result<Self, AppError> {
        let root = root.as_ref().to_path_buf();
        let raw = fs::read_to_string(root.join("apix.yaml"))
            .map_err(|_| AppError::storage("Failed to read workspace file"))?;
        let probe: FormatVersionProbe = serde_yaml_ng::from_str(&raw)
            .map_err(|_| AppError::storage("Workspace file is not valid YAML"))?;
        match probe.format_version {
            1 => open_v1_read_only(root),
            2 => open_v2(root),
            _ => Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Workspace formatVersion is not supported",
                false,
            )),
        }
    }

    pub fn format_version(&self) -> u32 {
        self.format_version
    }

    pub fn view(&self) -> &WorkspaceView {
        &self.view
    }

    pub fn is_read_only(&self) -> bool {
        self.format_version == 1
    }

    pub(super) fn root_path(&self) -> &Path {
        &self.root
    }

    /// Shared write guard for every v2 write path: formatVersion 1 workspaces are read-only and
    /// reject before any directory, lock, journal or temporary file is created.
    pub fn ensure_writable(&self) -> Result<(), AppError> {
        match self.format_version {
            1 => Err(AppError::workspace_read_only()),
            2 => Ok(()),
            _ => Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Workspace formatVersion is not supported",
                false,
            )),
        }
    }

    pub fn load_request(&self, request_id: &str) -> Result<RequestDefinitionV2, AppError> {
        validate_request_id(request_id)?;
        match self.format_version {
            1 => {
                let repo = read_only_repository(&self.root);
                let (_, definition) = repo.locate_request(request_id)?;
                Ok(migrate_request_v1_to_v2(&definition))
            }
            2 => {
                let collection_id = self.collection_id_for_request(request_id)?;
                let path = self
                    .root
                    .join("collections")
                    .join(collection_id)
                    .join("requests")
                    .join(format!("{request_id}.yaml"));
                let raw = fs::read_to_string(path)
                    .map_err(|_| AppError::storage("Failed to read request file"))?;
                let file = RequestFileV2::parse(&raw)?;
                if file.id != request_id {
                    return Err(AppError::storage(
                        "Request file id does not match its filename",
                    ));
                }
                file.into_domain()
            }
            _ => Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Workspace formatVersion is not supported",
                false,
            )),
        }
    }

    pub fn load_example(
        &self,
        request_id: &str,
        example_id: &str,
    ) -> Result<SavedExampleV2, AppError> {
        validate_request_id(request_id)?;
        validate_example_id(example_id)?;
        let collection_id = self.collection_id_for_request(request_id)?;
        match self.format_version {
            1 => {
                let repo = read_only_repository(&self.root);
                let example = repo.read_example_file(&collection_id, request_id, example_id)?;
                Ok(migrate_saved_example_v1_to_v2(&example))
            }
            2 => {
                let path = self
                    .root
                    .join("collections")
                    .join(collection_id)
                    .join("requests")
                    .join(request_id)
                    .join("examples")
                    .join(format!("{example_id}.yaml"));
                let raw = fs::read_to_string(path)
                    .map_err(|_| AppError::storage("Failed to read saved example file"))?;
                let file = SavedExampleFileV2::parse(&raw)?;
                file.into_domain(request_id, example_id)
            }
            _ => Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Workspace formatVersion is not supported",
                false,
            )),
        }
    }

    /// Skeleton write entry kept for guard coverage; single-file v2 writes remain S2 scope.
    pub fn save_request_skeleton(&self, _request: &RequestDefinitionV2) -> Result<(), AppError> {
        self.ensure_writable()?;
        unreachable!("formatVersion 2 single-file writes remain out of scope until S2")
    }

    fn collection_id_for_request(&self, request_id: &str) -> Result<String, AppError> {
        if self.format_version == 1 {
            let repo = read_only_repository(&self.root);
            return repo.request_collection_id_value(request_id);
        }
        for collection in &self.view.collections {
            if tree_contains_request(&collection.nodes, request_id) {
                return Ok(collection.id.clone());
            }
        }
        Err(AppError::request_not_found())
    }
}

fn validate_request_id(request_id: &str) -> Result<(), AppError> {
    if !is_safe_local_id(request_id) || !request_id.starts_with("req-") {
        return Err(AppError::validation(
            "Invalid request id",
            vec![FieldIssue::new("requestId", "Invalid request identifier")],
        ));
    }
    Ok(())
}

fn validate_example_id(example_id: &str) -> Result<(), AppError> {
    if !is_safe_example_id(example_id) {
        return Err(AppError::validation(
            "Invalid example id",
            vec![FieldIssue::new(
                "exampleId",
                "Example id must be ex- followed by 32 lowercase hexadecimal characters",
            )],
        ));
    }
    Ok(())
}

fn open_v1_read_only(root: PathBuf) -> Result<V2Workspace, AppError> {
    let repo = read_only_repository(&root);
    let workspace = repo.read_workspace_file()?;
    let view = repo.build_workspace_view()?;
    if workspace.format_version != 1 || view.format_version != 1 {
        return Err(AppError::new(
            error_codes::UNSUPPORTED_FORMAT,
            "Workspace formatVersion is not supported",
            false,
        ));
    }
    Ok(V2Workspace {
        root,
        format_version: 1,
        view,
    })
}

fn open_v2(root: PathBuf) -> Result<V2Workspace, AppError> {
    let workspace_raw = fs::read_to_string(root.join("apix.yaml"))
        .map_err(|_| AppError::storage("Failed to read workspace file"))?;
    let workspace = WorkspaceFileV2::parse(&workspace_raw)?.into_validated()?;
    validate_environment_files(&root, &workspace)?;
    validate_auth_config_files(&root, &workspace)?;
    validate_optional_scope_files(&root)?;
    let mut collections = Vec::with_capacity(workspace.collections.len());
    let mut requests = Vec::new();
    let mut seen_requests = BTreeSet::new();
    let mut seen_endpoints = BTreeSet::new();
    for collection_id in &workspace.collections {
        let collection_dir = root.join("collections").join(collection_id);
        let raw = fs::read_to_string(collection_dir.join("collection.yaml"))
            .map_err(|_| AppError::storage("Failed to read collection file"))?;
        let collection = CollectionFileV2::parse(&raw)?.into_domain(collection_id)?;
        validate_collection_variables_file(&root, collection_id)?;
        validate_endpoint_files(&root, collection_id, &collection, &mut seen_endpoints)?;
        for request_id in collection_request_ids(&collection.nodes) {
            if !seen_requests.insert(request_id.clone()) {
                return Err(AppError::storage(
                    "A request id appears in more than one collection",
                ));
            }
            let raw = fs::read_to_string(
                collection_dir
                    .join("requests")
                    .join(format!("{request_id}.yaml")),
            )
            .map_err(|_| AppError::storage("Collection references an unreadable request"))?;
            let file = RequestFileV2::parse(&raw)?;
            if file.id != request_id {
                return Err(AppError::storage(
                    "Request file id does not match its filename",
                ));
            }
            let definition = file.into_domain()?;
            validate_example_files(&root, collection_id, &request_id)?;
            requests.push(definition.summary());
        }
        collections.push(collection_view_from_v2(collection));
    }
    super::datamodel_store::validate_datamodel_workspace(&root, &workspace.collections)?;
    Ok(V2Workspace {
        root,
        format_version: 2,
        view: WorkspaceView {
            workspace_id: workspace.id,
            workspace_name: workspace.name,
            format_version: 2,
            collections,
            requests,
        },
    })
}

fn validate_environment_files(root: &Path, workspace: &WorkspaceFileV2) -> Result<(), AppError> {
    for environment_id in workspace.environments.as_deref().unwrap_or(&[]) {
        let raw = fs::read_to_string(
            root.join("environments")
                .join(format!("{environment_id}.yaml")),
        )
        .map_err(|_| AppError::storage("Failed to read environment file"))?;
        EnvironmentFileV2::parse(&raw)?.into_domain(environment_id)?;
    }
    Ok(())
}

fn validate_auth_config_files(root: &Path, workspace: &WorkspaceFileV2) -> Result<(), AppError> {
    for auth_id in workspace.auth_configs.as_deref().unwrap_or(&[]) {
        let raw = fs::read_to_string(root.join("authConfigs").join(format!("{auth_id}.yaml")))
            .map_err(|_| AppError::storage("Failed to read authentication configuration file"))?;
        let config = super::files::parse_auth_config_file_v2(&raw)?;
        if config.id.0 != *auth_id {
            return Err(AppError::storage(
                "Authentication configuration file id does not match its filename",
            ));
        }
    }
    Ok(())
}

fn validate_optional_scope_files(root: &Path) -> Result<(), AppError> {
    let globals_path = root.join("globals.yaml");
    if globals_path.is_file() {
        let raw = fs::read_to_string(&globals_path)
            .map_err(|_| AppError::storage("Failed to read globals file"))?;
        variable_scopes::parse_globals_file_v2(&raw)?;
    }
    let network_path = root.join("network.yaml");
    if network_path.is_file() {
        let raw = fs::read_to_string(&network_path)
            .map_err(|_| AppError::storage("Failed to read network file"))?;
        network::parse_network_file_v2(&raw)?;
    }
    Ok(())
}

fn legacy_folder_ids(nodes: &[CollectionNode]) -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    fn visit(nodes: &[CollectionNode], ids: &mut BTreeSet<String>) {
        for node in nodes {
            if let CollectionNode::Folder { id, children, .. } = node {
                ids.insert(id.clone());
                visit(children, ids);
            }
        }
    }
    visit(nodes, &mut ids);
    ids
}

/// Validates `collections/<id>/endpoints.yaml` and every referenced endpoint file. Unreferenced
/// endpoint files are tolerated as orphans and skipped.
fn validate_endpoint_files(
    root: &Path,
    collection_id: &str,
    collection: &CollectionV2,
    seen_endpoints: &mut BTreeSet<String>,
) -> Result<(), AppError> {
    let tree_path = root
        .join("collections")
        .join(collection_id)
        .join("endpoints.yaml");
    if !tree_path.is_file() {
        return Ok(());
    }
    let raw = fs::read_to_string(&tree_path)
        .map_err(|_| AppError::storage("Failed to read endpoint tree file"))?;
    let tree = super::parse_endpoint_tree_file_v2(&raw, collection_id)?;
    let legacy_ids = legacy_folder_ids(&collection.nodes);
    for folder_id in endpoint_tree_folder_ids(&tree) {
        if legacy_ids.contains(&folder_id) {
            return Err(AppError::storage(
                "An endpoint folder id conflicts with a collection folder id",
            ));
        }
    }
    for endpoint_id in endpoint_tree_endpoint_ids(&tree) {
        if !seen_endpoints.insert(endpoint_id.clone()) {
            return Err(AppError::storage(
                "An endpoint id appears in more than one collection",
            ));
        }
        let path = root
            .join("collections")
            .join(collection_id)
            .join("endpoints")
            .join(format!("{endpoint_id}.yaml"));
        let raw = fs::read_to_string(path)
            .map_err(|_| AppError::storage("Collection references an unreadable endpoint"))?;
        let endpoint = super::parse_endpoint_file_v2(&raw)?;
        if endpoint.id.0 != endpoint_id {
            return Err(AppError::storage(
                "Endpoint file id does not match its filename",
            ));
        }
    }
    Ok(())
}

fn validate_collection_variables_file(root: &Path, collection_id: &str) -> Result<(), AppError> {
    let path = root
        .join("collections")
        .join(collection_id)
        .join("variables.yaml");
    if !path.is_file() {
        return Ok(());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|_| AppError::storage("Failed to read collection variables file"))?;
    variable_scopes::parse_collection_variables_file_v2(&raw, collection_id)?;
    Ok(())
}

fn validate_example_files(
    root: &Path,
    collection_id: &str,
    request_id: &str,
) -> Result<(), AppError> {
    let dir = root
        .join("collections")
        .join(collection_id)
        .join("requests")
        .join(request_id)
        .join("examples");
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err(AppError::storage("Failed to read saved examples directory")),
    };
    let mut example_ids = Vec::new();
    for entry in entries {
        let entry =
            entry.map_err(|_| AppError::storage("Failed to read saved examples directory"))?;
        let file_type = entry
            .file_type()
            .map_err(|_| AppError::storage("Failed to read saved examples directory"))?;
        if !file_type.is_file() {
            continue;
        }
        let file_name = entry.file_name();
        let Some(file_name) = file_name.to_str() else {
            return Err(AppError::storage("Saved example file name is invalid"));
        };
        if let Some(example_id) = file_name.strip_suffix(".yaml") {
            example_ids.push(example_id.to_owned());
        }
    }
    for example_id in example_ids {
        let raw = fs::read_to_string(dir.join(format!("{example_id}.yaml")))
            .map_err(|_| AppError::storage("Failed to read saved example file"))?;
        SavedExampleFileV2::parse(&raw)?.into_domain(request_id, &example_id)?;
    }
    Ok(())
}
