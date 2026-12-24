//! Tauri command adapters for saved Examples.

use super::*;

#[tauri::command]
pub(crate) async fn example_list(
    state: State<'_, DesktopState>,
    params: ExampleListParams,
) -> Result<SavedExampleListResponse, ApiError> {
    example_list_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn example_load(
    state: State<'_, DesktopState>,
    params: ExampleLoadParams,
) -> Result<SavedExample, ApiError> {
    example_load_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn example_save(
    state: State<'_, DesktopState>,
    params: ExampleSaveParams,
) -> Result<SavedExample, ApiError> {
    example_save_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn example_delete(
    state: State<'_, DesktopState>,
    params: ExampleDeleteParams,
) -> Result<SavedExampleListResponse, ApiError> {
    example_delete_inner(&state.app, params).await
}

pub(crate) async fn example_list_inner(
    app: &Application,
    params: ExampleListParams,
) -> Result<SavedExampleListResponse, ApiError> {
    app.example_list(&params.request_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn example_load_inner(
    app: &Application,
    params: ExampleLoadParams,
) -> Result<SavedExample, ApiError> {
    app.example_load(&params.request_id, &params.example_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn example_save_inner(
    app: &Application,
    params: ExampleSaveParams,
) -> Result<SavedExample, ApiError> {
    let draft: domain::SavedExampleDraft = params.draft.into();
    let temporary_variables: Vec<domain::KeyValue> = params
        .temporary_variables
        .into_iter()
        .map(Into::into)
        .collect();
    app.example_save_with_temporary(draft, temporary_variables)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn example_delete_inner(
    app: &Application,
    params: ExampleDeleteParams,
) -> Result<SavedExampleListResponse, ApiError> {
    app.example_delete(&params.request_id, &params.example_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}
