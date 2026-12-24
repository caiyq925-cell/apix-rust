//! Tauri command adapters for Globals and per-collection variables.

use super::*;

#[tauri::command]
pub(crate) async fn globals_load(
    state: State<'_, DesktopState>,
) -> Result<PlainVariableScope, ApiError> {
    globals_load_inner(&state.app).await
}

#[tauri::command]
pub(crate) async fn globals_update(
    state: State<'_, DesktopState>,
    params: GlobalsUpdateParams,
) -> Result<PlainVariableScope, ApiError> {
    globals_update_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn collection_variables_load(
    state: State<'_, DesktopState>,
    params: CollectionVariablesLoadParams,
) -> Result<PlainVariableScope, ApiError> {
    collection_variables_load_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn collection_variables_update(
    state: State<'_, DesktopState>,
    params: CollectionVariablesUpdateParams,
) -> Result<PlainVariableScope, ApiError> {
    collection_variables_update_inner(&state.app, params).await
}

pub(crate) async fn globals_load_inner(app: &Application) -> Result<PlainVariableScope, ApiError> {
    app.globals_load().await.map(Into::into).map_err(Into::into)
}

pub(crate) async fn globals_update_inner(
    app: &Application,
    params: GlobalsUpdateParams,
) -> Result<PlainVariableScope, ApiError> {
    let variables: Vec<domain::KeyValue> = params.variables.into_iter().map(Into::into).collect();
    app.globals_update(variables, params.base_revision)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn collection_variables_load_inner(
    app: &Application,
    params: CollectionVariablesLoadParams,
) -> Result<PlainVariableScope, ApiError> {
    app.collection_variables_load(&params.collection_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn collection_variables_update_inner(
    app: &Application,
    params: CollectionVariablesUpdateParams,
) -> Result<PlainVariableScope, ApiError> {
    let variables: Vec<domain::KeyValue> = params.variables.into_iter().map(Into::into).collect();
    app.collection_variables_update(&params.collection_id, variables, params.base_revision)
        .await
        .map(Into::into)
        .map_err(Into::into)
}
