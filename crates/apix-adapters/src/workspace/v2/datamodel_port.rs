//! Adapter implementing the core `DataModelWorkspacePort` over the S1 `V2Workspace` store.

use std::path::PathBuf;

use apix_core::application::DataModelWorkspacePort;
use apix_core::domain::{
    AppError, DataModelDraft, DataModelV2, EndpointResponseMapDraft, EndpointResponseMapV2,
    ResponseInstanceValidation,
};

use super::V2Workspace;

#[derive(Debug, Clone)]
pub struct V2DataModelWorkspacePort {
    root: PathBuf,
}

impl V2DataModelWorkspacePort {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn open(&self) -> Result<V2Workspace, AppError> {
        V2Workspace::open(&self.root)
    }
}

impl DataModelWorkspacePort for V2DataModelWorkspacePort {
    fn datamodel_list(&self, collection_id: &str) -> Result<Vec<DataModelV2>, AppError> {
        self.open()?.list_datamodels(collection_id)
    }

    fn datamodel_load(&self, datamodel_id: &str) -> Result<DataModelV2, AppError> {
        self.open()?.load_datamodel(datamodel_id)
    }

    fn datamodel_create(
        &self,
        collection_id: &str,
        draft: DataModelDraft,
    ) -> Result<DataModelV2, AppError> {
        self.open()?.create_datamodel(collection_id, draft)
    }

    fn datamodel_update(
        &self,
        model: &DataModelV2,
        base_revision: &str,
    ) -> Result<DataModelV2, AppError> {
        self.open()?.update_datamodel(model, base_revision)
    }

    fn datamodel_delete(&self, datamodel_id: &str, base_revision: &str) -> Result<(), AppError> {
        self.open()?.delete_datamodel(datamodel_id, base_revision)
    }

    fn response_map_load(
        &self,
        collection_id: &str,
        endpoint_id: &str,
    ) -> Result<EndpointResponseMapV2, AppError> {
        self.open()?.load_response_map(collection_id, endpoint_id)
    }

    fn response_map_create(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        draft: EndpointResponseMapDraft,
    ) -> Result<EndpointResponseMapV2, AppError> {
        self.open()?
            .create_response_map(collection_id, endpoint_id, draft)
    }

    fn response_map_update(
        &self,
        collection_id: &str,
        map: &EndpointResponseMapV2,
        base_revision: &str,
    ) -> Result<EndpointResponseMapV2, AppError> {
        self.open()?
            .update_response_map(collection_id, map, base_revision)
    }

    fn response_map_delete(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        base_revision: &str,
    ) -> Result<(), AppError> {
        self.open()?
            .delete_response_map(collection_id, endpoint_id, base_revision)
    }

    fn response_map_validate(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        status_code: u16,
        headers_json: &str,
        body_json: &str,
    ) -> Result<ResponseInstanceValidation, AppError> {
        self.open()?.validate_response_map_instance(
            collection_id,
            endpoint_id,
            status_code,
            headers_json,
            body_json,
        )
    }
}
