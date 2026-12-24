//! Batch import persistence and crash recovery. New collections only; existing data is untouched.

use super::*;
use apix_core::domain::{
    import_invalid, normalize_collection_name, normalize_folder_name, partition_import_items,
    sanitize_import_name, unique_collection_name, ExistingImportSource, ImportApplyWrite,
    ImportApplyWriteResult, ImportConflictPolicy, ImportCreatedRequest,
};

impl FileWorkspaceRepository {
    fn existing_import_sources_locked(&self) -> Result<Vec<ExistingImportSource>, AppError> {
        let workspace = self.read_workspace_file()?;
        let mut sources = Vec::new();
        for collection_id in &workspace.collections {
            let collection = self.read_collection_structure(collection_id)?;
            for request_id in collection.request_ids() {
                let definition = self.read_request_file(collection_id, &request_id)?;
                if let Some(source) = definition.import_source {
                    sources.push(ExistingImportSource {
                        request_id: definition.id,
                        source,
                    });
                }
            }
        }
        Ok(sources)
    }

    pub(super) async fn existing_import_sources_impl(
        &self,
    ) -> Result<Vec<ExistingImportSource>, AppError> {
        if !self.workspace_path().exists() {
            return Ok(Vec::new());
        }
        self.existing_import_sources_locked()
    }

    pub(super) async fn existing_collection_names_impl(&self) -> Result<Vec<String>, AppError> {
        if !self.workspace_path().exists() {
            return Ok(Vec::new());
        }
        let workspace = self.read_workspace_file()?;
        let mut names = Vec::with_capacity(workspace.collections.len());
        for collection_id in &workspace.collections {
            names.push(self.read_collection_structure(collection_id)?.name);
        }
        Ok(names)
    }

    fn ensure_import_folder<'a>(
        &self,
        nodes: &'a mut Vec<CollectionNode>,
        name: &str,
    ) -> Result<&'a mut Vec<CollectionNode>, AppError> {
        let position = nodes.iter().position(|node| {
            matches!(node, CollectionNode::Folder { name: existing, .. } if existing == name)
        });
        let position = match position {
            Some(position) => position,
            None => {
                let id = self.ids.next_id("fld");
                nodes.push(CollectionNode::Folder {
                    id,
                    name: name.to_owned(),
                    auth_mode: AuthMode::Inherit,
                    auth_ref: None,
                    children: Vec::new(),
                });
                nodes.len() - 1
            }
        };
        match &mut nodes[position] {
            CollectionNode::Folder { children, .. } => Ok(children),
            CollectionNode::Request { .. } => Err(AppError::storage(
                "Import folder collided with a request node",
            )),
        }
    }

    fn insert_import_request(
        &self,
        nodes: &mut Vec<CollectionNode>,
        folder_path: &[String],
        request_id: String,
    ) -> Result<(), AppError> {
        let Some((first, rest)) = folder_path.split_first() else {
            nodes.push(CollectionNode::Request { request_id });
            return Ok(());
        };
        let cleaned = sanitize_import_name(first, "Folder", 128);
        let name = normalize_folder_name(&cleaned)
            .map_err(|_| import_invalid("Imported folder name is invalid"))?;
        let children = self.ensure_import_folder(nodes, &name)?;
        self.insert_import_request(children, rest, request_id)
    }

    pub(super) fn apply_import_impl(
        &self,
        write: ImportApplyWrite,
    ) -> Result<ImportApplyWriteResult, AppError> {
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let existing_sources = self.existing_import_sources_locked()?;
        let (create_indices, skipped, conflicts) =
            partition_import_items(&existing_sources, &write.items, write.conflict_policy);
        let mut workspace = self.read_workspace_file()?;
        let mut existing_names = Vec::with_capacity(workspace.collections.len());
        for collection_id in &workspace.collections {
            existing_names.push(self.read_collection_structure(collection_id)?.name);
        }
        let base_name = normalize_collection_name(&write.collection_name)
            .map_err(|_| import_invalid("Imported collection name is invalid"))?;
        let collection_name = if existing_names.iter().any(|name| name == &base_name) {
            match write.conflict_policy {
                ImportConflictPolicy::Skip => {
                    return Err(AppError::new(
                        error_codes::IMPORT_CONFLICT,
                        "A collection with this name already exists; rename it or choose keepBoth",
                        false,
                    )
                    .with_detail("collectionName", base_name));
                }
                ImportConflictPolicy::KeepBoth => {
                    unique_collection_name(&base_name, &existing_names)
                }
            }
        } else {
            base_name
        };
        let collection_id = self.ids.next_id("col");
        let mut nodes: Vec<CollectionNode> = Vec::new();
        let mut request_files: Vec<(String, RequestFile)> = Vec::new();
        let mut created: Vec<ImportCreatedRequest> = Vec::new();
        let mut request_ids: Vec<String> = Vec::new();
        for index in create_indices {
            let item = &write.items[index];
            if let Some(source) = &item.source {
                if !source.is_valid() {
                    return Err(import_invalid("Imported request source key is invalid"));
                }
            }
            let request_id = self.ids.next_id("req");
            let revision = self.ids.next_id("rev");
            let mut file = RequestFile::from_draft(request_id.clone(), revision, &item.draft);
            file.import_source = item.source.as_ref().map(ImportSourceFile::from_domain);
            self.insert_import_request(&mut nodes, &item.folder_path, request_id.clone())?;
            let name = item.draft.name.clone().unwrap_or_default();
            created.push(ImportCreatedRequest {
                item_id: item.item_id.clone(),
                request_id: RequestId(request_id.clone()),
                name,
                source_path: item.source_path.clone(),
            });
            request_ids.push(request_id.clone());
            request_files.push((request_id, file));
        }
        let tree_issues = validate_collection_tree(&nodes);
        if !tree_issues.is_empty() {
            let mut error = import_invalid("Imported collection tree is invalid");
            error.field_errors = tree_issues;
            return Err(error);
        }
        let journal = PendingTransaction::apply_import(&collection_id, &request_ids);
        self.write_journal(&journal)?;
        let write_result = (|| -> Result<(), AppError> {
            fs::create_dir_all(self.collection_dir(&collection_id).join("requests"))
                .map_err(|_| AppError::storage("Failed to create imported collection directory"))?;
            if !write.collection_variables.is_empty() {
                let revision = self.ids.next_id("rev");
                self.write_collection_variables_import(
                    &collection_id,
                    revision,
                    &write.collection_variables,
                )?;
            }
            for (request_id, file) in &request_files {
                self.write_yaml_checked(&self.request_path(&collection_id, request_id), file)?;
            }
            self.write_collection_nodes(
                &collection_id,
                &collection_name,
                &nodes,
                AuthMode::None,
                None,
            )?;
            workspace.collections.push(collection_id.clone());
            self.write_workspace_file_checked(&workspace)
        })();
        match write_result {
            Ok(()) => {
                let _ = self.remove_journal_if_exists();
                Ok(ImportApplyWriteResult {
                    collection_id,
                    collection_name,
                    created,
                    skipped,
                    conflicts,
                })
            }
            Err(error) => {
                if self.remove_collection_dir(&collection_id).is_ok() {
                    let _ = self.remove_journal_if_exists();
                }
                Err(error)
            }
        }
    }

    /// Recovery for `applyImport`: a valid `collection.yaml` is rolled forward into `apix.yaml`;
    /// an incomplete collection directory (requests written but no collection commit) is removed.
    pub(super) fn recover_apply_import(
        &self,
        collection_id: &str,
        _request_ids: &[String],
    ) -> Result<(), AppError> {
        if !self.workspace_path().exists() {
            self.remove_collection_dir(collection_id)?;
            return self.remove_journal_if_exists();
        }
        let mut workspace = self.read_workspace_file()?;
        let linked = workspace.collections.iter().any(|id| id == collection_id);
        if linked {
            if self.read_collection(collection_id).is_ok() {
                return self.remove_journal_if_exists();
            }
            workspace.collections.retain(|id| id != collection_id);
            self.write_workspace_file_checked(&workspace)?;
            self.remove_collection_dir(collection_id)?;
            return self.remove_journal_if_exists();
        }
        if self.collection_path(collection_id).exists() {
            if self.read_collection(collection_id).is_ok() {
                workspace.collections.push(collection_id.to_owned());
                self.write_workspace_file_checked(&workspace)?;
                return self.remove_journal_if_exists();
            }
            self.remove_collection_dir(collection_id)?;
            return self.remove_journal_if_exists();
        }
        self.remove_collection_dir(collection_id)?;
        self.remove_journal_if_exists()
    }
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
