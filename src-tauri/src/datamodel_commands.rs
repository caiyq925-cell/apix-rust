//! Tauri command adapters for formatVersion 2 DataModel and ResponseMap CRUD/validation.

/// Wraps the existing command list and appends the read-only validation command without
/// growing the `lib.rs` registration list.
#[macro_export]
macro_rules! apix_generate_handler {
    ($($command:path),* $(,)?) => {
        tauri::generate_handler![$($command,)* response_map_validate]
    };
}

use apix_adapters::workspace::v2::{schema_from_ipc, schema_to_ipc};
use apix_core::contract::{
    datamodel_draft_from_dto, datamodel_from_dto, datamodel_to_dto, response_entry_from_dto,
    response_entry_to_dto, response_map_draft_from_dto, response_map_from_dto, response_map_to_dto,
    response_validation_to_dto, ApiError, DataModelCreateParams, DataModelDeleteParams,
    DataModelDeleteResponse, DataModelDto, DataModelListParams, DataModelListResponse,
    DataModelLoadParams, DataModelSummary, DataModelUpdateParams, EndpointResponseEntryDto,
    EndpointResponseMapDraftDto, EndpointResponseMapDto, ResponseMapCreateParams,
    ResponseMapDeleteParams, ResponseMapDeleteResponse, ResponseMapLoadParams,
    ResponseMapUpdateParams, ResponseMapValidateParams, ResponseMapValidateResponse,
};
use apix_core::domain::{
    DataModelV2, EndpointResponseEntry, EndpointResponseMapDraft, EndpointResponseMapV2,
};

use super::*;

#[tauri::command]
pub(crate) async fn datamodel_list(
    state: State<'_, DesktopState>,
    params: DataModelListParams,
) -> Result<DataModelListResponse, ApiError> {
    datamodel_list_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn datamodel_load(
    state: State<'_, DesktopState>,
    params: DataModelLoadParams,
) -> Result<DataModelDto, ApiError> {
    datamodel_load_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn datamodel_create(
    state: State<'_, DesktopState>,
    params: DataModelCreateParams,
) -> Result<DataModelDto, ApiError> {
    datamodel_create_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn datamodel_update(
    state: State<'_, DesktopState>,
    params: DataModelUpdateParams,
) -> Result<DataModelDto, ApiError> {
    datamodel_update_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn datamodel_delete(
    state: State<'_, DesktopState>,
    params: DataModelDeleteParams,
) -> Result<DataModelDeleteResponse, ApiError> {
    datamodel_delete_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn response_map_load(
    state: State<'_, DesktopState>,
    params: ResponseMapLoadParams,
) -> Result<EndpointResponseMapDto, ApiError> {
    response_map_load_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn response_map_create(
    state: State<'_, DesktopState>,
    params: ResponseMapCreateParams,
) -> Result<EndpointResponseMapDto, ApiError> {
    response_map_create_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn response_map_update(
    state: State<'_, DesktopState>,
    params: ResponseMapUpdateParams,
) -> Result<EndpointResponseMapDto, ApiError> {
    response_map_update_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn response_map_delete(
    state: State<'_, DesktopState>,
    params: ResponseMapDeleteParams,
) -> Result<ResponseMapDeleteResponse, ApiError> {
    response_map_delete_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn response_map_validate(
    state: State<'_, DesktopState>,
    params: ResponseMapValidateParams,
) -> Result<ResponseMapValidateResponse, ApiError> {
    response_map_validate_inner(&state.app, params)
}

pub(crate) fn datamodel_list_inner(
    app: &Application,
    params: DataModelListParams,
) -> Result<DataModelListResponse, ApiError> {
    let models = app.datamodel_list(&params.collection_id)?;
    Ok(DataModelListResponse {
        collection_id: params.collection_id,
        datamodels: models.iter().map(DataModelSummary::from).collect(),
    })
}

pub(crate) fn datamodel_load_inner(
    app: &Application,
    params: DataModelLoadParams,
) -> Result<DataModelDto, ApiError> {
    encode_datamodel(app.datamodel_load(&params.datamodel_id)?)
}

pub(crate) fn datamodel_create_inner(
    app: &Application,
    params: DataModelCreateParams,
) -> Result<DataModelDto, ApiError> {
    let schema = schema_from_ipc(&params.draft.schema, "schema")?;
    let draft = datamodel_draft_from_dto(params.draft, schema);
    encode_datamodel(app.datamodel_create(&params.collection_id, draft)?)
}

pub(crate) fn datamodel_update_inner(
    app: &Application,
    params: DataModelUpdateParams,
) -> Result<DataModelDto, ApiError> {
    let schema = schema_from_ipc(&params.datamodel.schema, "schema")?;
    let model = datamodel_from_dto(params.datamodel, schema);
    encode_datamodel(app.datamodel_update(&model, &params.base_revision)?)
}

pub(crate) fn datamodel_delete_inner(
    app: &Application,
    params: DataModelDeleteParams,
) -> Result<DataModelDeleteResponse, ApiError> {
    app.datamodel_delete(&params.datamodel_id, &params.base_revision)?;
    Ok(DataModelDeleteResponse {
        datamodel_id: params.datamodel_id,
    })
}

pub(crate) fn response_map_load_inner(
    app: &Application,
    params: ResponseMapLoadParams,
) -> Result<EndpointResponseMapDto, ApiError> {
    encode_response_map(app.response_map_load(&params.collection_id, &params.endpoint_id)?)
}

pub(crate) fn response_map_create_inner(
    app: &Application,
    params: ResponseMapCreateParams,
) -> Result<EndpointResponseMapDto, ApiError> {
    let draft = decode_response_map_draft(params.draft)?;
    encode_response_map(app.response_map_create(
        &params.collection_id,
        &params.endpoint_id,
        draft,
    )?)
}

pub(crate) fn response_map_update_inner(
    app: &Application,
    params: ResponseMapUpdateParams,
) -> Result<EndpointResponseMapDto, ApiError> {
    let map = decode_response_map(params.response_map)?;
    encode_response_map(app.response_map_update(
        &params.collection_id,
        &map,
        &params.base_revision,
    )?)
}

pub(crate) fn response_map_delete_inner(
    app: &Application,
    params: ResponseMapDeleteParams,
) -> Result<ResponseMapDeleteResponse, ApiError> {
    app.response_map_delete(
        &params.collection_id,
        &params.endpoint_id,
        &params.base_revision,
    )?;
    Ok(ResponseMapDeleteResponse {
        collection_id: params.collection_id,
        endpoint_id: params.endpoint_id,
    })
}

pub(crate) fn response_map_validate_inner(
    app: &Application,
    params: ResponseMapValidateParams,
) -> Result<ResponseMapValidateResponse, ApiError> {
    let result = app.response_map_validate(
        &params.collection_id,
        &params.endpoint_id,
        params.status_code,
        &params.headers_json,
        &params.body_json,
    )?;
    Ok(response_validation_to_dto(result))
}

fn encode_datamodel(model: DataModelV2) -> Result<DataModelDto, ApiError> {
    let schema = schema_to_ipc(&model.schema)?;
    Ok(datamodel_to_dto(model, schema))
}

fn encode_response_map(map: EndpointResponseMapV2) -> Result<EndpointResponseMapDto, ApiError> {
    let mut responses = Vec::with_capacity(map.responses.len());
    for entry in &map.responses {
        responses.push(encode_response_entry(entry)?);
    }
    Ok(response_map_to_dto(map, responses))
}

fn encode_response_entry(
    entry: &EndpointResponseEntry,
) -> Result<EndpointResponseEntryDto, ApiError> {
    Ok(response_entry_to_dto(
        entry,
        schema_to_ipc(&entry.headers_schema)?,
        schema_to_ipc(&entry.body_schema)?,
    ))
}

fn decode_response_map(dto: EndpointResponseMapDto) -> Result<EndpointResponseMapV2, ApiError> {
    let mut responses = Vec::with_capacity(dto.responses.len());
    for (index, entry) in dto.responses.iter().enumerate() {
        responses.push(decode_response_entry(entry, index)?);
    }
    Ok(response_map_from_dto(dto, responses))
}

fn decode_response_map_draft(
    dto: EndpointResponseMapDraftDto,
) -> Result<EndpointResponseMapDraft, ApiError> {
    let mut responses = Vec::with_capacity(dto.responses.len());
    for (index, entry) in dto.responses.iter().enumerate() {
        responses.push(decode_response_entry(entry, index)?);
    }
    Ok(response_map_draft_from_dto(dto, responses))
}

fn decode_response_entry(
    entry: &EndpointResponseEntryDto,
    index: usize,
) -> Result<EndpointResponseEntry, ApiError> {
    Ok(response_entry_from_dto(
        entry.clone(),
        schema_from_ipc(
            &entry.headers_schema,
            &format!("responses[{index}].headersSchema"),
        )?,
        schema_from_ipc(
            &entry.body_schema,
            &format!("responses[{index}].bodySchema"),
        )?,
    ))
}
