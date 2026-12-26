//! V2 DataModel and response-map persistence, CRUD and workspace load validation.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2;
use apix_core::domain::{
    collect_schema_refs, is_safe_collection_id, is_safe_datamodel_id, is_safe_endpoint_id,
    resolve_json_schema, validate_catalog_refs, validate_datamodel_v2, validate_response_map_v2,
    validate_response_payload, AppError, DataModelCatalog, DataModelDraft, DataModelId,
    DataModelV2, EndpointResponseMapDraft, EndpointResponseMapV2, FieldIssue,
    ResponseInstanceValidation,
};
use apix_core::ports::IdGenerator;

use crate::ids::UuidGenerator;

use super::super::lock::{acquire_workspace_lock, DEFAULT_LOCK_TIMEOUT};
use super::datamodel_files::{DataModelFileV2, EndpointResponseMapFileV2};
use super::endpoint_files::EndpointTreeFileV2;
use super::V2Workspace;

fn collection_dir(root: &Path, collection_id: &str) -> PathBuf {
    root.join("collections").join(collection_id)
}

fn datamodel_path(root: &Path, collection_id: &str, datamodel_id: &str) -> PathBuf {
    collection_dir(root, collection_id)
        .join("datamodels")
        .join(format!("{datamodel_id}.yaml"))
}

fn response_map_path(root: &Path, collection_id: &str, endpoint_id: &str) -> PathBuf {
    collection_dir(root, collection_id)
        .join("responses")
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

fn validate_datamodel_arg(datamodel_id: &str) -> Result<(), AppError> {
    if !is_safe_datamodel_id(datamodel_id) {
        return Err(AppError::validation(
            "Invalid DataModel id",
            vec![FieldIssue::new(
                "datamodelId",
                "DataModel id must be dm- followed by 32 lowercase hexadecimal characters",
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

fn read_datamodel_file(
    root: &Path,
    collection_id: &str,
    datamodel_id: &str,
) -> Result<DataModelV2, AppError> {
    let path = datamodel_path(root, collection_id, datamodel_id);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(AppError::datamodel_not_found())
        }
        Err(_) => return Err(AppError::storage("Failed to read DataModel file")),
    };
    let file = DataModelFileV2::parse(&raw)?;
    if file.id != datamodel_id {
        return Err(AppError::storage(
            "DataModel file id does not match its filename",
        ));
    }
    file.into_domain()
}

fn write_datamodel_file(
    root: &Path,
    collection_id: &str,
    model: &DataModelV2,
) -> Result<(), AppError> {
    let yaml = DataModelFileV2::from_domain(model).to_yaml()?;
    super::super::atomic_write(
        &datamodel_path(root, collection_id, &model.id.0),
        yaml.as_bytes(),
    )
}

fn read_response_map_file(
    root: &Path,
    collection_id: &str,
    endpoint_id: &str,
) -> Result<EndpointResponseMapV2, AppError> {
    let path = response_map_path(root, collection_id, endpoint_id);
    let raw = match fs::read_to_string(&path) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(AppError::response_map_not_found())
        }
        Err(_) => return Err(AppError::storage("Failed to read response map file")),
    };
    let file = EndpointResponseMapFileV2::parse(&raw)?;
    if file.endpoint_id != endpoint_id {
        return Err(AppError::storage(
            "Response map file endpointId does not match its filename",
        ));
    }
    file.into_domain()
}

fn write_response_map_file(
    root: &Path,
    collection_id: &str,
    map: &EndpointResponseMapV2,
) -> Result<(), AppError> {
    let yaml = EndpointResponseMapFileV2::from_domain(map).to_yaml()?;
    super::super::atomic_write(
        &response_map_path(root, collection_id, &map.endpoint_id.0),
        yaml.as_bytes(),
    )
}

fn list_yaml_ids(dir: &Path, prefix_check: fn(&str) -> bool) -> Result<Vec<String>, AppError> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(_) => return Err(AppError::storage("Failed to read asset directory")),
    };
    let mut ids = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|_| AppError::storage("Failed to read asset directory"))?;
        let path = entry.path();
        if !path.is_file() {
            return Err(AppError::storage(
                "Asset directory contains a non-file entry",
            ));
        }
        let name = entry
            .file_name()
            .to_str()
            .ok_or_else(|| AppError::storage("Asset file name is invalid"))?
            .to_owned();
        let Some(id) = name.strip_suffix(".yaml") else {
            return Err(AppError::storage(
                "Asset directory contains an unexpected file",
            ));
        };
        if !prefix_check(id) {
            return Err(AppError::storage(
                "Asset file name is not a valid identifier",
            ));
        }
        ids.push(id.to_owned());
    }
    ids.sort();
    Ok(ids)
}

fn load_collection_datamodels(
    root: &Path,
    collection_id: &str,
) -> Result<Vec<DataModelV2>, AppError> {
    let dir = collection_dir(root, collection_id).join("datamodels");
    let mut models = Vec::new();
    for id in list_yaml_ids(&dir, is_safe_datamodel_id)? {
        models.push(read_datamodel_file(root, collection_id, &id)?);
    }
    Ok(models)
}

fn load_workspace_catalog(
    root: &Path,
    collection_ids: &[String],
) -> Result<(DataModelCatalog, Vec<(String, DataModelV2)>), AppError> {
    let mut catalog = DataModelCatalog::new();
    let mut located = Vec::new();
    for collection_id in collection_ids {
        for model in load_collection_datamodels(root, collection_id)? {
            catalog.insert_model(&model)?;
            located.push((collection_id.clone(), model));
        }
    }
    Ok((catalog, located))
}

fn schema_refs_exist(
    schema: &apix_core::domain::JsonSchema,
    catalog: &DataModelCatalog,
) -> Result<(), AppError> {
    resolve_json_schema(schema, catalog).map(|_| ())
}

fn response_map_refs_exist(
    map: &EndpointResponseMapV2,
    catalog: &DataModelCatalog,
) -> Result<(), AppError> {
    for entry in &map.responses {
        schema_refs_exist(&entry.headers_schema, catalog)?;
        schema_refs_exist(&entry.body_schema, catalog)?;
    }
    Ok(())
}

fn endpoint_exists(root: &Path, collection_id: &str, endpoint_id: &str) -> Result<bool, AppError> {
    let tree_path = collection_dir(root, collection_id).join("endpoints.yaml");
    if !tree_path.is_file() {
        return Ok(false);
    }
    let raw = fs::read_to_string(&tree_path)
        .map_err(|_| AppError::storage("Failed to read endpoint tree file"))?;
    let tree = EndpointTreeFileV2::parse(&raw)?.into_domain(collection_id)?;
    Ok(apix_core::domain::endpoint_tree_contains_endpoint(
        &tree,
        endpoint_id,
    ))
}

/// Validates DataModel files, `$ref` integrity and response maps after collections/endpoints load.
pub(super) fn validate_datamodel_workspace(
    root: &Path,
    collection_ids: &[String],
) -> Result<(), AppError> {
    let (catalog, _) = load_workspace_catalog(root, collection_ids)?;
    validate_catalog_refs(&catalog)?;
    for collection_id in collection_ids {
        let dir = collection_dir(root, collection_id).join("responses");
        for endpoint_id in list_yaml_ids(&dir, is_safe_endpoint_id)? {
            if !endpoint_exists(root, collection_id, &endpoint_id)? {
                return Err(AppError::storage(
                    "Response map references an endpoint that is not in the collection tree",
                ));
            }
            let map = read_response_map_file(root, collection_id, &endpoint_id)?;
            response_map_refs_exist(&map, &catalog)?;
        }
    }
    Ok(())
}

pub(super) fn remove_response_map_file(root: &Path, collection_id: &str, endpoint_id: &str) {
    let path = response_map_path(root, collection_id, endpoint_id);
    let _ = fs::remove_file(path);
}

impl V2Workspace {
    fn collection_ids(&self) -> Vec<String> {
        self.view()
            .collections
            .iter()
            .map(|collection| collection.id.clone())
            .collect()
    }

    fn ensure_collection_for_datamodel(&self, collection_id: &str) -> Result<(), AppError> {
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

    fn locate_datamodel(&self, datamodel_id: &str) -> Result<(String, DataModelV2), AppError> {
        validate_datamodel_arg(datamodel_id)?;
        if self.format_version() != WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::datamodel_not_found());
        }
        let mut found = None;
        for collection_id in self.collection_ids() {
            let path = datamodel_path(self.root_path(), &collection_id, datamodel_id);
            if path.is_file() {
                if found.is_some() {
                    return Err(AppError::storage(
                        "A DataModel id appears in more than one collection",
                    ));
                }
                found = Some((
                    collection_id.clone(),
                    read_datamodel_file(self.root_path(), &collection_id, datamodel_id)?,
                ));
            }
        }
        found.ok_or_else(AppError::datamodel_not_found)
    }

    pub fn load_datamodel(&self, datamodel_id: &str) -> Result<DataModelV2, AppError> {
        self.locate_datamodel(datamodel_id).map(|(_, model)| model)
    }

    pub fn list_datamodels(&self, collection_id: &str) -> Result<Vec<DataModelV2>, AppError> {
        self.ensure_collection_for_datamodel(collection_id)?;
        if self.format_version() != WORKSPACE_FORMAT_VERSION_V2 {
            return Ok(Vec::new());
        }
        load_collection_datamodels(self.root_path(), collection_id)
    }

    pub fn create_datamodel(
        &self,
        collection_id: &str,
        draft: DataModelDraft,
    ) -> Result<DataModelV2, AppError> {
        self.ensure_writable()?;
        self.ensure_collection_for_datamodel(collection_id)?;
        let process_lock = Mutex::new(());
        let _guard = acquire_workspace_lock(self.root_path(), &process_lock, DEFAULT_LOCK_TIMEOUT)?;
        let model = draft.into_datamodel(
            DataModelId(UuidGenerator.next_id("dm")),
            UuidGenerator.next_id("rev"),
        );
        let issues = validate_datamodel_v2(&model);
        if !issues.is_empty() {
            return Err(AppError::validation("DataModel is invalid", issues));
        }
        let (mut catalog, _) = load_workspace_catalog(self.root_path(), &self.collection_ids())?;
        catalog.insert_model(&model)?;
        validate_catalog_refs(&catalog)?;
        write_datamodel_file(self.root_path(), collection_id, &model)?;
        Ok(model)
    }

    pub fn update_datamodel(
        &self,
        model: &DataModelV2,
        base_revision: &str,
    ) -> Result<DataModelV2, AppError> {
        self.ensure_writable()?;
        validate_datamodel_arg(&model.id.0)?;
        let process_lock = Mutex::new(());
        let _guard = acquire_workspace_lock(self.root_path(), &process_lock, DEFAULT_LOCK_TIMEOUT)?;
        let (collection_id, current) = self.locate_datamodel(&model.id.0)?;
        if current.revision != base_revision {
            return Err(AppError::datamodel_conflict(&current.revision));
        }
        let mut updated = model.clone();
        updated.revision = UuidGenerator.next_id("rev");
        let issues = validate_datamodel_v2(&updated);
        if !issues.is_empty() {
            return Err(AppError::validation("DataModel is invalid", issues));
        }
        let (_, located) = load_workspace_catalog(self.root_path(), &self.collection_ids())?;
        let mut catalog = DataModelCatalog::new();
        for (_, existing) in located {
            if existing.id.0 == updated.id.0 {
                catalog.insert_model(&updated)?;
            } else {
                catalog.insert_model(&existing)?;
            }
        }
        validate_catalog_refs(&catalog)?;
        write_datamodel_file(self.root_path(), &collection_id, &updated)?;
        Ok(updated)
    }

    pub fn delete_datamodel(
        &self,
        datamodel_id: &str,
        base_revision: &str,
    ) -> Result<(), AppError> {
        self.ensure_writable()?;
        let process_lock = Mutex::new(());
        let _guard = acquire_workspace_lock(self.root_path(), &process_lock, DEFAULT_LOCK_TIMEOUT)?;
        let (collection_id, current) = self.locate_datamodel(datamodel_id)?;
        if current.revision != base_revision {
            return Err(AppError::datamodel_conflict(&current.revision));
        }
        let (catalog, _) = load_workspace_catalog(self.root_path(), &self.collection_ids())?;
        if !catalog.referencing_ids(datamodel_id).is_empty() {
            return Err(AppError::storage(
                "DataModel is still referenced by another schema",
            ));
        }
        for collection in self.collection_ids() {
            let dir = collection_dir(self.root_path(), &collection).join("responses");
            for endpoint_id in list_yaml_ids(&dir, is_safe_endpoint_id)? {
                let map = read_response_map_file(self.root_path(), &collection, &endpoint_id)?;
                let mut refs = Vec::new();
                for entry in &map.responses {
                    collect_schema_refs(&entry.headers_schema, &mut refs);
                    collect_schema_refs(&entry.body_schema, &mut refs);
                }
                if refs.iter().any(|path| path == datamodel_id) {
                    return Err(AppError::storage(
                        "DataModel is still referenced by a response map",
                    ));
                }
            }
        }
        fs::remove_file(datamodel_path(
            self.root_path(),
            &collection_id,
            datamodel_id,
        ))
        .map_err(|_| AppError::storage("Failed to delete DataModel file"))?;
        Ok(())
    }

    pub fn load_response_map(
        &self,
        collection_id: &str,
        endpoint_id: &str,
    ) -> Result<EndpointResponseMapV2, AppError> {
        self.ensure_collection_for_datamodel(collection_id)?;
        validate_endpoint_arg(endpoint_id)?;
        if self.format_version() != WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::response_map_not_found());
        }
        read_response_map_file(self.root_path(), collection_id, endpoint_id)
    }

    pub fn list_response_maps(
        &self,
        collection_id: &str,
    ) -> Result<Vec<EndpointResponseMapV2>, AppError> {
        self.ensure_collection_for_datamodel(collection_id)?;
        if self.format_version() != WORKSPACE_FORMAT_VERSION_V2 {
            return Ok(Vec::new());
        }
        let dir = collection_dir(self.root_path(), collection_id).join("responses");
        let mut maps = Vec::new();
        for endpoint_id in list_yaml_ids(&dir, is_safe_endpoint_id)? {
            maps.push(read_response_map_file(
                self.root_path(),
                collection_id,
                &endpoint_id,
            )?);
        }
        Ok(maps)
    }

    pub fn create_response_map(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        draft: EndpointResponseMapDraft,
    ) -> Result<EndpointResponseMapV2, AppError> {
        self.ensure_writable()?;
        self.ensure_collection_for_datamodel(collection_id)?;
        validate_endpoint_arg(endpoint_id)?;
        let process_lock = Mutex::new(());
        let _guard = acquire_workspace_lock(self.root_path(), &process_lock, DEFAULT_LOCK_TIMEOUT)?;
        if !endpoint_exists(self.root_path(), collection_id, endpoint_id)? {
            return Err(AppError::endpoint_not_found());
        }
        if response_map_path(self.root_path(), collection_id, endpoint_id).is_file() {
            return Err(AppError::validation(
                "Response map already exists",
                vec![FieldIssue::new(
                    "endpointId",
                    "An endpoint may have at most one response map",
                )],
            ));
        }
        let map = EndpointResponseMapV2 {
            endpoint_id: apix_core::domain::EndpointId(endpoint_id.to_owned()),
            revision: UuidGenerator.next_id("rev"),
            responses: draft.responses,
        };
        let issues = validate_response_map_v2(&map);
        if !issues.is_empty() {
            return Err(AppError::validation("Response map is invalid", issues));
        }
        let (catalog, _) = load_workspace_catalog(self.root_path(), &self.collection_ids())?;
        response_map_refs_exist(&map, &catalog)?;
        write_response_map_file(self.root_path(), collection_id, &map)?;
        Ok(map)
    }

    pub fn update_response_map(
        &self,
        collection_id: &str,
        map: &EndpointResponseMapV2,
        base_revision: &str,
    ) -> Result<EndpointResponseMapV2, AppError> {
        self.ensure_writable()?;
        self.ensure_collection_for_datamodel(collection_id)?;
        validate_endpoint_arg(&map.endpoint_id.0)?;
        let process_lock = Mutex::new(());
        let _guard = acquire_workspace_lock(self.root_path(), &process_lock, DEFAULT_LOCK_TIMEOUT)?;
        let current = read_response_map_file(self.root_path(), collection_id, &map.endpoint_id.0)?;
        if current.revision != base_revision {
            return Err(AppError::response_map_conflict(&current.revision));
        }
        let mut updated = map.clone();
        updated.revision = UuidGenerator.next_id("rev");
        let issues = validate_response_map_v2(&updated);
        if !issues.is_empty() {
            return Err(AppError::validation("Response map is invalid", issues));
        }
        let (catalog, _) = load_workspace_catalog(self.root_path(), &self.collection_ids())?;
        response_map_refs_exist(&updated, &catalog)?;
        write_response_map_file(self.root_path(), collection_id, &updated)?;
        Ok(updated)
    }

    pub fn delete_response_map(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        base_revision: &str,
    ) -> Result<(), AppError> {
        self.ensure_writable()?;
        self.ensure_collection_for_datamodel(collection_id)?;
        validate_endpoint_arg(endpoint_id)?;
        let process_lock = Mutex::new(());
        let _guard = acquire_workspace_lock(self.root_path(), &process_lock, DEFAULT_LOCK_TIMEOUT)?;
        let current = read_response_map_file(self.root_path(), collection_id, endpoint_id)?;
        if current.revision != base_revision {
            return Err(AppError::response_map_conflict(&current.revision));
        }
        fs::remove_file(response_map_path(
            self.root_path(),
            collection_id,
            endpoint_id,
        ))
        .map_err(|_| AppError::storage("Failed to delete response map file"))?;
        Ok(())
    }

    pub fn resolve_datamodel_schema(
        &self,
        datamodel_id: &str,
    ) -> Result<apix_core::domain::JsonSchema, AppError> {
        let model = self.load_datamodel(datamodel_id)?;
        let (catalog, _) = load_workspace_catalog(self.root_path(), &self.collection_ids())?;
        resolve_json_schema(&model.schema, &catalog)
    }

    /// Read-only instance validation against the persisted ResponseMap entry matching the status.
    pub fn validate_response_map_instance(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        status_code: u16,
        headers_json: &str,
        body_json: &str,
    ) -> Result<ResponseInstanceValidation, AppError> {
        if self.format_version() != WORKSPACE_FORMAT_VERSION_V2 {
            return Err(AppError::workspace_read_only());
        }
        self.ensure_collection_for_datamodel(collection_id)?;
        validate_endpoint_arg(endpoint_id)?;
        let map = read_response_map_file(self.root_path(), collection_id, endpoint_id)?;
        let (catalog, _) = load_workspace_catalog(self.root_path(), &self.collection_ids())?;
        Ok(validate_response_payload(
            &map,
            status_code,
            headers_json,
            body_json,
            &catalog,
        ))
    }
}
