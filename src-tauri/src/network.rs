//! Tauri command adapters for workspace network settings, session certificates and Cookie Jar.

use super::*;
use apix_core::contract::{
    CookieJarClearParams, CookieJarListResponse, NetworkCertificateKind,
    NetworkCertificateKindParams, NetworkCertificateSetParams, NetworkCertificateStatus,
    NetworkLoadResponse, NetworkUpdateParams,
};

fn certificate_kind_value(kind: &NetworkCertificateKind) -> &'static str {
    match kind {
        NetworkCertificateKind::Ca => "ca",
        NetworkCertificateKind::ClientIdentity => "clientIdentity",
    }
}

#[tauri::command]
pub(crate) async fn network_load(
    state: State<'_, DesktopState>,
) -> Result<NetworkLoadResponse, ApiError> {
    network_load_inner(&state.app).await
}

#[tauri::command]
pub(crate) async fn network_update(
    state: State<'_, DesktopState>,
    params: NetworkUpdateParams,
) -> Result<NetworkLoadResponse, ApiError> {
    network_update_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn network_certificate_set(
    state: State<'_, DesktopState>,
    params: NetworkCertificateSetParams,
) -> Result<NetworkCertificateStatus, ApiError> {
    network_certificate_set_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn network_certificate_clear(
    state: State<'_, DesktopState>,
    params: NetworkCertificateKindParams,
) -> Result<NetworkCertificateStatus, ApiError> {
    network_certificate_clear_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn cookie_jar_list(
    state: State<'_, DesktopState>,
) -> Result<CookieJarListResponse, ApiError> {
    cookie_jar_list_inner(&state.app).await
}

#[tauri::command]
pub(crate) async fn cookie_jar_clear(
    state: State<'_, DesktopState>,
    params: CookieJarClearParams,
) -> Result<CookieJarListResponse, ApiError> {
    cookie_jar_clear_inner(&state.app, params).await
}

pub(crate) async fn network_load_inner(app: &Application) -> Result<NetworkLoadResponse, ApiError> {
    app.network_load().await.map(Into::into).map_err(Into::into)
}

pub(crate) async fn network_update_inner(
    app: &Application,
    params: NetworkUpdateParams,
) -> Result<NetworkLoadResponse, ApiError> {
    app.network_update(params.settings.into(), params.base_revision)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn network_certificate_set_inner(
    app: &Application,
    params: NetworkCertificateSetParams,
) -> Result<NetworkCertificateStatus, ApiError> {
    let kind = certificate_kind_value(&params.kind);
    app.network_certificate_set(kind, &params.pem)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn network_certificate_clear_inner(
    app: &Application,
    params: NetworkCertificateKindParams,
) -> Result<NetworkCertificateStatus, ApiError> {
    let kind = certificate_kind_value(&params.kind);
    app.network_certificate_clear(kind)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn cookie_jar_list_inner(
    app: &Application,
) -> Result<CookieJarListResponse, ApiError> {
    app.cookie_jar_list()
        .await
        .map(|cookies| CookieJarListResponse {
            cookies: cookies.into_iter().map(Into::into).collect(),
        })
        .map_err(Into::into)
}

pub(crate) async fn cookie_jar_clear_inner(
    app: &Application,
    params: CookieJarClearParams,
) -> Result<CookieJarListResponse, ApiError> {
    app.cookie_jar_clear(params.domain)
        .await
        .map(|cookies| CookieJarListResponse {
            cookies: cookies.into_iter().map(Into::into).collect(),
        })
        .map_err(Into::into)
}
