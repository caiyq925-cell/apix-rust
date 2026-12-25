//! v2 endpoint workspace port and Application forwarding methods.

use std::sync::Arc;

use super::Application;
use crate::domain::{
    AppError, EffectiveEndpoint, Endpoint, EndpointDraft, EndpointFolder, EndpointTreeV2,
    WorkspaceView,
};

/// Port used by [`Application`] to reach the formatVersion 2 endpoint workspace adapter.
/// Implemented by `apix-adapters` and attached during composition so Tauri commands stay thin
/// and future CLI/MCP hosts reuse the same use cases.
pub trait EndpointWorkspacePort: Send + Sync {
    /// Returns the v2 workspace view when the workspace root is formatVersion 2; `None` lets
    /// `Application::workspace_open` fall back to the v1 repository (fresh seeding, v1 and
    /// unsupported-version error semantics stay unchanged).
    fn workspace_view(&self) -> Result<Option<WorkspaceView>, AppError>;
    fn endpoint_trees(&self) -> Result<Vec<EndpointTreeV2>, AppError>;
    fn endpoint_tree(&self, collection_id: &str) -> Result<Option<EndpointTreeV2>, AppError>;
    fn endpoint_list(&self, collection_id: &str) -> Result<Vec<Endpoint>, AppError>;
    fn endpoint_load(
        &self,
        collection_id: &str,
        endpoint_id: &str,
    ) -> Result<(Endpoint, EffectiveEndpoint), AppError>;
    fn endpoint_create(
        &self,
        collection_id: &str,
        parent_folder_id: Option<&str>,
        index: Option<usize>,
        draft: EndpointDraft,
        base_tree_revision: Option<&str>,
    ) -> Result<Endpoint, AppError>;
    fn endpoint_update(
        &self,
        collection_id: &str,
        endpoint: &Endpoint,
        base_endpoint_revision: &str,
        base_tree_revision: &str,
    ) -> Result<Endpoint, AppError>;
    fn endpoint_delete(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        base_tree_revision: &str,
    ) -> Result<(), AppError>;
    fn endpoint_folder_create(
        &self,
        collection_id: &str,
        parent_folder_id: Option<&str>,
        index: Option<usize>,
        name: &str,
        base_tree_revision: Option<&str>,
    ) -> Result<EndpointFolder, AppError>;
    fn endpoint_folder_update(
        &self,
        collection_id: &str,
        folder: &EndpointFolder,
        base_tree_revision: &str,
    ) -> Result<EndpointFolder, AppError>;
    fn endpoint_folder_load(
        &self,
        collection_id: &str,
        folder_id: &str,
    ) -> Result<EndpointFolder, AppError>;
    fn endpoint_folder_delete(
        &self,
        collection_id: &str,
        folder_id: &str,
        base_tree_revision: &str,
    ) -> Result<(), AppError>;
}

impl Application {
    /// Attaches the v2 endpoint workspace port. Must be called before the application is cloned.
    pub fn with_endpoint_port(mut self, port: Arc<dyn EndpointWorkspacePort>) -> Self {
        Arc::get_mut(&mut self.inner)
            .expect("endpoint port must be attached before cloning Application")
            .endpoint_port = Some(port);
        self
    }

    pub(super) fn endpoint_port(&self) -> Result<&Arc<dyn EndpointWorkspacePort>, AppError> {
        self.inner
            .endpoint_port
            .as_ref()
            .ok_or_else(|| AppError::storage("V2 endpoint workspace is not available"))
    }

    pub fn workspace_endpoint_trees(&self) -> Result<Vec<EndpointTreeV2>, AppError> {
        self.endpoint_port()?.endpoint_trees()
    }

    pub fn endpoint_tree(&self, collection_id: &str) -> Result<Option<EndpointTreeV2>, AppError> {
        self.endpoint_port()?.endpoint_tree(collection_id)
    }

    pub fn endpoint_list(&self, collection_id: &str) -> Result<Vec<Endpoint>, AppError> {
        self.endpoint_port()?.endpoint_list(collection_id)
    }

    pub fn endpoint_load(
        &self,
        collection_id: &str,
        endpoint_id: &str,
    ) -> Result<(Endpoint, EffectiveEndpoint), AppError> {
        self.endpoint_port()?
            .endpoint_load(collection_id, endpoint_id)
    }

    pub fn endpoint_create(
        &self,
        collection_id: &str,
        parent_folder_id: Option<&str>,
        index: Option<usize>,
        draft: EndpointDraft,
        base_tree_revision: Option<&str>,
    ) -> Result<Endpoint, AppError> {
        self.endpoint_port()?.endpoint_create(
            collection_id,
            parent_folder_id,
            index,
            draft,
            base_tree_revision,
        )
    }

    pub fn endpoint_update(
        &self,
        collection_id: &str,
        endpoint: &Endpoint,
        base_endpoint_revision: &str,
        base_tree_revision: &str,
    ) -> Result<Endpoint, AppError> {
        self.endpoint_port()?.endpoint_update(
            collection_id,
            endpoint,
            base_endpoint_revision,
            base_tree_revision,
        )
    }

    pub fn endpoint_delete(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        base_tree_revision: &str,
    ) -> Result<(), AppError> {
        self.endpoint_port()?
            .endpoint_delete(collection_id, endpoint_id, base_tree_revision)
    }

    pub fn endpoint_folder_create(
        &self,
        collection_id: &str,
        parent_folder_id: Option<&str>,
        index: Option<usize>,
        name: &str,
        base_tree_revision: Option<&str>,
    ) -> Result<EndpointFolder, AppError> {
        self.endpoint_port()?.endpoint_folder_create(
            collection_id,
            parent_folder_id,
            index,
            name,
            base_tree_revision,
        )
    }

    pub fn endpoint_folder_update(
        &self,
        collection_id: &str,
        folder: &EndpointFolder,
        base_tree_revision: &str,
    ) -> Result<EndpointFolder, AppError> {
        self.endpoint_port()?
            .endpoint_folder_update(collection_id, folder, base_tree_revision)
    }

    pub fn endpoint_folder_load(
        &self,
        collection_id: &str,
        folder_id: &str,
    ) -> Result<EndpointFolder, AppError> {
        self.endpoint_port()?
            .endpoint_folder_load(collection_id, folder_id)
    }

    pub fn endpoint_folder_delete(
        &self,
        collection_id: &str,
        folder_id: &str,
        base_tree_revision: &str,
    ) -> Result<(), AppError> {
        self.endpoint_port()?
            .endpoint_folder_delete(collection_id, folder_id, base_tree_revision)
    }
}
