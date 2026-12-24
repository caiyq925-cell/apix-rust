//! Collection/folder authentication storage helpers and optimistic tree auth updates.

use super::*;

pub(super) fn validate_collection_node_auth(nodes: &[CollectionNode]) -> Result<(), AppError> {
    for node in nodes {
        if let CollectionNode::Folder {
            auth_mode,
            auth_ref,
            children,
            ..
        } = node
        {
            if validate_folder_auth_fields(*auth_mode, auth_ref, "").is_err() {
                return Err(AppError::storage(
                    "Collection file has invalid folder authentication",
                ));
            }
            validate_collection_node_auth(children)?;
        }
    }
    Ok(())
}

fn set_folder_auth(
    nodes: &mut [CollectionNode],
    folder_id: &str,
    auth_mode: AuthMode,
    auth_ref: Option<String>,
) -> bool {
    for node in nodes.iter_mut() {
        if let CollectionNode::Folder {
            id,
            auth_mode: current_mode,
            auth_ref: current_ref,
            children,
            ..
        } = node
        {
            if id == folder_id {
                *current_mode = auth_mode;
                *current_ref = auth_ref;
                return true;
            }
            if set_folder_auth(children, folder_id, auth_mode, auth_ref.clone()) {
                return true;
            }
        }
    }
    false
}

impl FileWorkspaceRepository {
    pub(super) async fn load_collection_impl(
        &self,
        collection_id: &str,
    ) -> Result<Collection, AppError> {
        if !is_safe_collection_id(collection_id) {
            return Err(AppError::validation(
                "Collection validation failed",
                vec![FieldIssue::new(
                    "collectionId",
                    "Collection id must be col- followed by 32 lowercase hex characters",
                )],
            ));
        }
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        self.ensure_collection_exists(collection_id)?;
        let parsed = self.read_collection(collection_id)?;
        let mut collection = Collection::new(parsed.id, parsed.name, parsed.revision, parsed.nodes);
        collection.auth_mode = parsed.auth_mode;
        collection.auth_ref = parsed.auth_ref;
        Ok(collection)
    }

    pub(super) async fn update_tree_auth_impl(
        &self,
        update: TreeAuthUpdate,
    ) -> Result<WorkspaceView, AppError> {
        if !is_safe_collection_id(&update.collection_id) {
            return Err(AppError::validation(
                "Collection validation failed",
                vec![FieldIssue::new(
                    "collectionId",
                    "Collection id must be col- followed by 32 lowercase hex characters",
                )],
            ));
        }
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let workspace = self.read_workspace_file()?;
        if !workspace
            .collections
            .iter()
            .any(|id| id == &update.collection_id)
        {
            return Err(AppError::collection_not_found());
        }
        let mut collection = self.read_collection(&update.collection_id)?;
        Self::check_collection_revision(&collection, &update.base_revision)?;
        match update.node_kind.as_str() {
            "collection" => {
                if let Some(node_id) = update.node_id.as_deref().filter(|value| !value.is_empty()) {
                    let _ = node_id;
                    return Err(AppError::validation(
                        "Authentication validation failed",
                        vec![FieldIssue::new(
                            "nodeId",
                            "nodeId must be absent for collection authentication",
                        )],
                    ));
                }
                if update.auth_mode == AuthMode::Inherit {
                    return Err(AppError::validation(
                        "Authentication validation failed",
                        vec![FieldIssue::new(
                            "authMode",
                            "authMode inherit is not allowed on a collection",
                        )],
                    ));
                }
                let auth_ref = validate_collection_auth_fields(update.auth_mode, &update.auth_ref)
                    .map_err(|issue| {
                        AppError::validation("Authentication validation failed", vec![issue])
                    })?;
                collection.auth_mode = update.auth_mode;
                collection.auth_ref = auth_ref;
            }
            "folder" => {
                let node_id = update
                    .node_id
                    .as_deref()
                    .filter(|value| !value.is_empty())
                    .ok_or_else(|| {
                        AppError::validation(
                            "Authentication validation failed",
                            vec![FieldIssue::new(
                                "nodeId",
                                "nodeId is required for folder authentication",
                            )],
                        )
                    })?;
                if !is_safe_folder_id(node_id) {
                    return Err(AppError::validation(
                        "Authentication validation failed",
                        vec![FieldIssue::new(
                            "nodeId",
                            "Folder id must be fld- followed by 32 lowercase hex characters",
                        )],
                    ));
                }
                let auth_ref = validate_folder_auth_fields(update.auth_mode, &update.auth_ref, "")
                    .map_err(|issue| {
                        AppError::validation("Authentication validation failed", vec![issue])
                    })?;
                if !set_folder_auth(&mut collection.nodes, node_id, update.auth_mode, auth_ref) {
                    return Err(AppError::folder_not_found());
                }
            }
            _ => {
                return Err(AppError::validation(
                    "Authentication validation failed",
                    vec![FieldIssue::new(
                        "nodeKind",
                        "nodeKind must be collection or folder",
                    )],
                ))
            }
        }
        self.write_collection_nodes(
            &update.collection_id,
            &collection.name,
            &collection.nodes,
            collection.auth_mode,
            collection.auth_ref.as_deref(),
        )?;
        self.build_workspace_view()
    }
}
