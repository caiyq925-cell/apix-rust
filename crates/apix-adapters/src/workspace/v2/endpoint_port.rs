//! Adapter implementing the core `EndpointWorkspacePort` over the S2 `V2Workspace` endpoint
//! store. Each call opens the v2 workspace handle and delegates; write locking and atomic
//! writes remain inside the S2 store (no extra outer lock is taken).

use std::path::PathBuf;

use apix_core::application::EndpointWorkspacePort;
use apix_core::domain::{
    AppError, EffectiveEndpoint, Endpoint, EndpointDraft, EndpointFolder, EndpointTreeV2,
    WorkspaceView,
};

use super::V2Workspace;

/// Workspace-root-bound adapter for formatVersion 2 endpoint operations.
#[derive(Debug, Clone)]
pub struct V2EndpointWorkspacePort {
    root: PathBuf,
}

impl V2EndpointWorkspacePort {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn open(&self) -> Result<V2Workspace, AppError> {
        V2Workspace::open(&self.root)
    }
}

impl EndpointWorkspacePort for V2EndpointWorkspacePort {
    fn workspace_view(&self) -> Result<Option<WorkspaceView>, AppError> {
        match V2Workspace::open(&self.root) {
            Ok(workspace)
                if workspace.format_version()
                    == apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2 =>
            {
                Ok(Some(workspace.view().clone()))
            }
            Ok(_) | Err(_) => Ok(None),
        }
    }

    fn endpoint_trees(&self) -> Result<Vec<EndpointTreeV2>, AppError> {
        let workspace = self.open()?;
        if workspace.format_version() != apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2 {
            return Ok(Vec::new());
        }
        let collection_ids: Vec<String> = workspace
            .view()
            .collections
            .iter()
            .map(|collection| collection.id.clone())
            .collect();
        let mut trees = Vec::new();
        for collection_id in collection_ids {
            if let Some(tree) = workspace.load_endpoint_tree(&collection_id)? {
                trees.push(tree);
            }
        }
        Ok(trees)
    }

    fn endpoint_tree(&self, collection_id: &str) -> Result<Option<EndpointTreeV2>, AppError> {
        let workspace = self.open()?;
        workspace.load_endpoint_tree(collection_id)
    }

    fn endpoint_list(&self, collection_id: &str) -> Result<Vec<Endpoint>, AppError> {
        let workspace = self.open()?;
        workspace.list_endpoints(collection_id)
    }

    fn endpoint_load(
        &self,
        collection_id: &str,
        endpoint_id: &str,
    ) -> Result<(Endpoint, EffectiveEndpoint), AppError> {
        let workspace = self.open()?;
        let endpoint = workspace.load_endpoint(collection_id, endpoint_id)?;
        let effective = workspace.resolve_endpoint_effective(collection_id, endpoint_id)?;
        Ok((endpoint, effective))
    }

    fn endpoint_create(
        &self,
        collection_id: &str,
        parent_folder_id: Option<&str>,
        index: Option<usize>,
        draft: EndpointDraft,
        base_tree_revision: Option<&str>,
    ) -> Result<Endpoint, AppError> {
        let workspace = self.open()?;
        workspace.create_endpoint(
            collection_id,
            parent_folder_id,
            index,
            draft,
            base_tree_revision,
        )
    }

    fn endpoint_update(
        &self,
        collection_id: &str,
        endpoint: &Endpoint,
        base_endpoint_revision: &str,
        base_tree_revision: &str,
    ) -> Result<Endpoint, AppError> {
        let workspace = self.open()?;
        workspace.update_endpoint(
            collection_id,
            endpoint,
            base_endpoint_revision,
            base_tree_revision,
        )
    }

    fn endpoint_delete(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        base_tree_revision: &str,
    ) -> Result<(), AppError> {
        let workspace = self.open()?;
        workspace.delete_endpoint(collection_id, endpoint_id, base_tree_revision)
    }

    fn endpoint_folder_create(
        &self,
        collection_id: &str,
        parent_folder_id: Option<&str>,
        index: Option<usize>,
        name: &str,
        base_tree_revision: Option<&str>,
    ) -> Result<EndpointFolder, AppError> {
        let workspace = self.open()?;
        workspace.create_endpoint_folder(
            collection_id,
            parent_folder_id,
            index,
            name,
            base_tree_revision,
        )
    }

    fn endpoint_folder_update(
        &self,
        collection_id: &str,
        folder: &EndpointFolder,
        base_tree_revision: &str,
    ) -> Result<EndpointFolder, AppError> {
        let workspace = self.open()?;
        workspace.update_endpoint_folder(collection_id, folder, base_tree_revision)
    }

    fn endpoint_folder_load(
        &self,
        collection_id: &str,
        folder_id: &str,
    ) -> Result<EndpointFolder, AppError> {
        let workspace = self.open()?;
        workspace.load_endpoint_folder(collection_id, folder_id)
    }

    fn endpoint_folder_delete(
        &self,
        collection_id: &str,
        folder_id: &str,
        base_tree_revision: &str,
    ) -> Result<(), AppError> {
        let workspace = self.open()?;
        workspace.delete_endpoint_folder(collection_id, folder_id, base_tree_revision)
    }
}
