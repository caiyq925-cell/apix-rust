//! Tauri command adapters for import preview/apply/discard and cURL export.

use super::*;
use apix_core::contract::{
    ImportApplyParams, ImportApplyResponse, ImportPlanCreateParams, ImportPlanDiscardParams,
    ImportPlanDiscardResponse, ImportPlanResponse, RequestExportCurlParams,
    RequestExportCurlResponse,
};

pub(crate) async fn import_plan_create_inner(
    app: &Application,
    params: ImportPlanCreateParams,
) -> Result<ImportPlanResponse, ApiError> {
    app.import_plan_create(params.into())
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub(crate) async fn import_plan_discard_inner(
    app: &Application,
    params: ImportPlanDiscardParams,
) -> Result<ImportPlanDiscardResponse, ApiError> {
    app.import_plan_discard(&params.plan_id)
        .await
        .map(|()| ImportPlanDiscardResponse { discarded: true })
        .map_err(Into::into)
}

pub(crate) async fn import_apply_inner(
    app: &Application,
    params: ImportApplyParams,
) -> Result<ImportApplyResponse, ApiError> {
    let conflict_policy = params.conflict_policy.into();
    let variables = params
        .variables
        .map(|rows| rows.into_iter().map(Into::into).collect());
    app.import_apply(
        &params.plan_id,
        params.selected_item_ids,
        &params.collection_name,
        conflict_policy,
        variables,
    )
    .await
    .map(Into::into)
    .map_err(Into::into)
}

pub(crate) async fn request_export_curl_inner(
    app: &Application,
    params: RequestExportCurlParams,
) -> Result<RequestExportCurlResponse, ApiError> {
    let draft = params.draft.map(Into::into);
    app.request_export_curl(params.request_id.as_deref(), draft)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

#[tauri::command]
pub(crate) async fn import_plan_create(
    state: State<'_, DesktopState>,
    params: ImportPlanCreateParams,
) -> Result<ImportPlanResponse, ApiError> {
    import_plan_create_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn import_plan_discard(
    state: State<'_, DesktopState>,
    params: ImportPlanDiscardParams,
) -> Result<ImportPlanDiscardResponse, ApiError> {
    import_plan_discard_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn import_apply(
    state: State<'_, DesktopState>,
    params: ImportApplyParams,
) -> Result<ImportApplyResponse, ApiError> {
    import_apply_inner(&state.app, params).await
}

#[tauri::command]
pub(crate) async fn request_export_curl(
    state: State<'_, DesktopState>,
    params: RequestExportCurlParams,
) -> Result<RequestExportCurlResponse, ApiError> {
    request_export_curl_inner(&state.app, params).await
}
