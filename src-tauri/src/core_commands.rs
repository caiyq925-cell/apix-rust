//! Tauri command adapters for health, workspace and request lifecycle commands.

use super::*;

#[tauri::command]
pub(crate) fn health_check() -> HealthResponse {
    apix_core::application::health(&apix_core::adapters::SystemClock).into()
}

#[tauri::command]
pub(crate) async fn workspace_open(
    state: State<'_, DesktopState>,
) -> Result<WorkspaceOpenResponse, ApiError> {
    workspace_open_inner(&state.app).await
}

#[tauri::command]
pub(crate) async fn request_load(
    state: State<'_, DesktopState>,
    params: RequestLoadParams,
) -> Result<apix_core::contract::RequestDefinition, ApiError> {
    request_load_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn request_save(
    state: State<'_, DesktopState>,
    params: RequestSaveParams,
) -> Result<apix_core::contract::RequestDefinition, ApiError> {
    request_save_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn request_execute(
    state: State<'_, DesktopState>,
    params: RequestExecuteParams,
    on_event: Channel<ExecutionEventDto>,
) -> Result<ExecuteResponse, ApiError> {
    let sink: Arc<dyn EventSink> = Arc::new(ChannelSink { channel: on_event });
    request_execute_inner(&state.app, params, sink).await
}

#[tauri::command]
pub(crate) async fn request_cancel(
    state: State<'_, DesktopState>,
    params: RequestCancelParams,
) -> Result<CancelResponse, ApiError> {
    request_cancel_inner(&state.app, params).await
}

pub(crate) async fn workspace_open_inner(
    app: &Application,
) -> Result<WorkspaceOpenResponse, ApiError> {
    let mut response: WorkspaceOpenResponse = app.workspace_open().await?.into();
    if response.format_version == domain::limits::WORKSPACE_FORMAT_VERSION_V2 {
        let mut trees = Vec::new();
        for tree in app.workspace_endpoint_trees()? {
            let endpoints = app.endpoint_list(&tree.collection_id)?;
            trees.push(apix_core::contract::endpoint_tree_summary(
                &tree, &endpoints,
            ));
        }
        response.endpoint_trees = Some(trees);
    }
    Ok(response)
}

pub(crate) async fn request_load_inner(
    app: &Application,
    params: RequestLoadParams,
) -> Result<apix_core::contract::RequestDefinition, ApiError> {
    app.request_load(&params.request_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn request_save_inner(
    app: &Application,
    params: RequestSaveParams,
) -> Result<apix_core::contract::RequestDefinition, ApiError> {
    let draft: domain::RequestDraft = params.draft.into();
    let placement = params.placement.map(domain::RequestPlacement::from);
    let temporary_variables: Vec<domain::KeyValue> = params
        .temporary_variables
        .into_iter()
        .map(Into::into)
        .collect();
    app.request_save_with_placement_and_temporary(draft, placement, temporary_variables)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn request_execute_inner(
    app: &Application,
    params: RequestExecuteParams,
    sink: Arc<dyn EventSink>,
) -> Result<ExecuteResponse, ApiError> {
    let draft: domain::RequestDraft = params.draft.into();
    let temporary_variables: Vec<domain::KeyValue> = params
        .temporary_variables
        .into_iter()
        .map(Into::into)
        .collect();
    let execution_id = app
        .request_execute_with_params(
            draft,
            params.collection_id,
            params.parent_folder_id,
            temporary_variables,
            sink,
        )
        .await
        .map_err(ApiError::from)?;
    Ok(ExecuteResponse {
        execution_id: apix_core::contract::ExecutionId(execution_id.0),
    })
}

pub(crate) async fn request_cancel_inner(
    app: &Application,
    params: RequestCancelParams,
) -> Result<CancelResponse, ApiError> {
    app.request_cancel(&ExecutionId(params.execution_id.0))
        .await
        .map(Into::into)
        .map_err(Into::into)
}

#[tauri::command]
pub(crate) async fn history_list(
    state: State<'_, DesktopState>,
    params: HistoryListParams,
) -> Result<HistoryPage, ApiError> {
    history_list_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn execution_read_body(
    state: State<'_, DesktopState>,
    params: ReadBodyParams,
) -> Result<BodySlice, ApiError> {
    execution_read_body_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn environment_list(
    state: State<'_, DesktopState>,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_list_inner(&state.app).await
}

#[tauri::command]
pub(crate) async fn environment_create(
    state: State<'_, DesktopState>,
    params: EnvironmentCreateParams,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_create_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn environment_update(
    state: State<'_, DesktopState>,
    params: EnvironmentUpdateParams,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_update_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn environment_delete(
    state: State<'_, DesktopState>,
    params: EnvironmentDeleteParams,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_delete_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn environment_set_active(
    state: State<'_, DesktopState>,
    params: EnvironmentSetActiveParams,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_set_active_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn environment_set_secret(
    state: State<'_, DesktopState>,
    params: EnvironmentSetSecretParams,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_set_secret_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn environment_clear_secret(
    state: State<'_, DesktopState>,
    params: EnvironmentClearSecretParams,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_clear_secret_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn collection_create(
    state: State<'_, DesktopState>,
    params: CollectionCreateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    collection_create_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn collection_update(
    state: State<'_, DesktopState>,
    params: CollectionUpdateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    collection_update_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn collection_delete(
    state: State<'_, DesktopState>,
    params: CollectionDeleteParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    collection_delete_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn folder_create(
    state: State<'_, DesktopState>,
    params: FolderCreateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    folder_create_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn folder_update(
    state: State<'_, DesktopState>,
    params: FolderUpdateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    folder_update_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn folder_delete(
    state: State<'_, DesktopState>,
    params: FolderDeleteParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    folder_delete_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn tree_move(
    state: State<'_, DesktopState>,
    params: TreeMoveParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    tree_move_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn request_delete(
    state: State<'_, DesktopState>,
    params: RequestDeleteParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    request_delete_inner(&state.app, params).await
}
