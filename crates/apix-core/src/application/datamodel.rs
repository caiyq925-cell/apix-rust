//! v2 DataModel / ResponseMap workspace port and Application forwarding methods.

use std::sync::Arc;

use super::Application;
use crate::domain::{
    AppError, DataModelDraft, DataModelV2, EndpointResponseMapDraft, EndpointResponseMapV2,
    ResponseInstanceValidation,
};

/// Port used by [`Application`] to reach the formatVersion 2 DataModel store.
pub trait DataModelWorkspacePort: Send + Sync {
    fn datamodel_list(&self, collection_id: &str) -> Result<Vec<DataModelV2>, AppError>;
    fn datamodel_load(&self, datamodel_id: &str) -> Result<DataModelV2, AppError>;
    fn datamodel_create(
        &self,
        collection_id: &str,
        draft: DataModelDraft,
    ) -> Result<DataModelV2, AppError>;
    fn datamodel_update(
        &self,
        model: &DataModelV2,
        base_revision: &str,
    ) -> Result<DataModelV2, AppError>;
    fn datamodel_delete(&self, datamodel_id: &str, base_revision: &str) -> Result<(), AppError>;
    fn response_map_load(
        &self,
        collection_id: &str,
        endpoint_id: &str,
    ) -> Result<EndpointResponseMapV2, AppError>;
    fn response_map_create(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        draft: EndpointResponseMapDraft,
    ) -> Result<EndpointResponseMapV2, AppError>;
    fn response_map_update(
        &self,
        collection_id: &str,
        map: &EndpointResponseMapV2,
        base_revision: &str,
    ) -> Result<EndpointResponseMapV2, AppError>;
    fn response_map_delete(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        base_revision: &str,
    ) -> Result<(), AppError>;
    fn response_map_validate(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        status_code: u16,
        headers_json: &str,
        body_json: &str,
    ) -> Result<ResponseInstanceValidation, AppError>;
}

impl Application {
    /// Attaches the v2 DataModel workspace port. Must be called before the application is cloned.
    pub fn with_datamodel_port(mut self, port: Arc<dyn DataModelWorkspacePort>) -> Self {
        Arc::get_mut(&mut self.inner)
            .expect("datamodel port must be attached before cloning Application")
            .datamodel_port = Some(port);
        self
    }

    fn datamodel_port(&self) -> Result<&Arc<dyn DataModelWorkspacePort>, AppError> {
        self.inner
            .datamodel_port
            .as_ref()
            .ok_or_else(|| AppError::storage("V2 DataModel workspace is not available"))
    }

    pub fn datamodel_list(&self, collection_id: &str) -> Result<Vec<DataModelV2>, AppError> {
        self.datamodel_port()?.datamodel_list(collection_id)
    }

    pub fn datamodel_load(&self, datamodel_id: &str) -> Result<DataModelV2, AppError> {
        self.datamodel_port()?.datamodel_load(datamodel_id)
    }

    pub fn datamodel_create(
        &self,
        collection_id: &str,
        draft: DataModelDraft,
    ) -> Result<DataModelV2, AppError> {
        self.datamodel_port()?
            .datamodel_create(collection_id, draft)
    }

    pub fn datamodel_update(
        &self,
        model: &DataModelV2,
        base_revision: &str,
    ) -> Result<DataModelV2, AppError> {
        self.datamodel_port()?
            .datamodel_update(model, base_revision)
    }

    pub fn datamodel_delete(
        &self,
        datamodel_id: &str,
        base_revision: &str,
    ) -> Result<(), AppError> {
        self.datamodel_port()?
            .datamodel_delete(datamodel_id, base_revision)
    }

    pub fn response_map_load(
        &self,
        collection_id: &str,
        endpoint_id: &str,
    ) -> Result<EndpointResponseMapV2, AppError> {
        self.datamodel_port()?
            .response_map_load(collection_id, endpoint_id)
    }

    pub fn response_map_create(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        draft: EndpointResponseMapDraft,
    ) -> Result<EndpointResponseMapV2, AppError> {
        self.datamodel_port()?
            .response_map_create(collection_id, endpoint_id, draft)
    }

    pub fn response_map_update(
        &self,
        collection_id: &str,
        map: &EndpointResponseMapV2,
        base_revision: &str,
    ) -> Result<EndpointResponseMapV2, AppError> {
        self.datamodel_port()?
            .response_map_update(collection_id, map, base_revision)
    }

    pub fn response_map_delete(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        base_revision: &str,
    ) -> Result<(), AppError> {
        self.datamodel_port()?
            .response_map_delete(collection_id, endpoint_id, base_revision)
    }

    pub fn response_map_validate(
        &self,
        collection_id: &str,
        endpoint_id: &str,
        status_code: u16,
        headers_json: &str,
        body_json: &str,
    ) -> Result<ResponseInstanceValidation, AppError> {
        self.datamodel_port()?.response_map_validate(
            collection_id,
            endpoint_id,
            status_code,
            headers_json,
            body_json,
        )
    }
}
