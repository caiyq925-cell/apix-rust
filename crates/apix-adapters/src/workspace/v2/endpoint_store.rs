//! V2 endpoint persistence and CRUD over `collections/<id>/endpoints/<endpointId>.yaml` with the
//! collection endpoint tree (`collections/<id>/endpoints.yaml`) as the optimistic-lock commit point.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2;
use apix_core::domain::{
    endpoint_parent_folder_chain, endpoint_tree_contains_endpoint, endpoint_tree_endpoint_ids,
    find_endpoint_folder, is_safe_collection_id, is_safe_endpoint_id, is_safe_folder_id,
    normalize_folder_name, remove_endpoint_folder, remove_endpoint_node, replace_endpoint_folder,
    resolve_endpoint_effective, validate_endpoint_tree_v2, validate_endpoint_v2, AppError,
    AuthSetting, EffectiveEndpoint, Endpoint, EndpointDraft, EndpointFolder, EndpointId,
    EndpointInheritanceContext, EndpointNodeV2, EndpointTreeV2, FieldIssue, KeyValue,
    NetworkSettings,
};

use apix_core::ports::IdGenerator;

use crate::ids::UuidGenerator;

use super::super::lock::{acquire_workspace_lock, DEFAULT_LOCK_TIMEOUT};
use super::endpoint_files::{EndpointFileV2, EndpointTreeFileV2};
use super::V2Workspace;

fn collection_dir(root: &Path, collection_id: &str) -> PathBuf {
    root.join("collections").join(collection_id)
}

fn tree_path(root: &Path, collection_id: &str) -> PathBuf {
    collection_dir(root, collection_id).join("endpoints.yaml")
}

fn endpoint_path(root: &Path, collection_id: &str, endpoint_id: &str) -> PathBuf {
    collection_dir(root, collection_id)
        .join("endpoints")
        .join(format!("{endpoint_id}.yaml"))
}

fn validate_collection_arg(collection_id: &str) -> Result<(), AppError> {
    if !is_safe_collection_id(collection_id) {
        return Err(AppError::validation(
            "Invalid collection id",
            vec![FieldIssue::new(
                "collectionId",
                "Collection id must be col-default or col- followed by 32 lowercase hex characters",
            )],
        ));
    }
    Ok(())
}

fn validate_endpoint_arg(endpoint_id: &str) -> Result<(), AppError> {
    if !is_safe_endpoint_id(endpoint_id) {
        return Err(AppError::validation(
            "Invalid endpoint id",
            vec![FieldIssue::new(
                "endpointId",
                "Endpoint id must be ep- followed by 32 lowercase hexadecimal characters",
            )],
        ));
    }
    Ok(())
}

fn validate_folder_arg(folder_id: &str) -> Result<(), AppError> {
    if !is_safe_folder_id(folder_id) {
        return Err(AppError::validation(
            "Invalid endpoint folder id",
            vec![FieldIssue::new(
                "folderId",
                "Folder id must be fld- followed by 32 lowercase hexadecimal characters",
            )],
        ));
    }
    Ok(())
}

fn read_tree_file(root: &Path, collection_id: &str) -> Result<Option<EndpointTreeV2>, AppError> {
    let path = tree_path(root, collection_id);
    if !path.is_file() {
        return Ok(None);
    }
    let raw = fs::read_to_string(&path)
        .map_err(|_| AppError::storage("Failed to read endpoint tree file"))?;
    let file = EndpointTreeFileV2::parse(&raw)?;
    file.into_domain(collection_id).map(Some)
}

fn read_endpoint_file(
    root: &Path,
    collection_id: &str,
    endpoint_id: &str,
) -> Result<Endpoint, AppError> {
    let path = endpoint_path(root, collection_id, endpoint_id);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(AppError::endpoint_not_found())
        }
        Err(_) => return Err(AppError::storage("Failed to read endpoint file")),
    };
    let file = EndpointFileV2::parse(&raw)?;
    if file.id != endpoint_id {
        return Err(AppError::storage(
            "Endpoint file id does not match its filename",
        ));
    }
    file.into_domain()
}

fn write_endpoint_file(
    root: &Path,
    collection_id: &str,
    endpoint: &Endpoint,
) -> Result<(), AppError> {
    let yaml = EndpointFileV2::from_domain(endpoint).to_yaml()?;
    let path = endpoint_path(root, collection_id, &endpoint.id.0);
    super::super::atomic_write(&path, yaml.as_bytes())
}

fn write_tree_file(
    root: &Path,
    collection_id: &str,
    tree: &EndpointTreeV2,
) -> Result<(), AppError> {
    let yaml = EndpointTreeFileV2::from_domain(tree).to_yaml()?;
    super::super::atomic_write(&tree_path(root, collection_id), yaml.as_bytes())
}

fn check_tree_base(current: Option<&EndpointTreeV2>, base: Option<&str>) -> Result<(), AppError> {
    let current_revision = current.map(|tree| tree.revision.as_str());
    if current_revision != base {
        return Err(AppError::endpoint_tree_conflict(current_revision));
    }
    Ok(())
}

fn find_folder_mut<'a>(
    nodes: &'a mut [EndpointNodeV2],
    folder_id: &str,
) -> Option<&'a mut EndpointFolder> {
    for node in nodes.iter_mut() {
        if let EndpointNodeV2::Folder(folder) = node {
            if folder.id == folder_id {
                return Some(folder);
            }
            if let Some(found) = find_folder_mut(&mut folder.children, folder_id) {
                return Some(found);
            }
        }
    }
    None
}

fn insert_at(
    nodes: &mut Vec<EndpointNodeV2>,
    index: Option<usize>,
    node: EndpointNodeV2,
) -> Result<(), AppError> {
    let position = index.unwrap_or(nodes.len());
    if position > nodes.len() {
        return Err(AppError::validation(
            "Invalid endpoint tree index",
            vec![FieldIssue::new(
                "index",
                "Index must not exceed the target children length",
            )],
        ));
    }
    nodes.insert(position, node);
    Ok(())
}

fn insert_node(
    nodes: &mut Vec<EndpointNodeV2>,
    parent_folder_id: Option<&str>,
    index: Option<usize>,
    node: EndpointNodeV2,
) -> Result<(), AppError> {
    match parent_folder_id {
        None => insert_at(nodes, index, node),
        Some(folder_id) => {
            let folder = find_folder_mut(nodes, folder_id)
                .ok_or_else(AppError::endpoint_folder_not_found)?;
            insert_at(&mut folder.children, index, node)
        }
    }
}

fn empty_tree(collection_id: &str) -> EndpointTreeV2 {
    EndpointTreeV2 {
        collection_id: collection_id.to_owned(),
        revision: String::new(),
        nodes: Vec::new(),
    }
}

fn read_collection_variables(root: &Path, collection_id: &str) -> Result<Vec<KeyValue>, AppError> {
    let path = collection_dir(root, collection_id).join("variables.yaml");
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|_| AppError::storage("Failed to read collection variables file"))?;
    Ok(
        super::super::variable_scopes::parse_collection_variables_file_v2(&raw, collection_id)?
            .variables,
    )
}

fn read_global_variables(root: &Path) -> Result<Vec<KeyValue>, AppError> {
    let path = root.join("globals.yaml");
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let raw =
        fs::read_to_string(&path).map_err(|_| AppError::storage("Failed to read globals file"))?;
    Ok(super::super::variable_scopes::parse_globals_file_v2(&raw)?.variables)
}

fn read_workspace_network(root: &Path) -> Result<NetworkSettings, AppError> {
    let path = root.join("network.yaml");
    if !path.is_file() {
        return Ok(NetworkSettings::default());
    }
    let raw =
        fs::read_to_string(&path).map_err(|_| AppError::storage("Failed to read network file"))?;
    Ok(super::super::network::parse_network_file_v2(&raw)?.settings)
}

impl V2Workspace {
    fn ensure_collection_lookup(&self, collection_id: &str) -> Result<(), AppError> {
        validate_collection_arg(collection_id)?;
        if !self
            .view()
            .collections
            .iter()
            .any(|collection| collection.id == collection_id)
        {
            return Err(AppError::collection_not_found());
        }
        Ok(())
    }

    pub fn load_endpoint_tree(
        &self,
        collection_id: &str,
    ) -> Result<Option<EndpointTreeV2>, AppError> {
        self.ensure_collection_lookup(collection_id)?;
        if self.format_version() != WORKSPACE_FORMAT_VERSION_V2 {
            return Ok(None);
        }
        read_tree_file(self.root_path(), collection_id)
    }

    pub fn load_endpoint(
        &self,
        collection_id: &str,
        endpoint_id: &str,
    ) -> Result<Endpoint, AppError> {
        self.ensure_collection_lookup(collection_id)?;
        validate_endpoint_arg(endpoint_id)?;
        if self.format_version() != WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::endpoint_not_found());
        }
        read_endpoint_file(self.root_path(), collection_id, endpoint_id)
    }

    pub fn list_endpoints(&self, collection_id: &str) -> Result<Vec<Endpoint>, AppError> {
        self.ensure_collection_lookup(collection_id)?;
        if self.format_version() != WORKSPACE_FORMAT_VERSION_V2 {
            return Ok(Vec::new());
        }
        let Some(tree) = read_tree_file(self.root_path(), collection_id)? else {
            return Ok(Vec::new());
        };
        let mut endpoints = Vec::new();
        for endpoint_id in endpoint_tree_endpoint_ids(&tree) {
            endpoints.push(read_endpoint_file(
                self.root_path(),
                collection_id,
                &endpoint_id,
            )?);
        }
        Ok(endpoints)
    }

    pub fn create_endpoint(
        &self,
        collection_id: &str,
        parent_folder_id: Option<&str>,
        index: Option<usize>,
        draft: EndpointDraft,
        base_tree_revision: Option<&str>,
    ) -> Result<Endpoint, AppError> {
        self.ensure_writable()?;
        self.ensure_collection_lookup(collection_id)?;
        let process_lock = Mutex::new(());
        let _guard = acquire_workspace_lock(self.root_path(), &process_lock, DEFAULT_LOCK_TIMEOUT)?;
        let root = self.root_path();
        let existing_tree = read_tree_file(root, collection_id)?;
        check_tree_base(existing_tree.as_ref(), base_tree_revision)?;
        let endpoint = draft.into_endpoint(
            EndpointId(UuidGenerator.next_id("ep")),
            UuidGenerator.next_id("rev"),
        );
        let issues = validate_endpoint_v2(&endpoint);
        if !issues.is_empty() {
            return Err(AppError::validation("Endpoint is invalid", issues));
        }
        let mut tree = existing_tree.unwrap_or_else(|| empty_tree(collection_id));
        insert_node(
            &mut tree.nodes,
            parent_folder_id,
            index,
            EndpointNodeV2::Endpoint {
                endpoint_id: endpoint.id.0.clone(),
            },
        )?;
        tree.revision = UuidGenerator.next_id("rev");
        let tree_issues = validate_endpoint_tree_v2(&tree, collection_id);
        if !tree_issues.is_empty() {
            return Err(AppError::validation(
                "Endpoint tree is invalid",
                tree_issues,
            ));
        }
        write_endpoint_file(root, collection_id, &endpoint)?;
        if let Err(error) = write_tree_file(root, collection_id, &tree) {
            let _ = fs::remove_file(endpoint_path(root, collection_id, &endpoint.id.0));
            return Err(error);
        }
        Ok(endpoint)
    }

    pub fn update_endpoint(
        &self,
        collection_id: &str,
        endpoint: &Endpoint,
        base_endpoint_revision: &str,
        base_tree_revision: &str,
    ) -> Result<Endpoint, AppError> {
        self.ensure_writable()?;
        self.ensure_collection_lookup(collection_id)?;
        validate_endpoint_arg(&endpoint.id.0)?;
        let process_lock = Mutex::new(());
        let _guard = acquire_workspace_lock(self.root_path(), &process_lock, DEFAULT_LOCK_TIMEOUT)?;
        let root = self.root_path();
        let Some(mut tree) = read_tree_file(root, collection_id)? else {
            return Err(AppError::endpoint_tree_conflict(None));
        };
        if tree.revision != base_tree_revision {
            return Err(AppError::endpoint_tree_conflict(Some(&tree.revision)));
        }
        if !endpoint_tree_contains_endpoint(&tree, &endpoint.id.0) {
            return Err(AppError::endpoint_not_found());
        }
        let current = read_endpoint_file(root, collection_id, &endpoint.id.0)?;
        if current.revision != base_endpoint_revision {
            return Err(AppError::endpoint_conflict(&current.revision));
        }
        let previous_bytes = fs::read(endpoint_path(root, collection_id, &endpoint.id.0)).ok();
        let mut updated = endpoint.clone();
        updated.revision = UuidGenerator.next_id("rev");
        let issues = validate_endpoint_v2(&updated);
        if !issues.is_empty() {
            return Err(AppError::validation("Endpoint is invalid", issues));
        }
        write_endpoint_file(root, collection_id, &updated)?;
        tree.revision = UuidGenerator.next_id("rev");
        if let Err(error) = write_tree_file(root, collection_id, &tree) {
            if let Some(bytes) = previous_bytes {
                let path = endpoint_path(root, collection_id, &updated.id.0);
                let _ = super::super::atomic_write(&path, &bytes);
            }
            return Err(error);
        }
        Ok(updated)
    }

    pub fn delete_endpoint(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        base_tree_revision: &str,
    ) -> Result<(), AppError> {
        self.ensure_writable()?;
        self.ensure_collection_lookup(collection_id)?;
        validate_endpoint_arg(endpoint_id)?;
        let process_lock = Mutex::new(());
        let _guard = acquire_workspace_lock(self.root_path(), &process_lock, DEFAULT_LOCK_TIMEOUT)?;
        let root = self.root_path();
        let Some(mut tree) = read_tree_file(root, collection_id)? else {
            return Err(AppError::endpoint_not_found());
        };
        if tree.revision != base_tree_revision {
            return Err(AppError::endpoint_tree_conflict(Some(&tree.revision)));
        }
        if !remove_endpoint_node(&mut tree, endpoint_id) {
            return Err(AppError::endpoint_not_found());
        }
        tree.revision = UuidGenerator.next_id("rev");
        let issues = validate_endpoint_tree_v2(&tree, collection_id);
        if !issues.is_empty() {
            return Err(AppError::validation("Endpoint tree is invalid", issues));
        }
        write_tree_file(root, collection_id, &tree)?;
        super::datamodel_store::remove_response_map_file(root, collection_id, endpoint_id);
        let path = endpoint_path(root, collection_id, endpoint_id);
        if let Err(error) = fs::remove_file(&path) {
            if error.kind() != std::io::ErrorKind::NotFound {
                // The loader tolerates unreferenced endpoint files as orphans; cleanup is retried
                // by the next delete or maintenance pass.
            }
        }
        Ok(())
    }

    pub fn create_endpoint_folder(
        &self,
        collection_id: &str,
        parent_folder_id: Option<&str>,
        index: Option<usize>,
        name: &str,
        base_tree_revision: Option<&str>,
    ) -> Result<EndpointFolder, AppError> {
        self.ensure_writable()?;
        self.ensure_collection_lookup(collection_id)?;
        if normalize_folder_name(name).map_or(true, |value| value != name) {
            return Err(AppError::validation(
                "Invalid endpoint folder name",
                vec![FieldIssue::new(
                    "name",
                    "Folder name must be 1-128 bytes after trimming whitespace and contain no control characters",
                )],
            ));
        }
        let process_lock = Mutex::new(());
        let _guard = acquire_workspace_lock(self.root_path(), &process_lock, DEFAULT_LOCK_TIMEOUT)?;
        let root = self.root_path();
        let existing_tree = read_tree_file(root, collection_id)?;
        check_tree_base(existing_tree.as_ref(), base_tree_revision)?;
        let folder = EndpointFolder::new(UuidGenerator.next_id("fld"), name.to_owned());
        let mut tree = existing_tree.unwrap_or_else(|| empty_tree(collection_id));
        insert_node(
            &mut tree.nodes,
            parent_folder_id,
            index,
            EndpointNodeV2::Folder(folder.clone()),
        )?;
        tree.revision = UuidGenerator.next_id("rev");
        let issues = validate_endpoint_tree_v2(&tree, collection_id);
        if !issues.is_empty() {
            return Err(AppError::validation("Endpoint tree is invalid", issues));
        }
        write_tree_file(root, collection_id, &tree)?;
        Ok(folder)
    }

    pub fn load_endpoint_folder(
        &self,
        collection_id: &str,
        folder_id: &str,
    ) -> Result<EndpointFolder, AppError> {
        self.ensure_collection_lookup(collection_id)?;
        validate_folder_arg(folder_id)?;
        if self.format_version() != WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::endpoint_folder_not_found());
        }
        let tree = read_tree_file(self.root_path(), collection_id)?
            .ok_or_else(AppError::endpoint_folder_not_found)?;
        find_endpoint_folder(&tree, folder_id)
            .cloned()
            .ok_or_else(AppError::endpoint_folder_not_found)
    }

    pub fn delete_endpoint_folder(
        &self,
        collection_id: &str,
        folder_id: &str,
        base_tree_revision: &str,
    ) -> Result<(), AppError> {
        self.ensure_writable()?;
        self.ensure_collection_lookup(collection_id)?;
        validate_folder_arg(folder_id)?;
        let process_lock = Mutex::new(());
        let _guard = acquire_workspace_lock(self.root_path(), &process_lock, DEFAULT_LOCK_TIMEOUT)?;
        let root = self.root_path();
        let Some(mut tree) = read_tree_file(root, collection_id)? else {
            return Err(AppError::endpoint_folder_not_found());
        };
        if tree.revision != base_tree_revision {
            return Err(AppError::endpoint_tree_conflict(Some(&tree.revision)));
        }
        let Some(folder) = find_endpoint_folder(&tree, folder_id) else {
            return Err(AppError::endpoint_folder_not_found());
        };
        if !folder.children.is_empty() {
            return Err(AppError::new(
                apix_core::domain::error_codes::INVALID_INPUT,
                "Folder is not empty",
                false,
            ));
        }
        if !remove_endpoint_folder(&mut tree, folder_id) {
            return Err(AppError::endpoint_folder_not_found());
        }
        tree.revision = UuidGenerator.next_id("rev");
        let issues = validate_endpoint_tree_v2(&tree, collection_id);
        if !issues.is_empty() {
            return Err(AppError::validation("Endpoint tree is invalid", issues));
        }
        write_tree_file(root, collection_id, &tree)?;
        Ok(())
    }

    pub fn update_endpoint_folder(
        &self,
        collection_id: &str,
        folder: &EndpointFolder,
        base_tree_revision: &str,
    ) -> Result<EndpointFolder, AppError> {
        self.ensure_writable()?;
        self.ensure_collection_lookup(collection_id)?;
        if !is_safe_folder_id(&folder.id) {
            return Err(AppError::validation(
                "Invalid endpoint folder id",
                vec![FieldIssue::new(
                    "folderId",
                    "Folder id must be fld- followed by 32 lowercase hexadecimal characters",
                )],
            ));
        }
        let process_lock = Mutex::new(());
        let _guard = acquire_workspace_lock(self.root_path(), &process_lock, DEFAULT_LOCK_TIMEOUT)?;
        let root = self.root_path();
        let Some(mut tree) = read_tree_file(root, collection_id)? else {
            return Err(AppError::endpoint_tree_conflict(None));
        };
        if tree.revision != base_tree_revision {
            return Err(AppError::endpoint_tree_conflict(Some(&tree.revision)));
        }
        if !replace_endpoint_folder(&mut tree, folder) {
            return Err(AppError::endpoint_folder_not_found());
        }
        tree.revision = UuidGenerator.next_id("rev");
        let issues = validate_endpoint_tree_v2(&tree, collection_id);
        if !issues.is_empty() {
            return Err(AppError::validation("Endpoint tree is invalid", issues));
        }
        write_tree_file(root, collection_id, &tree)?;
        Ok(folder.clone())
    }

    pub fn resolve_endpoint_effective(
        &self,
        collection_id: &str,
        endpoint_id: &str,
    ) -> Result<EffectiveEndpoint, AppError> {
        self.ensure_collection_lookup(collection_id)?;
        validate_endpoint_arg(endpoint_id)?;
        if self.format_version() != WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::endpoint_not_found());
        }
        let root = self.root_path();
        let tree = read_tree_file(root, collection_id)?.ok_or_else(AppError::endpoint_not_found)?;
        let endpoint = read_endpoint_file(root, collection_id, endpoint_id)?;
        let folder_chain = endpoint_parent_folder_chain(&tree, endpoint_id)
            .ok_or_else(AppError::endpoint_not_found)?;
        let collection = self
            .view()
            .collections
            .iter()
            .find(|collection| collection.id == collection_id)
            .ok_or_else(AppError::collection_not_found)?;
        let collection_auth = AuthSetting {
            mode: collection.auth_mode,
            auth_ref: collection.auth_ref.clone(),
        };
        let collection_variables = read_collection_variables(root, collection_id)?;
        let global_variables = read_global_variables(root)?;
        let workspace_network = read_workspace_network(root)?;
        let context = EndpointInheritanceContext {
            folder_chain: &folder_chain,
            collection_auth: &collection_auth,
            collection_variables: &collection_variables,
            global_variables: &global_variables,
            workspace_network: &workspace_network,
        };
        resolve_endpoint_effective(&endpoint, &context).map_err(|issue| {
            AppError::validation("Endpoint inheritance resolution failed", vec![issue])
        })
    }
}
