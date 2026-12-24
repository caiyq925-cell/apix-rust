//! Tauri command adapters for authentication extensions (OAuth2, JWT, tree auth).

use super::*;
use apix_core::contract::{
    AuthListResponse, AuthOAuth2BeginResponse, AuthOAuth2CompleteParams, AuthOAuth2Params,
    TreeAuthUpdateParams,
};

#[tauri::command]
pub(crate) async fn auth_list(
    state: State<'_, DesktopState>,
) -> Result<AuthListResponse, ApiError> {
    auth_list_inner(&state.app).await
}

#[tauri::command]
pub(crate) async fn auth_create(
    state: State<'_, DesktopState>,
    params: AuthCreateParams,
) -> Result<AuthListResponse, ApiError> {
    auth_create_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn auth_update(
    state: State<'_, DesktopState>,
    params: AuthUpdateParams,
) -> Result<AuthListResponse, ApiError> {
    auth_update_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn auth_delete(
    state: State<'_, DesktopState>,
    params: AuthDeleteParams,
) -> Result<AuthListResponse, ApiError> {
    auth_delete_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn auth_set_secret(
    state: State<'_, DesktopState>,
    params: AuthSetSecretParams,
) -> Result<AuthListResponse, ApiError> {
    auth_set_secret_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn auth_clear_secret(
    state: State<'_, DesktopState>,
    params: AuthClearSecretParams,
) -> Result<AuthListResponse, ApiError> {
    auth_clear_secret_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn tree_auth_update(
    state: State<'_, DesktopState>,
    params: TreeAuthUpdateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    tree_auth_update_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn auth_oauth2_begin(
    state: State<'_, DesktopState>,
    params: AuthOAuth2Params,
) -> Result<AuthOAuth2BeginResponse, ApiError> {
    auth_oauth2_begin_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn auth_oauth2_complete(
    state: State<'_, DesktopState>,
    params: AuthOAuth2CompleteParams,
) -> Result<AuthListResponse, ApiError> {
    auth_oauth2_complete_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn auth_oauth2_acquire(
    state: State<'_, DesktopState>,
    params: AuthOAuth2Params,
) -> Result<AuthListResponse, ApiError> {
    auth_oauth2_acquire_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn auth_oauth2_refresh(
    state: State<'_, DesktopState>,
    params: AuthOAuth2Params,
) -> Result<AuthListResponse, ApiError> {
    auth_oauth2_refresh_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn auth_oauth2_clear(
    state: State<'_, DesktopState>,
    params: AuthOAuth2Params,
) -> Result<AuthListResponse, ApiError> {
    auth_oauth2_clear_inner(&state.app, params).await
}

pub(crate) async fn auth_list_inner(app: &Application) -> Result<AuthListResponse, ApiError> {
    app.auth_list().await.map(Into::into).map_err(Into::into)
}

pub(crate) async fn auth_create_inner(
    app: &Application,
    params: AuthCreateParams,
) -> Result<AuthListResponse, ApiError> {
    app.auth_create(params.into())
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn auth_update_inner(
    app: &Application,
    params: AuthUpdateParams,
) -> Result<AuthListResponse, ApiError> {
    app.auth_update(params.into())
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn auth_delete_inner(
    app: &Application,
    params: AuthDeleteParams,
) -> Result<AuthListResponse, ApiError> {
    app.auth_delete(&domain::AuthId(params.auth_id))
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn auth_set_secret_inner(
    app: &Application,
    params: AuthSetSecretParams,
) -> Result<AuthListResponse, ApiError> {
    app.auth_set_secret(&domain::AuthId(params.auth_id), &params.value)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn auth_clear_secret_inner(
    app: &Application,
    params: AuthClearSecretParams,
) -> Result<AuthListResponse, ApiError> {
    app.auth_clear_secret(&domain::AuthId(params.auth_id))
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn tree_auth_update_inner(
    app: &Application,
    params: TreeAuthUpdateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    app.tree_auth_update(params.into())
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn auth_oauth2_begin_inner(
    app: &Application,
    params: AuthOAuth2Params,
) -> Result<AuthOAuth2BeginResponse, ApiError> {
    app.auth_oauth2_begin(&domain::AuthId(params.auth_id))
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn auth_oauth2_complete_inner(
    app: &Application,
    params: AuthOAuth2CompleteParams,
) -> Result<AuthListResponse, ApiError> {
    app.auth_oauth2_complete(&domain::AuthId(params.auth_id), &params.callback_url)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn auth_oauth2_acquire_inner(
    app: &Application,
    params: AuthOAuth2Params,
) -> Result<AuthListResponse, ApiError> {
    app.auth_oauth2_acquire(&domain::AuthId(params.auth_id))
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn auth_oauth2_refresh_inner(
    app: &Application,
    params: AuthOAuth2Params,
) -> Result<AuthListResponse, ApiError> {
    app.auth_oauth2_refresh(&domain::AuthId(params.auth_id))
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn auth_oauth2_clear_inner(
    app: &Application,
    params: AuthOAuth2Params,
) -> Result<AuthListResponse, ApiError> {
    app.auth_oauth2_clear(&domain::AuthId(params.auth_id))
        .await
        .map(Into::into)
        .map_err(Into::into)
}
