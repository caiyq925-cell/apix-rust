//! Tauri command adapters for formatVersion 2 endpoint CRUD and endpoint folder tree commands.

use super::*;

#[tauri::command]
pub(crate) async fn endpoint_list(
    state: State<'_, DesktopState>,
    params: EndpointListParams,
) -> Result<EndpointListResponse, ApiError> {
    endpoint_list_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn endpoint_load(
    state: State<'_, DesktopState>,
    params: EndpointLoadParams,
) -> Result<EndpointLoadResponse, ApiError> {
    endpoint_load_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn endpoint_create(
    state: State<'_, DesktopState>,
    params: EndpointCreateParams,
) -> Result<EndpointDto, ApiError> {
    endpoint_create_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn endpoint_update(
    state: State<'_, DesktopState>,
    params: EndpointUpdateParams,
) -> Result<EndpointDto, ApiError> {
    endpoint_update_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn endpoint_delete(
    state: State<'_, DesktopState>,
    params: EndpointDeleteParams,
) -> Result<EndpointTreeSummary, ApiError> {
    endpoint_delete_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn endpoint_folder_create(
    state: State<'_, DesktopState>,
    params: EndpointFolderCreateParams,
) -> Result<EndpointTreeSummary, ApiError> {
    endpoint_folder_create_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn endpoint_folder_update(
    state: State<'_, DesktopState>,
    params: EndpointFolderUpdateParams,
) -> Result<EndpointTreeSummary, ApiError> {
    endpoint_folder_update_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn endpoint_folder_delete(
    state: State<'_, DesktopState>,
    params: EndpointFolderDeleteParams,
) -> Result<EndpointTreeSummary, ApiError> {
    endpoint_folder_delete_inner(&state.app, params)
}

#[tauri::command]
pub(crate) async fn endpoint_folder_load(
    state: State<'_, DesktopState>,
    params: EndpointFolderLoadParams,
) -> Result<EndpointFolderDto, ApiError> {
    endpoint_folder_load_inner(&state.app, params)
}

pub(crate) fn endpoint_list_inner(
    app: &Application,
    params: EndpointListParams,
) -> Result<EndpointListResponse, ApiError> {
    let endpoints = app.endpoint_list(&params.collection_id)?;
    let tree = app.endpoint_tree(&params.collection_id)?;
    Ok(EndpointListResponse {
        collection_id: params.collection_id,
        tree_revision: tree.map(|tree| tree.revision),
        endpoints: endpoints.into_iter().map(Into::into).collect(),
    })
}

pub(crate) fn endpoint_load_inner(
    app: &Application,
    params: EndpointLoadParams,
) -> Result<EndpointLoadResponse, ApiError> {
    let (endpoint, effective) = app.endpoint_load(&params.collection_id, &params.endpoint_id)?;
    Ok(EndpointLoadResponse {
        endpoint: endpoint.into(),
        effective: effective.into(),
    })
}

pub(crate) fn endpoint_create_inner(
    app: &Application,
    params: EndpointCreateParams,
) -> Result<EndpointDto, ApiError> {
    let draft: domain::EndpointDraft = params.draft.into();
    let created = app.endpoint_create(
        &params.collection_id,
        params.parent_folder_id.as_deref(),
        params.index,
        draft,
        params.base_tree_revision.as_deref(),
    )?;
    Ok(created.into())
}

pub(crate) fn endpoint_update_inner(
    app: &Application,
    params: EndpointUpdateParams,
) -> Result<EndpointDto, ApiError> {
    let endpoint: domain::Endpoint = params.endpoint.into();
    let updated = app.endpoint_update(
        &params.collection_id,
        &endpoint,
        &params.base_endpoint_revision,
        &params.base_tree_revision,
    )?;
    Ok(updated.into())
}

pub(crate) fn endpoint_delete_inner(
    app: &Application,
    params: EndpointDeleteParams,
) -> Result<EndpointTreeSummary, ApiError> {
    app.endpoint_delete(
        &params.collection_id,
        &params.endpoint_id,
        &params.base_tree_revision,
    )?;
    tree_summary_response(app, &params.collection_id)
}

pub(crate) fn endpoint_folder_create_inner(
    app: &Application,
    params: EndpointFolderCreateParams,
) -> Result<EndpointTreeSummary, ApiError> {
    app.endpoint_folder_create(
        &params.collection_id,
        params.parent_folder_id.as_deref(),
        params.index,
        &params.name,
        params.base_tree_revision.as_deref(),
    )?;
    tree_summary_response(app, &params.collection_id)
}

pub(crate) fn endpoint_folder_update_inner(
    app: &Application,
    params: EndpointFolderUpdateParams,
) -> Result<EndpointTreeSummary, ApiError> {
    let folder: domain::EndpointFolder = params.folder.into();
    app.endpoint_folder_update(&params.collection_id, &folder, &params.base_tree_revision)?;
    tree_summary_response(app, &params.collection_id)
}

pub(crate) fn endpoint_folder_delete_inner(
    app: &Application,
    params: EndpointFolderDeleteParams,
) -> Result<EndpointTreeSummary, ApiError> {
    app.endpoint_folder_delete(
        &params.collection_id,
        &params.folder_id,
        &params.base_tree_revision,
    )?;
    tree_summary_response(app, &params.collection_id)
}

pub(crate) fn endpoint_folder_load_inner(
    app: &Application,
    params: EndpointFolderLoadParams,
) -> Result<EndpointFolderDto, ApiError> {
    let folder = app.endpoint_folder_load(&params.collection_id, &params.folder_id)?;
    Ok((&folder).into())
}

fn tree_summary_response(
    app: &Application,
    collection_id: &str,
) -> Result<EndpointTreeSummary, ApiError> {
    let tree = app
        .endpoint_tree(collection_id)?
        .ok_or_else(domain::AppError::endpoint_not_found)?;
    let endpoints = app.endpoint_list(collection_id)?;
    Ok(apix_core::contract::endpoint_tree_summary(
        &tree, &endpoints,
    ))
}
