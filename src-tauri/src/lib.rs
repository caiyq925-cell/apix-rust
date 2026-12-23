use std::sync::Arc;

use apix_adapters::compose_with_report;
use apix_core::application::Application;
use apix_core::contract::{
    ApiError, AuthClearSecretParams, AuthCreateParams, AuthDeleteParams, AuthListResponse,
    AuthSetSecretParams, AuthUpdateParams, BodySlice, CancelResponse, CollectionCreateParams,
    CollectionDeleteParams, CollectionUpdateParams, EnvironmentClearSecretParams,
    EnvironmentCreateParams, EnvironmentDeleteParams, EnvironmentListResponse,
    EnvironmentSetActiveParams, EnvironmentSetSecretParams, EnvironmentUpdateParams,
    ExampleDeleteParams, ExampleListParams, ExampleLoadParams, ExampleSaveParams, ExecuteResponse,
    ExecutionEvent as ExecutionEventDto, FolderCreateParams, FolderDeleteParams,
    FolderUpdateParams, HealthResponse, HistoryListParams, HistoryPage, ReadBodyParams,
    RequestCancelParams, RequestDeleteParams, RequestExecuteParams, RequestLoadParams,
    RequestSaveParams, SavedExample, SavedExampleListResponse, TreeMoveParams, TreeNodeKind,
    WorkspaceOpenResponse,
};
use apix_core::domain::{self, ExecutionId};
use apix_core::ports::EventSink;
use tauri::ipc::Channel;
use tauri::{Manager, State};

struct DesktopState {
    app: Arc<Application>,
}

struct ChannelSink {
    channel: Channel<ExecutionEventDto>,
}

impl EventSink for ChannelSink {
    fn emit(&self, event: domain::ExecutionEvent) {
        let dto: ExecutionEventDto = event.into();
        // A disconnected UI must not cancel or fail a background execution.
        let _ = self.channel.send(dto);
    }
}

#[tauri::command]
fn health_check() -> HealthResponse {
    apix_core::application::health(&apix_core::adapters::SystemClock).into()
}

#[tauri::command]
async fn workspace_open(state: State<'_, DesktopState>) -> Result<WorkspaceOpenResponse, ApiError> {
    workspace_open_inner(&state.app).await
}

#[tauri::command]
async fn request_load(
    state: State<'_, DesktopState>,
    params: RequestLoadParams,
) -> Result<apix_core::contract::RequestDefinition, ApiError> {
    request_load_inner(&state.app, params).await
}

#[tauri::command]
async fn request_save(
    state: State<'_, DesktopState>,
    params: RequestSaveParams,
) -> Result<apix_core::contract::RequestDefinition, ApiError> {
    request_save_inner(&state.app, params).await
}

#[tauri::command]
async fn request_execute(
    state: State<'_, DesktopState>,
    params: RequestExecuteParams,
    on_event: Channel<ExecutionEventDto>,
) -> Result<ExecuteResponse, ApiError> {
    let sink: Arc<dyn EventSink> = Arc::new(ChannelSink { channel: on_event });
    request_execute_inner(&state.app, params, sink).await
}

#[tauri::command]
async fn request_cancel(
    state: State<'_, DesktopState>,
    params: RequestCancelParams,
) -> Result<CancelResponse, ApiError> {
    request_cancel_inner(&state.app, params).await
}

#[tauri::command]
async fn history_list(
    state: State<'_, DesktopState>,
    params: HistoryListParams,
) -> Result<HistoryPage, ApiError> {
    history_list_inner(&state.app, params).await
}

#[tauri::command]
async fn execution_read_body(
    state: State<'_, DesktopState>,
    params: ReadBodyParams,
) -> Result<BodySlice, ApiError> {
    execution_read_body_inner(&state.app, params).await
}

#[tauri::command]
async fn environment_list(
    state: State<'_, DesktopState>,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_list_inner(&state.app).await
}

#[tauri::command]
async fn environment_create(
    state: State<'_, DesktopState>,
    params: EnvironmentCreateParams,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_create_inner(&state.app, params).await
}

#[tauri::command]
async fn environment_update(
    state: State<'_, DesktopState>,
    params: EnvironmentUpdateParams,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_update_inner(&state.app, params).await
}

#[tauri::command]
async fn environment_delete(
    state: State<'_, DesktopState>,
    params: EnvironmentDeleteParams,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_delete_inner(&state.app, params).await
}

#[tauri::command]
async fn environment_set_active(
    state: State<'_, DesktopState>,
    params: EnvironmentSetActiveParams,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_set_active_inner(&state.app, params).await
}

#[tauri::command]
async fn environment_set_secret(
    state: State<'_, DesktopState>,
    params: EnvironmentSetSecretParams,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_set_secret_inner(&state.app, params).await
}

#[tauri::command]
async fn environment_clear_secret(
    state: State<'_, DesktopState>,
    params: EnvironmentClearSecretParams,
) -> Result<EnvironmentListResponse, ApiError> {
    environment_clear_secret_inner(&state.app, params).await
}

#[tauri::command]
async fn auth_list(state: State<'_, DesktopState>) -> Result<AuthListResponse, ApiError> {
    auth_list_inner(&state.app).await
}

#[tauri::command]
async fn auth_create(
    state: State<'_, DesktopState>,
    params: AuthCreateParams,
) -> Result<AuthListResponse, ApiError> {
    auth_create_inner(&state.app, params).await
}

#[tauri::command]
async fn auth_update(
    state: State<'_, DesktopState>,
    params: AuthUpdateParams,
) -> Result<AuthListResponse, ApiError> {
    auth_update_inner(&state.app, params).await
}

#[tauri::command]
async fn auth_delete(
    state: State<'_, DesktopState>,
    params: AuthDeleteParams,
) -> Result<AuthListResponse, ApiError> {
    auth_delete_inner(&state.app, params).await
}

#[tauri::command]
async fn auth_set_secret(
    state: State<'_, DesktopState>,
    params: AuthSetSecretParams,
) -> Result<AuthListResponse, ApiError> {
    auth_set_secret_inner(&state.app, params).await
}

#[tauri::command]
async fn auth_clear_secret(
    state: State<'_, DesktopState>,
    params: AuthClearSecretParams,
) -> Result<AuthListResponse, ApiError> {
    auth_clear_secret_inner(&state.app, params).await
}

#[tauri::command]
async fn collection_create(
    state: State<'_, DesktopState>,
    params: CollectionCreateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    collection_create_inner(&state.app, params).await
}

#[tauri::command]
async fn collection_update(
    state: State<'_, DesktopState>,
    params: CollectionUpdateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    collection_update_inner(&state.app, params).await
}

#[tauri::command]
async fn collection_delete(
    state: State<'_, DesktopState>,
    params: CollectionDeleteParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    collection_delete_inner(&state.app, params).await
}

#[tauri::command]
async fn folder_create(
    state: State<'_, DesktopState>,
    params: FolderCreateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    folder_create_inner(&state.app, params).await
}

#[tauri::command]
async fn folder_update(
    state: State<'_, DesktopState>,
    params: FolderUpdateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    folder_update_inner(&state.app, params).await
}

#[tauri::command]
async fn folder_delete(
    state: State<'_, DesktopState>,
    params: FolderDeleteParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    folder_delete_inner(&state.app, params).await
}

#[tauri::command]
async fn tree_move(
    state: State<'_, DesktopState>,
    params: TreeMoveParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    tree_move_inner(&state.app, params).await
}

#[tauri::command]
async fn request_delete(
    state: State<'_, DesktopState>,
    params: RequestDeleteParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    request_delete_inner(&state.app, params).await
}

#[tauri::command]
async fn example_list(
    state: State<'_, DesktopState>,
    params: ExampleListParams,
) -> Result<SavedExampleListResponse, ApiError> {
    example_list_inner(&state.app, params).await
}

#[tauri::command]
async fn example_load(
    state: State<'_, DesktopState>,
    params: ExampleLoadParams,
) -> Result<SavedExample, ApiError> {
    example_load_inner(&state.app, params).await
}

#[tauri::command]
async fn example_save(
    state: State<'_, DesktopState>,
    params: ExampleSaveParams,
) -> Result<SavedExample, ApiError> {
    example_save_inner(&state.app, params).await
}

#[tauri::command]
async fn example_delete(
    state: State<'_, DesktopState>,
    params: ExampleDeleteParams,
) -> Result<SavedExampleListResponse, ApiError> {
    example_delete_inner(&state.app, params).await
}

async fn workspace_open_inner(app: &Application) -> Result<WorkspaceOpenResponse, ApiError> {
    app.workspace_open()
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn request_load_inner(
    app: &Application,
    params: RequestLoadParams,
) -> Result<apix_core::contract::RequestDefinition, ApiError> {
    app.request_load(&params.request_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn request_save_inner(
    app: &Application,
    params: RequestSaveParams,
) -> Result<apix_core::contract::RequestDefinition, ApiError> {
    let draft: domain::RequestDraft = params.draft.into();
    let placement = params.placement.map(domain::RequestPlacement::from);
    app.request_save_with_placement(draft, placement)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn request_execute_inner(
    app: &Application,
    params: RequestExecuteParams,
    sink: Arc<dyn EventSink>,
) -> Result<ExecuteResponse, ApiError> {
    let draft: domain::RequestDraft = params.draft.into();
    let execution_id = app
        .request_execute(draft, sink)
        .await
        .map_err(ApiError::from)?;
    Ok(ExecuteResponse {
        execution_id: apix_core::contract::ExecutionId(execution_id.0),
    })
}

async fn request_cancel_inner(
    app: &Application,
    params: RequestCancelParams,
) -> Result<CancelResponse, ApiError> {
    app.request_cancel(&ExecutionId(params.execution_id.0))
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn history_list_inner(
    app: &Application,
    params: HistoryListParams,
) -> Result<HistoryPage, ApiError> {
    app.history_list(params.cursor, params.limit)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn execution_read_body_inner(
    app: &Application,
    params: ReadBodyParams,
) -> Result<BodySlice, ApiError> {
    let execution_id = ExecutionId(params.execution_id.0);
    app.execution_read_body(&execution_id, params.offset.get(), params.length.get())
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn environment_list_inner(app: &Application) -> Result<EnvironmentListResponse, ApiError> {
    app.environment_list()
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn environment_create_inner(
    app: &Application,
    params: EnvironmentCreateParams,
) -> Result<EnvironmentListResponse, ApiError> {
    app.environment_create(params.name)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn environment_update_inner(
    app: &Application,
    params: EnvironmentUpdateParams,
) -> Result<EnvironmentListResponse, ApiError> {
    let draft: domain::EnvironmentDraft = params.try_into().map_err(|issues| {
        ApiError::from(domain::AppError::validation(
            "Environment validation failed",
            issues,
        ))
    })?;
    app.environment_update(draft)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn environment_delete_inner(
    app: &Application,
    params: EnvironmentDeleteParams,
) -> Result<EnvironmentListResponse, ApiError> {
    let environment_id = domain::EnvironmentId(params.environment_id);
    app.environment_delete(&environment_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn environment_set_active_inner(
    app: &Application,
    params: EnvironmentSetActiveParams,
) -> Result<EnvironmentListResponse, ApiError> {
    let environment_id = domain::EnvironmentId(params.environment_id);
    app.environment_set_active(&environment_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn environment_set_secret_inner(
    app: &Application,
    params: EnvironmentSetSecretParams,
) -> Result<EnvironmentListResponse, ApiError> {
    app.environment_set_secret(
        &domain::EnvironmentId(params.environment_id),
        &params.key,
        &params.value,
    )
    .await
    .map(Into::into)
    .map_err(Into::into)
}

async fn environment_clear_secret_inner(
    app: &Application,
    params: EnvironmentClearSecretParams,
) -> Result<EnvironmentListResponse, ApiError> {
    app.environment_clear_secret(&domain::EnvironmentId(params.environment_id), &params.key)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn auth_list_inner(app: &Application) -> Result<AuthListResponse, ApiError> {
    app.auth_list().await.map(Into::into).map_err(Into::into)
}

async fn auth_create_inner(
    app: &Application,
    params: AuthCreateParams,
) -> Result<AuthListResponse, ApiError> {
    app.auth_create(params.into())
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn auth_update_inner(
    app: &Application,
    params: AuthUpdateParams,
) -> Result<AuthListResponse, ApiError> {
    app.auth_update(params.into())
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn auth_delete_inner(
    app: &Application,
    params: AuthDeleteParams,
) -> Result<AuthListResponse, ApiError> {
    app.auth_delete(&domain::AuthId(params.auth_id))
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn auth_set_secret_inner(
    app: &Application,
    params: AuthSetSecretParams,
) -> Result<AuthListResponse, ApiError> {
    app.auth_set_secret(&domain::AuthId(params.auth_id), &params.value)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn auth_clear_secret_inner(
    app: &Application,
    params: AuthClearSecretParams,
) -> Result<AuthListResponse, ApiError> {
    app.auth_clear_secret(&domain::AuthId(params.auth_id))
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn collection_create_inner(
    app: &Application,
    params: CollectionCreateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    app.collection_create(params.name)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn collection_update_inner(
    app: &Application,
    params: CollectionUpdateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    app.collection_update(&params.collection_id, params.name, params.base_revision)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn collection_delete_inner(
    app: &Application,
    params: CollectionDeleteParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    app.collection_delete(&params.collection_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn folder_create_inner(
    app: &Application,
    params: FolderCreateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    app.folder_create(
        &params.collection_id,
        params.parent_folder_id,
        params.name,
        params.base_revision,
    )
    .await
    .map(Into::into)
    .map_err(Into::into)
}

async fn folder_update_inner(
    app: &Application,
    params: FolderUpdateParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    app.folder_update(
        &params.collection_id,
        &params.folder_id,
        params.name,
        params.base_revision,
    )
    .await
    .map(Into::into)
    .map_err(Into::into)
}

async fn folder_delete_inner(
    app: &Application,
    params: FolderDeleteParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    app.folder_delete(
        &params.collection_id,
        &params.folder_id,
        params.base_revision,
    )
    .await
    .map(Into::into)
    .map_err(Into::into)
}

async fn tree_move_inner(
    app: &Application,
    params: TreeMoveParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    let node_kind = match params.node_kind {
        TreeNodeKind::Folder => "folder",
        TreeNodeKind::Request => "request",
    };
    app.tree_move(
        &params.collection_id,
        node_kind,
        &params.node_id,
        params.target_parent_folder_id,
        params.target_index as usize,
        params.base_revision,
    )
    .await
    .map(Into::into)
    .map_err(Into::into)
}

async fn request_delete_inner(
    app: &Application,
    params: RequestDeleteParams,
) -> Result<WorkspaceOpenResponse, ApiError> {
    app.delete_request(&params.request_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn example_list_inner(
    app: &Application,
    params: ExampleListParams,
) -> Result<SavedExampleListResponse, ApiError> {
    app.example_list(&params.request_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn example_load_inner(
    app: &Application,
    params: ExampleLoadParams,
) -> Result<SavedExample, ApiError> {
    app.example_load(&params.request_id, &params.example_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn example_save_inner(
    app: &Application,
    params: ExampleSaveParams,
) -> Result<SavedExample, ApiError> {
    let draft: domain::SavedExampleDraft = params.draft.into();
    app.example_save(draft)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

async fn example_delete_inner(
    app: &Application,
    params: ExampleDeleteParams,
) -> Result<SavedExampleListResponse, ApiError> {
    app.example_delete(&params.request_id, &params.example_id)
        .await
        .map(Into::into)
        .map_err(Into::into)
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let workspace_root = data_dir.join("workspace");
            let composed = compose_with_report(workspace_root).map_err(|error| {
                Box::new(std::io::Error::other(error.message)) as Box<dyn std::error::Error>
            })?;
            // Startup cleanup failures are surfaced to diagnostics/stderr and never abort startup.
            for error in &composed.startup_report.errors {
                eprintln!("apix startup cleanup: {error}");
            }
            let application = composed.application;
            app.manage(DesktopState {
                app: Arc::new(application),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            health_check,
            workspace_open,
            request_load,
            request_save,
            request_execute,
            request_cancel,
            history_list,
            execution_read_body,
            environment_list,
            environment_create,
            environment_update,
            environment_delete,
            environment_set_active,
            environment_set_secret,
            environment_clear_secret,
            auth_list,
            auth_create,
            auth_update,
            auth_delete,
            auth_set_secret,
            auth_clear_secret,
            collection_create,
            collection_update,
            collection_delete,
            folder_create,
            folder_update,
            folder_delete,
            tree_move,
            request_delete,
            example_list,
            example_load,
            example_save,
            example_delete
        ])
        .run(tauri::generate_context!())
        .expect("APIX desktop failed to start");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::sync::mpsc;

    use apix_core::contract::{
        BodyKind, DecimalU64, EnvironmentVariable as EnvironmentVariableDto,
        EnvironmentVariableKind as EnvironmentVariableKindDto, ExecutionId as ExecutionIdDto,
        KeyValue as KeyValueDto, RequestDraft as RequestDraftDto,
    };
    use apix_core::{contract, domain};
    use tempfile::TempDir;

    const ALL_COMMAND_CONSTANTS: [&str; 33] = [
        contract::HEALTH_CHECK_COMMAND,
        contract::WORKSPACE_OPEN_COMMAND,
        contract::REQUEST_LOAD_COMMAND,
        contract::REQUEST_SAVE_COMMAND,
        contract::REQUEST_EXECUTE_COMMAND,
        contract::REQUEST_CANCEL_COMMAND,
        contract::HISTORY_LIST_COMMAND,
        contract::EXECUTION_READ_BODY_COMMAND,
        contract::ENVIRONMENT_LIST_COMMAND,
        contract::ENVIRONMENT_CREATE_COMMAND,
        contract::ENVIRONMENT_UPDATE_COMMAND,
        contract::ENVIRONMENT_DELETE_COMMAND,
        contract::ENVIRONMENT_SET_ACTIVE_COMMAND,
        contract::ENVIRONMENT_SET_SECRET_COMMAND,
        contract::ENVIRONMENT_CLEAR_SECRET_COMMAND,
        contract::AUTH_LIST_COMMAND,
        contract::AUTH_CREATE_COMMAND,
        contract::AUTH_UPDATE_COMMAND,
        contract::AUTH_DELETE_COMMAND,
        contract::AUTH_SET_SECRET_COMMAND,
        contract::AUTH_CLEAR_SECRET_COMMAND,
        contract::COLLECTION_CREATE_COMMAND,
        contract::COLLECTION_UPDATE_COMMAND,
        contract::COLLECTION_DELETE_COMMAND,
        contract::FOLDER_CREATE_COMMAND,
        contract::FOLDER_UPDATE_COMMAND,
        contract::FOLDER_DELETE_COMMAND,
        contract::TREE_MOVE_COMMAND,
        contract::REQUEST_DELETE_COMMAND,
        contract::EXAMPLE_LIST_COMMAND,
        contract::EXAMPLE_LOAD_COMMAND,
        contract::EXAMPLE_SAVE_COMMAND,
        contract::EXAMPLE_DELETE_COMMAND,
    ];

    struct CollectSink {
        sender: mpsc::UnboundedSender<domain::ExecutionEvent>,
    }

    impl EventSink for CollectSink {
        fn emit(&self, event: domain::ExecutionEvent) {
            let _ = self.sender.send(event);
        }
    }

    fn draft(method: &str, url: &str) -> RequestDraftDto {
        RequestDraftDto {
            id: None,
            name: None,
            method: method.into(),
            url: url.into(),
            query: vec![],
            headers: vec![],
            body_kind: BodyKind::None,
            body: String::new(),
            form_fields: vec![],
            pre_request_script: None,
            post_response_script: None,
            timeout_ms: DecimalU64(5_000),
            base_revision: None,
            auth_ref: None,
            path_params: vec![],
            multipart_fields: vec![],
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
        }
    }

    fn temp_app() -> (TempDir, Application) {
        let temp = TempDir::new().unwrap();
        let app = apix_adapters::compose(temp.path().join("workspace")).unwrap();
        (temp, app)
    }

    #[test]
    fn command_names_match_generated_client_constants() {
        assert_eq!(
            apix_core::contract::HEALTH_CHECK_COMMAND,
            stringify!(health_check)
        );
        assert_eq!(
            apix_core::contract::WORKSPACE_OPEN_COMMAND,
            stringify!(workspace_open)
        );
        assert_eq!(
            apix_core::contract::REQUEST_LOAD_COMMAND,
            stringify!(request_load)
        );
        assert_eq!(
            apix_core::contract::REQUEST_SAVE_COMMAND,
            stringify!(request_save)
        );
        assert_eq!(
            apix_core::contract::REQUEST_EXECUTE_COMMAND,
            stringify!(request_execute)
        );
        assert_eq!(
            apix_core::contract::REQUEST_CANCEL_COMMAND,
            stringify!(request_cancel)
        );
        assert_eq!(
            apix_core::contract::HISTORY_LIST_COMMAND,
            stringify!(history_list)
        );
        assert_eq!(
            apix_core::contract::EXECUTION_READ_BODY_COMMAND,
            stringify!(execution_read_body)
        );
        assert_eq!(
            apix_core::contract::ENVIRONMENT_LIST_COMMAND,
            stringify!(environment_list)
        );
        assert_eq!(
            apix_core::contract::ENVIRONMENT_CREATE_COMMAND,
            stringify!(environment_create)
        );
        assert_eq!(
            apix_core::contract::ENVIRONMENT_UPDATE_COMMAND,
            stringify!(environment_update)
        );
        assert_eq!(
            apix_core::contract::ENVIRONMENT_DELETE_COMMAND,
            stringify!(environment_delete)
        );
        assert_eq!(
            apix_core::contract::ENVIRONMENT_SET_ACTIVE_COMMAND,
            stringify!(environment_set_active)
        );
        assert_eq!(
            apix_core::contract::ENVIRONMENT_SET_SECRET_COMMAND,
            stringify!(environment_set_secret)
        );
        assert_eq!(
            apix_core::contract::ENVIRONMENT_CLEAR_SECRET_COMMAND,
            stringify!(environment_clear_secret)
        );
        assert_eq!(
            apix_core::contract::AUTH_LIST_COMMAND,
            stringify!(auth_list)
        );
        assert_eq!(
            apix_core::contract::AUTH_CREATE_COMMAND,
            stringify!(auth_create)
        );
        assert_eq!(
            apix_core::contract::AUTH_UPDATE_COMMAND,
            stringify!(auth_update)
        );
        assert_eq!(
            apix_core::contract::AUTH_DELETE_COMMAND,
            stringify!(auth_delete)
        );
        assert_eq!(
            apix_core::contract::AUTH_SET_SECRET_COMMAND,
            stringify!(auth_set_secret)
        );
        assert_eq!(
            apix_core::contract::AUTH_CLEAR_SECRET_COMMAND,
            stringify!(auth_clear_secret)
        );
        assert_eq!(
            apix_core::contract::COLLECTION_CREATE_COMMAND,
            stringify!(collection_create)
        );
        assert_eq!(
            apix_core::contract::COLLECTION_UPDATE_COMMAND,
            stringify!(collection_update)
        );
        assert_eq!(
            apix_core::contract::COLLECTION_DELETE_COMMAND,
            stringify!(collection_delete)
        );
        assert_eq!(
            apix_core::contract::FOLDER_CREATE_COMMAND,
            stringify!(folder_create)
        );
        assert_eq!(
            apix_core::contract::FOLDER_UPDATE_COMMAND,
            stringify!(folder_update)
        );
        assert_eq!(
            apix_core::contract::FOLDER_DELETE_COMMAND,
            stringify!(folder_delete)
        );
        assert_eq!(
            apix_core::contract::TREE_MOVE_COMMAND,
            stringify!(tree_move)
        );
        assert_eq!(
            apix_core::contract::REQUEST_DELETE_COMMAND,
            stringify!(request_delete)
        );
        assert_eq!(
            apix_core::contract::EXAMPLE_LIST_COMMAND,
            stringify!(example_list)
        );
        assert_eq!(
            apix_core::contract::EXAMPLE_LOAD_COMMAND,
            stringify!(example_load)
        );
        assert_eq!(
            apix_core::contract::EXAMPLE_SAVE_COMMAND,
            stringify!(example_save)
        );
        assert_eq!(
            apix_core::contract::EXAMPLE_DELETE_COMMAND,
            stringify!(example_delete)
        );
        assert_eq!(ALL_COMMAND_CONSTANTS.len(), 33);
        assert_eq!(
            std::collections::BTreeSet::from(ALL_COMMAND_CONSTANTS).len(),
            33
        );
    }

    #[test]
    fn health_command_returns_kernel_response_with_valid_timestamp() {
        let response = health_check();
        assert_eq!(response.status, contract::HealthStatus::Ready);
        assert_eq!(response.contract_version, contract::IPC_CONTRACT_VERSION);
        let wire = serde_json::to_value(&response).unwrap();
        assert_eq!(wire["contractVersion"], "2");
        let timestamp = wire["timestamp"].as_str().unwrap();
        assert!(timestamp.ends_with('Z'));
        assert!(apix_core::domain::Timestamp::parse_rfc3339(timestamp).is_ok());
    }

    #[tokio::test]
    async fn workspace_open_contract_returns_seeded_collection_and_request() {
        let (_temp, app) = temp_app();
        let response = workspace_open_inner(&app).await.unwrap();
        let wire = serde_json::to_value(&response).unwrap();
        assert_eq!(wire["formatVersion"], 1);
        assert_eq!(wire["collections"][0]["id"], "col-default");
        assert_eq!(response.requests.len(), 1);
        assert!(response.requests[0].id.starts_with("req-"));
    }

    #[tokio::test]
    async fn request_load_and_save_commands_map_params_results_and_errors() {
        let (_temp, app) = temp_app();
        let response = workspace_open_inner(&app).await.unwrap();
        let first_id = response.requests[0].id.clone();
        let loaded = request_load_inner(
            &app,
            RequestLoadParams {
                request_id: first_id.clone(),
            },
        )
        .await
        .unwrap();
        assert_eq!(loaded.id, first_id);
        let wire = serde_json::to_value(&loaded).unwrap();
        assert_eq!(wire["formatVersion"], 1);
        assert_eq!(wire["timeoutMs"], "30000");
        assert!(wire["bodyKind"].is_string());

        let invalid_load = request_load_inner(
            &app,
            RequestLoadParams {
                request_id: "../escape".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(invalid_load.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(invalid_load.field_errors[0].field, "requestId");

        let missing_load = request_load_inner(
            &app,
            RequestLoadParams {
                request_id: "req-missing".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(missing_load.code, domain::error_codes::REQUEST_NOT_FOUND);

        let mut invalid_draft = draft("TRACE", "ftp://bad.test");
        invalid_draft.body_kind = BodyKind::Json;
        invalid_draft.body = "{bad".into();
        let invalid_save = request_save_inner(
            &app,
            RequestSaveParams {
                draft: invalid_draft,
                placement: None,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(invalid_save.code, domain::error_codes::INVALID_INPUT);
        assert!(invalid_save
            .field_errors
            .iter()
            .any(|issue| issue.field == "url"));
        assert!(invalid_save
            .field_errors
            .iter()
            .any(|issue| issue.field == "body"));

        let mut create = draft("POST", "http://127.0.0.1:8787/echo");
        create.body_kind = BodyKind::Json;
        create.body = "{\"a\":1}".into();
        create.headers = vec![KeyValueDto {
            key: "X-Dup".into(),
            value: "1".into(),
            enabled: true,
        }];
        let created = request_save_inner(
            &app,
            RequestSaveParams {
                draft: create.clone(),
                placement: None,
            },
        )
        .await
        .unwrap();
        assert!(created.id.starts_with("req-"));
        assert!(!created.revision.is_empty());

        let mut update = create.clone();
        update.id = Some(created.id.clone());
        update.base_revision = Some(created.revision.clone());
        update.url = "http://127.0.0.1:8787/echo?updated=1".into();
        let updated = request_save_inner(
            &app,
            RequestSaveParams {
                draft: update,
                placement: None,
            },
        )
        .await
        .unwrap();
        assert_ne!(updated.revision, created.revision);

        let mut stale = create;
        stale.id = Some(created.id.clone());
        stale.base_revision = Some(created.revision.clone());
        let conflict = request_save_inner(
            &app,
            RequestSaveParams {
                draft: stale,
                placement: None,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(conflict.code, domain::error_codes::SAVE_CONFLICT);
        assert_eq!(
            conflict
                .details
                .as_ref()
                .and_then(|details| details.get("currentRevision")),
            Some(&updated.revision)
        );
        assert!(conflict.field_errors.is_empty());
    }

    #[tokio::test]
    async fn request_execute_command_streams_domain_events_and_maps_validation_error() {
        let (addr, _handle) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
        let (_temp, app) = temp_app();
        let (sender, mut receiver) = mpsc::unbounded_channel();
        let sink: Arc<dyn EventSink> = Arc::new(CollectSink { sender });
        let response = request_execute_inner(
            &app,
            RequestExecuteParams {
                draft: draft("GET", &format!("http://{addr}/ok")),
            },
            Arc::clone(&sink),
        )
        .await
        .unwrap();
        assert!(response.execution_id.0.starts_with("exec-"));
        let terminal = loop {
            let event = tokio::time::timeout(Duration::from_secs(5), receiver.recv())
                .await
                .unwrap()
                .unwrap();
            if matches!(
                event.kind,
                domain::ExecutionEventKind::Completed { .. }
                    | domain::ExecutionEventKind::Failed { .. }
                    | domain::ExecutionEventKind::Cancelled { .. }
            ) {
                break event.kind;
            }
        };
        assert!(matches!(
            terminal,
            domain::ExecutionEventKind::Completed {
                status_code: 200,
                ..
            }
        ));
        // Contract DTO conversion of the same domain event keeps the single tag and string u64s.
        let dto: ExecutionEventDto = domain::ExecutionEvent {
            envelope: domain::EventEnvelope {
                execution_id: domain::ExecutionId(response.execution_id.0.clone()),
                sequence: 1,
                timestamp: domain::Timestamp::parse_rfc3339("2026-12-21T00:00:00Z").unwrap(),
            },
            kind: domain::ExecutionEventKind::Progress {
                received_bytes: 9_007_199_254_740_993,
            },
        }
        .into();
        let wire = serde_json::to_value(&dto).unwrap();
        assert_eq!(wire["type"], "progress");
        assert_eq!(wire["sequence"], "1");
        assert_eq!(wire["receivedBytes"], "9007199254740993");

        let error = request_execute_inner(
            &app,
            RequestExecuteParams {
                draft: draft("GET", "not-a-url"),
            },
            sink,
        )
        .await
        .unwrap_err();
        assert_eq!(error.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(error.field_errors[0].field, "url");
    }

    #[tokio::test]
    async fn cancel_history_and_read_body_commands_validate_parameters_and_errors() {
        let (_temp, app) = temp_app();
        let canceled = request_cancel_inner(
            &app,
            RequestCancelParams {
                execution_id: ExecutionIdDto("exec-unknown".into()),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(canceled.code, domain::error_codes::EXECUTION_NOT_FOUND);

        let invalid_cancel = request_cancel_inner(
            &app,
            RequestCancelParams {
                execution_id: ExecutionIdDto("../bad".into()),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(invalid_cancel.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(invalid_cancel.field_errors[0].field, "executionId");

        let empty_history = history_list_inner(
            &app,
            HistoryListParams {
                cursor: None,
                limit: Some(20),
            },
        )
        .await
        .unwrap();
        assert!(empty_history.items.is_empty());
        assert!(empty_history.next_cursor.is_none());

        let bad_limit = history_list_inner(
            &app,
            HistoryListParams {
                cursor: None,
                limit: Some(0),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(bad_limit.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(bad_limit.field_errors[0].field, "limit");

        let bad_cursor = history_list_inner(
            &app,
            HistoryListParams {
                cursor: Some("bad".into()),
                limit: Some(1),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(bad_cursor.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(bad_cursor.field_errors[0].field, "cursor");

        let unknown_body = execution_read_body_inner(
            &app,
            ReadBodyParams {
                execution_id: ExecutionIdDto("exec-unknown".into()),
                offset: DecimalU64(0),
                length: DecimalU64(16),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(unknown_body.code, domain::error_codes::EXECUTION_NOT_FOUND);

        let bad_length = execution_read_body_inner(
            &app,
            ReadBodyParams {
                execution_id: ExecutionIdDto("exec-unknown".into()),
                offset: DecimalU64(0),
                length: DecimalU64(contract::BODY_PAGE_MAX_BYTES + 1),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(bad_length.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(bad_length.field_errors[0].field, "length");

        let bad_offset = execution_read_body_inner(
            &app,
            ReadBodyParams {
                execution_id: ExecutionIdDto("exec-unknown".into()),
                offset: DecimalU64(u64::MAX),
                length: DecimalU64(0),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(bad_offset.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(bad_offset.field_errors[0].field, "length");
    }

    #[tokio::test]
    async fn environment_commands_map_params_results_conflicts_and_errors() {
        let (_temp, app) = temp_app();
        let opened = workspace_open_inner(&app).await.unwrap();
        assert_eq!(opened.requests.len(), 1);
        let list = environment_list_inner(&app).await.unwrap();
        assert_eq!(list.environments.len(), 1);
        assert_eq!(list.active_environment_id.as_deref(), Some("env-default"));
        assert_eq!(list.environments[0].name, "Default");

        let invalid_create =
            environment_create_inner(&app, EnvironmentCreateParams { name: "  ".into() })
                .await
                .unwrap_err();
        assert_eq!(invalid_create.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(invalid_create.field_errors[0].field, "name");

        let created = environment_create_inner(
            &app,
            EnvironmentCreateParams {
                name: "Staging".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(created.environments.len(), 2);
        let staging = created
            .environments
            .iter()
            .find(|env| env.name == "Staging")
            .unwrap()
            .clone();
        assert!(staging.id.starts_with("env-"));
        assert_eq!(
            created.active_environment_id.as_deref(),
            Some(staging.id.as_str())
        );

        let updated = environment_update_inner(
            &app,
            EnvironmentUpdateParams {
                environment_id: staging.id.clone(),
                name: "Staging EU".into(),
                variables: vec![EnvironmentVariableDto {
                    key: "region".into(),
                    enabled: true,
                    value_kind: EnvironmentVariableKindDto::Plain,
                    value: Some("eu-west".into()),
                    secret_ref: None,
                    secret_configured: false,
                }],
                base_revision: Some(staging.revision.clone()),
            },
        )
        .await
        .unwrap();
        let updated_env = updated
            .environments
            .iter()
            .find(|env| env.id == staging.id)
            .unwrap();
        assert_eq!(updated_env.name, "Staging EU");
        assert_ne!(updated_env.revision, staging.revision);
        assert_eq!(updated_env.variables[0].value.as_deref(), Some("eu-west"));

        let conflict = environment_update_inner(
            &app,
            EnvironmentUpdateParams {
                environment_id: staging.id.clone(),
                name: "Stale".into(),
                variables: vec![],
                base_revision: Some(staging.revision.clone()),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(conflict.code, domain::error_codes::SAVE_CONFLICT);
        assert_eq!(
            conflict
                .details
                .as_ref()
                .and_then(|details| details.get("currentRevision")),
            Some(&updated_env.revision)
        );

        let active = environment_set_active_inner(
            &app,
            EnvironmentSetActiveParams {
                environment_id: "env-default".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(active.active_environment_id.as_deref(), Some("env-default"));

        let not_found = environment_delete_inner(
            &app,
            EnvironmentDeleteParams {
                environment_id: "env-missing".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(not_found.code, domain::error_codes::ENVIRONMENT_NOT_FOUND);

        let bad_id = environment_set_active_inner(
            &app,
            EnvironmentSetActiveParams {
                environment_id: "../escape".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(bad_id.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(bad_id.field_errors[0].field, "environmentId");

        let deleted = environment_delete_inner(
            &app,
            EnvironmentDeleteParams {
                environment_id: staging.id.clone(),
            },
        )
        .await
        .unwrap();
        assert_eq!(deleted.environments.len(), 1);
        assert_eq!(
            deleted.active_environment_id.as_deref(),
            Some("env-default")
        );
    }

    #[tokio::test]
    async fn execute_and_save_reject_unresolved_variables_without_sending() {
        let (_temp, app) = temp_app();
        workspace_open_inner(&app).await.unwrap();
        let mut bad = draft("GET", "http://127.0.0.1:8787/{{missing}}");
        let save_error = request_save_inner(
            &app,
            RequestSaveParams {
                draft: bad.clone(),
                placement: None,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(save_error.code, domain::error_codes::VARIABLE_UNRESOLVED);
        assert!(!save_error.retryable);
        assert_eq!(save_error.field_errors[0].field, "url");
        assert!(save_error.field_errors[0].message.contains("missing"));

        let sink: Arc<dyn EventSink> = Arc::new(CollectSink {
            sender: mpsc::unbounded_channel().0,
        });
        let exec_error =
            request_execute_inner(&app, RequestExecuteParams { draft: bad.clone() }, sink)
                .await
                .unwrap_err();
        assert_eq!(exec_error.code, domain::error_codes::VARIABLE_UNRESOLVED);

        let list = environment_list_inner(&app).await.unwrap();
        let env = &list.environments[0];
        environment_update_inner(
            &app,
            EnvironmentUpdateParams {
                environment_id: env.id.clone(),
                name: env.name.clone(),
                variables: vec![EnvironmentVariableDto {
                    key: "missing".into(),
                    enabled: true,
                    value_kind: EnvironmentVariableKindDto::Plain,
                    value: Some("127.0.0.1".into()),
                    secret_ref: None,
                    secret_configured: false,
                }],
                base_revision: Some(env.revision.clone()),
            },
        )
        .await
        .unwrap();
        bad.url = "http://{{missing}}/ok".into();
        let saved = request_save_inner(
            &app,
            RequestSaveParams {
                draft: bad,
                placement: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(saved.url, "http://{{missing}}/ok");
    }

    #[tokio::test]
    async fn auth_commands_map_params_results_conflicts_and_errors() {
        use apix_core::domain::KeychainPort as _;

        let temp = TempDir::new().unwrap();
        let keychain = Arc::new(apix_adapters::keychain::MemoryKeychain::new());
        let app =
            apix_adapters::compose_with_keychain(temp.path().join("workspace"), keychain.clone())
                .unwrap();
        workspace_open_inner(&app).await.unwrap();

        assert!(auth_list_inner(&app).await.unwrap().auth_configs.is_empty());

        let invalid_create = auth_create_inner(
            &app,
            AuthCreateParams {
                name: " ".into(),
                auth_type: contract::AuthType::Bearer,
                username: None,
                api_key_name: None,
                api_key_location: None,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(invalid_create.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(invalid_create.field_errors[0].field, "name");

        let created = auth_create_inner(
            &app,
            AuthCreateParams {
                name: "Bearer".into(),
                auth_type: contract::AuthType::Bearer,
                username: None,
                api_key_name: None,
                api_key_location: None,
            },
        )
        .await
        .unwrap();
        let bearer = created.auth_configs[0].clone();
        assert_eq!(bearer.name, "Bearer");
        assert_eq!(bearer.auth_type, contract::AuthType::Bearer);
        assert!(!bearer.secret_configured);
        let wire = serde_json::to_value(&created).unwrap();
        assert_eq!(wire["authConfigs"][0]["type"], "bearer");
        assert_eq!(
            wire["authConfigs"][0]["tokenSecretRef"],
            format!("keychain://apix-rust/auth/{}/token", bearer.id)
        );

        let basic = auth_create_inner(
            &app,
            AuthCreateParams {
                name: "Basic".into(),
                auth_type: contract::AuthType::Basic,
                username: Some("alice".into()),
                api_key_name: None,
                api_key_location: None,
            },
        )
        .await
        .unwrap()
        .auth_configs
        .into_iter()
        .find(|config| config.name == "Basic")
        .unwrap();

        let api_key = auth_create_inner(
            &app,
            AuthCreateParams {
                name: "API Key".into(),
                auth_type: contract::AuthType::ApiKey,
                username: None,
                api_key_name: Some("api_key".into()),
                api_key_location: Some(contract::ApiKeyLocation::Query),
            },
        )
        .await
        .unwrap()
        .auth_configs
        .into_iter()
        .find(|config| config.name == "API Key")
        .unwrap();
        assert_eq!(api_key.api_key_name.as_deref(), Some("api_key"));
        assert_eq!(
            api_key.api_key_location,
            Some(contract::ApiKeyLocation::Query)
        );

        let conflict = auth_update_inner(
            &app,
            AuthUpdateParams {
                auth_id: bearer.id.clone(),
                name: "Stale".into(),
                auth_type: contract::AuthType::Bearer,
                username: None,
                api_key_name: None,
                api_key_location: None,
                base_revision: Some("rev-stale".into()),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(conflict.code, domain::error_codes::SAVE_CONFLICT);
        assert_eq!(
            conflict
                .details
                .as_ref()
                .and_then(|details| details.get("currentRevision")),
            Some(&bearer.revision)
        );

        let renamed = auth_update_inner(
            &app,
            AuthUpdateParams {
                auth_id: bearer.id.clone(),
                name: "Renamed".into(),
                auth_type: contract::AuthType::Bearer,
                username: None,
                api_key_name: None,
                api_key_location: None,
                base_revision: Some(bearer.revision.clone()),
            },
        )
        .await
        .unwrap();
        let renamed_bearer = renamed
            .auth_configs
            .iter()
            .find(|config| config.id == bearer.id)
            .unwrap()
            .clone();
        assert_eq!(renamed_bearer.name, "Renamed");

        let type_change = auth_update_inner(
            &app,
            AuthUpdateParams {
                auth_id: bearer.id.clone(),
                name: "Renamed".into(),
                auth_type: contract::AuthType::Basic,
                username: Some("alice".into()),
                api_key_name: None,
                api_key_location: None,
                base_revision: Some(renamed_bearer.revision.clone()),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(type_change.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(type_change.field_errors[0].field, "type");

        let bad_secret = auth_set_secret_inner(
            &app,
            AuthSetSecretParams {
                auth_id: bearer.id.clone(),
                value: "line\nbreak".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(bad_secret.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(bad_secret.field_errors[0].field, "value");

        let synthetic_secret = "synthetic-tauri-secret-value";
        let after_set = auth_set_secret_inner(
            &app,
            AuthSetSecretParams {
                auth_id: bearer.id.clone(),
                value: synthetic_secret.into(),
            },
        )
        .await
        .unwrap();
        let set_wire = serde_json::to_value(&after_set).unwrap();
        assert_eq!(set_wire["authConfigs"][0]["secretConfigured"], true);
        assert!(!set_wire.to_string().contains(synthetic_secret));
        assert!(!format!("{after_set:?}").contains(synthetic_secret));
        assert_eq!(
            keychain
                .get_secret(&format!("auth/{}/token", bearer.id))
                .unwrap(),
            synthetic_secret
        );

        let after_clear = auth_clear_secret_inner(
            &app,
            AuthClearSecretParams {
                auth_id: bearer.id.clone(),
            },
        )
        .await
        .unwrap();
        assert!(after_clear
            .auth_configs
            .iter()
            .all(|config| !config.secret_configured));
        auth_clear_secret_inner(
            &app,
            AuthClearSecretParams {
                auth_id: bearer.id.clone(),
            },
        )
        .await
        .unwrap();

        keychain.set_unavailable(true);
        let unavailable = auth_set_secret_inner(
            &app,
            AuthSetSecretParams {
                auth_id: basic.id.clone(),
                value: "synthetic-unavailable-value".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(unavailable.code, domain::error_codes::KEYCHAIN_UNAVAILABLE);
        assert!(!unavailable.retryable);
        keychain.set_unavailable(false);

        // Request DTO authRef maps through save/execute validation and execution errors.
        let mut conflicting = draft("GET", "http://127.0.0.1:8787/echo");
        conflicting.auth_ref = Some(bearer.id.clone());
        conflicting.headers = vec![KeyValueDto {
            key: "Authorization".into(),
            value: "Bearer manual".into(),
            enabled: true,
        }];
        let save_conflict = request_save_inner(
            &app,
            RequestSaveParams {
                draft: conflicting,
                placement: None,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(save_conflict.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(save_conflict.field_errors[0].field, "headers[0].value");

        let mut dangling = draft("GET", "http://127.0.0.1:8787/echo");
        dangling.auth_ref = Some("auth-ffffffffffffffffffffffffffffffff".into());
        let dangling_error = request_save_inner(
            &app,
            RequestSaveParams {
                draft: dangling.clone(),
                placement: None,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(dangling_error.code, domain::error_codes::AUTH_NOT_FOUND);

        let sink: Arc<dyn EventSink> = Arc::new(CollectSink {
            sender: mpsc::unbounded_channel().0,
        });
        let execute_error =
            request_execute_inner(&app, RequestExecuteParams { draft: dangling }, sink)
                .await
                .unwrap_err();
        assert_eq!(execute_error.code, domain::error_codes::AUTH_NOT_FOUND);

        let mut no_secret = draft("GET", "http://127.0.0.1:8787/echo");
        no_secret.auth_ref = Some(bearer.id.clone());
        let sink: Arc<dyn EventSink> = Arc::new(CollectSink {
            sender: mpsc::unbounded_channel().0,
        });
        let missing_secret =
            request_execute_inner(&app, RequestExecuteParams { draft: no_secret }, sink)
                .await
                .unwrap_err();
        assert_eq!(missing_secret.code, domain::error_codes::SECRET_NOT_FOUND);

        let deleted = auth_delete_inner(
            &app,
            AuthDeleteParams {
                auth_id: basic.id.clone(),
            },
        )
        .await
        .unwrap();
        assert_eq!(deleted.auth_configs.len(), 2);
        let missing_delete = auth_delete_inner(
            &app,
            AuthDeleteParams {
                auth_id: basic.id.clone(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(missing_delete.code, domain::error_codes::AUTH_NOT_FOUND);
        let bad_delete = auth_delete_inner(
            &app,
            AuthDeleteParams {
                auth_id: "../escape".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(bad_delete.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(bad_delete.field_errors[0].field, "authId");
    }

    #[tokio::test]
    async fn environment_secret_commands_map_params_statuses_and_errors() {
        use apix_core::domain::KeychainPort as _;

        let temp = TempDir::new().unwrap();
        let keychain = Arc::new(apix_adapters::keychain::MemoryKeychain::new());
        let app =
            apix_adapters::compose_with_keychain(temp.path().join("workspace"), keychain.clone())
                .unwrap();
        workspace_open_inner(&app).await.unwrap();
        let list = environment_list_inner(&app).await.unwrap();
        let env = list.environments[0].clone();

        let saved = environment_update_inner(
            &app,
            EnvironmentUpdateParams {
                environment_id: env.id.clone(),
                name: env.name.clone(),
                variables: vec![
                    EnvironmentVariableDto {
                        key: "api_token".into(),
                        enabled: true,
                        value_kind: EnvironmentVariableKindDto::Secret,
                        value: None,
                        secret_ref: None,
                        secret_configured: false,
                    },
                    EnvironmentVariableDto {
                        key: "host".into(),
                        enabled: true,
                        value_kind: EnvironmentVariableKindDto::Plain,
                        value: Some("127.0.0.1".into()),
                        secret_ref: None,
                        secret_configured: false,
                    },
                ],
                base_revision: Some(env.revision.clone()),
            },
        )
        .await
        .unwrap();
        let wire = serde_json::to_value(&saved).unwrap();
        assert_eq!(
            wire["environments"][0]["variables"][0]["valueKind"],
            "secret"
        );
        assert_eq!(
            wire["environments"][0]["variables"][0]["value"],
            serde_json::Value::Null
        );
        assert_eq!(
            wire["environments"][0]["variables"][0]["secretConfigured"],
            false
        );
        assert_eq!(
            wire["environments"][0]["variables"][0]["secretRef"],
            format!("keychain://apix-rust/env/{}/api_token", env.id)
        );
        let revision = saved.environments[0].revision.clone();

        // Caller-supplied secretRef / plaintext rejected by the command mapping.
        for (bad_variable, expected_field) in [
            (
                EnvironmentVariableDto {
                    key: "x".into(),
                    enabled: true,
                    value_kind: EnvironmentVariableKindDto::Secret,
                    value: None,
                    secret_ref: Some(format!("keychain://apix-rust/env/{}/x", env.id)),
                    secret_configured: false,
                },
                "variables[0].secretRef",
            ),
            (
                EnvironmentVariableDto {
                    key: "x".into(),
                    enabled: true,
                    value_kind: EnvironmentVariableKindDto::Secret,
                    value: Some("plaintext".into()),
                    secret_ref: None,
                    secret_configured: false,
                },
                "variables[0].value",
            ),
        ] {
            let error = environment_update_inner(
                &app,
                EnvironmentUpdateParams {
                    environment_id: env.id.clone(),
                    name: env.name.clone(),
                    variables: vec![bad_variable],
                    base_revision: Some(revision.clone()),
                },
            )
            .await
            .unwrap_err();
            assert_eq!(error.code, domain::error_codes::INVALID_INPUT);
            assert_eq!(error.field_errors[0].field, expected_field);
        }

        let bad_value = environment_set_secret_inner(
            &app,
            EnvironmentSetSecretParams {
                environment_id: env.id.clone(),
                key: "api_token".into(),
                value: "line\nbreak".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(bad_value.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(bad_value.field_errors[0].field, "value");
        let bad_key = environment_set_secret_inner(
            &app,
            EnvironmentSetSecretParams {
                environment_id: env.id.clone(),
                key: "host".into(),
                value: "synthetic-value".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(bad_key.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(bad_key.field_errors[0].field, "key");
        let missing_env = environment_set_secret_inner(
            &app,
            EnvironmentSetSecretParams {
                environment_id: "env-missing".into(),
                key: "api_token".into(),
                value: "synthetic-value".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(missing_env.code, domain::error_codes::ENVIRONMENT_NOT_FOUND);

        let synthetic_secret = "synthetic-tauri-env-secret-value";
        let configured = environment_set_secret_inner(
            &app,
            EnvironmentSetSecretParams {
                environment_id: env.id.clone(),
                key: "api_token".into(),
                value: synthetic_secret.into(),
            },
        )
        .await
        .unwrap();
        let configured_wire = serde_json::to_value(&configured).unwrap();
        assert_eq!(
            configured_wire["environments"][0]["variables"][0]["secretConfigured"],
            true
        );
        assert!(!configured_wire.to_string().contains(synthetic_secret));
        assert!(!format!("{configured:?}").contains(synthetic_secret));
        let account = format!("env/{}/api_token", env.id);
        assert_eq!(keychain.get_secret(&account).unwrap(), synthetic_secret);

        let cleared = environment_clear_secret_inner(
            &app,
            EnvironmentClearSecretParams {
                environment_id: env.id.clone(),
                key: "api_token".into(),
            },
        )
        .await
        .unwrap();
        assert_eq!(
            serde_json::to_value(&cleared).unwrap()["environments"][0]["variables"][0]
                ["secretConfigured"],
            false
        );
        environment_clear_secret_inner(
            &app,
            EnvironmentClearSecretParams {
                environment_id: env.id.clone(),
                key: "api_token".into(),
            },
        )
        .await
        .unwrap();

        keychain.set_unavailable(true);
        let unavailable = environment_set_secret_inner(
            &app,
            EnvironmentSetSecretParams {
                environment_id: env.id.clone(),
                key: "api_token".into(),
                value: "synthetic-unavailable".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(unavailable.code, domain::error_codes::KEYCHAIN_UNAVAILABLE);
        assert!(!unavailable.retryable);
        keychain.set_unavailable(false);

        environment_set_secret_inner(
            &app,
            EnvironmentSetSecretParams {
                environment_id: env.id.clone(),
                key: "api_token".into(),
                value: synthetic_secret.into(),
            },
        )
        .await
        .unwrap();
        assert!(keychain.contains(&account));
        let deleted = environment_delete_inner(
            &app,
            EnvironmentDeleteParams {
                environment_id: env.id.clone(),
            },
        )
        .await
        .unwrap();
        assert!(deleted.environments.is_empty());
        assert!(!keychain.contains(&account));
    }

    #[tokio::test]
    async fn collection_folder_tree_and_request_delete_commands_map_params_results_and_errors() {
        let (_temp, app) = temp_app();
        let initial = workspace_open_inner(&app).await.unwrap();
        assert_eq!(initial.collections[0].id, "col-default");
        assert_eq!(initial.collections[0].revision, None);
        assert!(matches!(
            initial.collections[0].nodes[0],
            contract::CollectionNode::Request { .. }
        ));

        let created = collection_create_inner(
            &app,
            contract::CollectionCreateParams {
                name: "  Work  ".into(),
            },
        )
        .await
        .unwrap();
        let work = created
            .collections
            .iter()
            .find(|collection| collection.name == "Work")
            .unwrap()
            .clone();
        assert!(work.id.starts_with("col-") && work.id.len() == 36);
        assert!(work.revision.is_some());
        assert!(work.nodes.is_empty());
        assert!(work.request_ids.is_empty());

        let renamed = collection_update_inner(
            &app,
            contract::CollectionUpdateParams {
                collection_id: work.id.clone(),
                name: "Work Two".into(),
                base_revision: work.revision.clone(),
            },
        )
        .await
        .unwrap();
        let work = renamed
            .collections
            .iter()
            .find(|collection| collection.id == work.id)
            .unwrap()
            .clone();
        assert_eq!(work.name, "Work Two");
        let conflict = collection_update_inner(
            &app,
            contract::CollectionUpdateParams {
                collection_id: work.id.clone(),
                name: "Stale".into(),
                base_revision: None,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(conflict.code, domain::error_codes::SAVE_CONFLICT);
        assert_eq!(
            conflict
                .details
                .as_ref()
                .and_then(|details| details.get("currentRevision"))
                .map(String::as_str),
            work.revision.as_deref()
        );

        let missing_collection = folder_create_inner(
            &app,
            contract::FolderCreateParams {
                collection_id: "col-ffffffffffffffffffffffffffffffff".into(),
                parent_folder_id: None,
                name: "X".into(),
                base_revision: None,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(
            missing_collection.code,
            domain::error_codes::COLLECTION_NOT_FOUND
        );

        let with_auth = folder_create_inner(
            &app,
            contract::FolderCreateParams {
                collection_id: work.id.clone(),
                parent_folder_id: None,
                name: "Auth".into(),
                base_revision: work.revision.clone(),
            },
        )
        .await
        .unwrap();
        let work_now = with_auth
            .collections
            .iter()
            .find(|collection| collection.id == work.id)
            .unwrap()
            .clone();
        let auth_id = match &work_now.nodes[0] {
            contract::CollectionNode::Folder { id, .. } => id.clone(),
            _ => panic!("expected folder"),
        };
        assert!(auth_id.starts_with("fld-") && auth_id.len() == 36);
        let with_child = folder_create_inner(
            &app,
            contract::FolderCreateParams {
                collection_id: work.id.clone(),
                parent_folder_id: Some(auth_id.clone()),
                name: "Login".into(),
                base_revision: work_now.revision.clone(),
            },
        )
        .await
        .unwrap();
        let work_now = with_child
            .collections
            .iter()
            .find(|collection| collection.id == work.id)
            .unwrap()
            .clone();
        let login_id = match &work_now.nodes[0] {
            contract::CollectionNode::Folder { children, .. } => match &children[0] {
                contract::CollectionNode::Folder { id, .. } => id.clone(),
                _ => panic!("expected nested folder"),
            },
            _ => panic!("expected folder"),
        };
        let updated_folder = folder_update_inner(
            &app,
            contract::FolderUpdateParams {
                collection_id: work.id.clone(),
                folder_id: login_id.clone(),
                name: "Sign in".into(),
                base_revision: work_now.revision.clone(),
            },
        )
        .await
        .unwrap();
        let work_now = updated_folder
            .collections
            .iter()
            .find(|collection| collection.id == work.id)
            .unwrap()
            .clone();

        let mut placed_draft = draft("POST", "http://127.0.0.1:8787/login");
        placed_draft.name = Some("Login request".into());
        let saved = request_save_inner(
            &app,
            contract::RequestSaveParams {
                draft: placed_draft,
                placement: Some(contract::RequestPlacement {
                    collection_id: work.id.clone(),
                    parent_folder_id: Some(login_id.clone()),
                    index: None,
                    base_revision: work_now.revision.clone(),
                }),
            },
        )
        .await
        .unwrap();
        assert_eq!(saved.name.as_deref(), Some("Login request"));
        let opened = workspace_open_inner(&app).await.unwrap();
        let summary = opened
            .requests
            .iter()
            .find(|summary| summary.id == saved.id)
            .unwrap();
        assert_eq!(summary.name.as_deref(), Some("Login request"));
        let work_now = opened
            .collections
            .iter()
            .find(|collection| collection.id == work.id)
            .unwrap()
            .clone();
        assert!(work_now.request_ids.contains(&saved.id));

        let non_empty_folder = folder_delete_inner(
            &app,
            contract::FolderDeleteParams {
                collection_id: work.id.clone(),
                folder_id: auth_id.clone(),
                base_revision: work_now.revision.clone(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(non_empty_folder.code, domain::error_codes::INVALID_INPUT);
        assert_eq!(non_empty_folder.field_errors[0].field, "folderId");

        let moved = tree_move_inner(
            &app,
            contract::TreeMoveParams {
                collection_id: work.id.clone(),
                node_kind: contract::TreeNodeKind::Request,
                node_id: saved.id.clone(),
                target_parent_folder_id: None,
                target_index: 0,
                base_revision: work_now.revision.clone(),
            },
        )
        .await
        .unwrap();
        let work_now = moved
            .collections
            .iter()
            .find(|collection| collection.id == work.id)
            .unwrap()
            .clone();
        assert!(matches!(
            work_now.nodes[0],
            contract::CollectionNode::Request { .. }
        ));
        let missing_folder = tree_move_inner(
            &app,
            contract::TreeMoveParams {
                collection_id: work.id.clone(),
                node_kind: contract::TreeNodeKind::Folder,
                node_id: auth_id.clone(),
                target_parent_folder_id: Some("fld-ffffffffffffffffffffffffffffffff".into()),
                target_index: 0,
                base_revision: work_now.revision.clone(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(missing_folder.code, domain::error_codes::FOLDER_NOT_FOUND);
        let bad_index = tree_move_inner(
            &app,
            contract::TreeMoveParams {
                collection_id: work.id.clone(),
                node_kind: contract::TreeNodeKind::Request,
                node_id: saved.id.clone(),
                target_parent_folder_id: None,
                target_index: 99,
                base_revision: work_now.revision.clone(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(bad_index.code, domain::error_codes::INVALID_INPUT);

        let deleted_request = request_delete_inner(
            &app,
            contract::RequestDeleteParams {
                request_id: saved.id.clone(),
            },
        )
        .await
        .unwrap();
        assert!(deleted_request
            .requests
            .iter()
            .all(|summary| summary.id != saved.id));
        let missing_request = request_delete_inner(
            &app,
            contract::RequestDeleteParams {
                request_id: saved.id.clone(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(missing_request.code, domain::error_codes::REQUEST_NOT_FOUND);

        let work_now = workspace_open_inner(&app)
            .await
            .unwrap()
            .collections
            .into_iter()
            .find(|collection| collection.id == work.id)
            .unwrap();
        let empty_folder = folder_delete_inner(
            &app,
            contract::FolderDeleteParams {
                collection_id: work.id.clone(),
                folder_id: login_id.clone(),
                base_revision: work_now.revision.clone(),
            },
        )
        .await
        .unwrap();
        let work_now = empty_folder
            .collections
            .iter()
            .find(|collection| collection.id == work.id)
            .unwrap()
            .clone();
        let removed_auth = folder_delete_inner(
            &app,
            contract::FolderDeleteParams {
                collection_id: work.id.clone(),
                folder_id: auth_id.clone(),
                base_revision: work_now.revision.clone(),
            },
        )
        .await
        .unwrap();
        let work_now = removed_auth
            .collections
            .iter()
            .find(|collection| collection.id == work.id)
            .unwrap()
            .clone();
        assert!(work_now.nodes.is_empty());
        let deleted_collection = collection_delete_inner(
            &app,
            contract::CollectionDeleteParams {
                collection_id: work.id.clone(),
            },
        )
        .await
        .unwrap();
        assert!(deleted_collection
            .collections
            .iter()
            .all(|collection| collection.id != work.id));
        let _ = work_now;
    }

    #[tokio::test]
    async fn example_commands_map_params_results_conflicts_and_errors() {
        let (_temp, app) = temp_app();
        let initial = workspace_open_inner(&app).await.unwrap();
        let request_id = initial.requests[0].id.clone();
        let make_draft = |name: &str| contract::SavedExampleDraft {
            id: None,
            request_id: request_id.clone(),
            name: name.into(),
            request: contract::SavedExampleRequest {
                method: "post".into(),
                url: "http://127.0.0.1:8787/login".into(),
                query: vec![],
                headers: vec![KeyValueDto {
                    key: "Accept".into(),
                    value: "application/json".into(),
                    enabled: true,
                }],
                body_kind: BodyKind::Json,
                body: "{\"user\":\"demo\"}".into(),
                form_fields: vec![],
                pre_request_script: None,
                post_response_script: None,
                timeout_ms: DecimalU64(5_000),
                auth_ref: None,
                path_params: vec![],
                multipart_fields: vec![],
                body_file_name: None,
                graphql_variables: String::new(),
                graphql_operation_name: None,
            },
            response: Some(contract::SavedExampleResponse {
                status: 200,
                headers: vec![
                    contract::SavedResponseHeader {
                        key: "Content-Type".into(),
                        value: "application/json".into(),
                    },
                    contract::SavedResponseHeader {
                        key: "Set-Cookie".into(),
                        value: "session=secret".into(),
                    },
                ],
                body: "{\"ok\":true}".into(),
                body_truncated: false,
                body_invalid_utf8: false,
                body_bytes: DecimalU64(42),
                duration_ms: Some(DecimalU64(8)),
            }),
            base_revision: None,
        };

        let saved = example_save_inner(
            &app,
            contract::ExampleSaveParams {
                draft: make_draft("Login success"),
            },
        )
        .await
        .unwrap();
        assert_eq!(saved.format_version, 1);
        assert_eq!(saved.id.len(), 35);
        assert!(saved.id.starts_with("ex-"));
        assert_eq!(saved.order, 1);
        assert_eq!(saved.request.method, "POST");
        assert_eq!(saved.name, "Login success");
        assert_eq!(
            saved.response.as_ref().unwrap().headers[1].value,
            "[REDACTED]"
        );
        let wire = serde_json::to_value(&saved).unwrap();
        assert_eq!(wire["request"]["timeoutMs"], "5000");
        assert_eq!(wire["response"]["bodyBytes"], "42");
        assert_eq!(wire["response"]["durationMs"], "8");
        assert_eq!(wire["requestId"], request_id);

        let list = example_list_inner(
            &app,
            contract::ExampleListParams {
                request_id: request_id.clone(),
            },
        )
        .await
        .unwrap();
        assert_eq!(list.request_id, request_id);
        assert_eq!(list.examples.len(), 1);
        assert_eq!(list.examples[0].id, saved.id);
        assert_eq!(list.examples[0].response_status, Some(200));
        assert_eq!(list.examples[0].order, 1);

        let loaded = example_load_inner(
            &app,
            contract::ExampleLoadParams {
                request_id: request_id.clone(),
                example_id: saved.id.clone(),
            },
        )
        .await
        .unwrap();
        assert_eq!(loaded, saved);

        let mut stale = make_draft("Stale");
        stale.id = Some(saved.id.clone());
        stale.request = saved.request.clone();
        let conflict = example_save_inner(&app, contract::ExampleSaveParams { draft: stale })
            .await
            .unwrap_err();
        assert_eq!(conflict.code, domain::error_codes::SAVE_CONFLICT);
        assert_eq!(
            conflict
                .details
                .as_ref()
                .and_then(|details| details.get("currentRevision"))
                .map(String::as_str),
            Some(saved.revision.as_str())
        );

        let renamed = example_save_inner(
            &app,
            contract::ExampleSaveParams {
                draft: contract::SavedExampleDraft {
                    id: Some(saved.id.clone()),
                    request_id: request_id.clone(),
                    name: "Renamed".into(),
                    request: saved.request.clone(),
                    response: None,
                    base_revision: Some(saved.revision.clone()),
                },
            },
        )
        .await
        .unwrap();
        assert_eq!(renamed.id, saved.id);
        assert_eq!(renamed.order, 1);
        assert_eq!(renamed.name, "Renamed");
        assert_ne!(renamed.revision, saved.revision);
        assert!(renamed.response.is_none());

        let missing = example_load_inner(
            &app,
            contract::ExampleLoadParams {
                request_id: request_id.clone(),
                example_id: "ex-ffffffffffffffffffffffffffffffff".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(missing.code, domain::error_codes::EXAMPLE_NOT_FOUND);
        assert_eq!(missing.message, "Saved example was not found");
        assert!(!missing.retryable);

        let bad_request = example_list_inner(
            &app,
            contract::ExampleListParams {
                request_id: "bad/id".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(bad_request.code, domain::error_codes::INVALID_INPUT);
        let bad_example = example_load_inner(
            &app,
            contract::ExampleLoadParams {
                request_id: request_id.clone(),
                example_id: "bad".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(bad_example.code, domain::error_codes::INVALID_INPUT);
        let missing_request = example_list_inner(
            &app,
            contract::ExampleListParams {
                request_id: "req-ffffffffffffffffffffffffffffffff".into(),
            },
        )
        .await
        .unwrap_err();
        assert_eq!(missing_request.code, domain::error_codes::REQUEST_NOT_FOUND);

        let after_delete = example_delete_inner(
            &app,
            contract::ExampleDeleteParams {
                request_id: request_id.clone(),
                example_id: renamed.id,
            },
        )
        .await
        .unwrap();
        assert!(after_delete.examples.is_empty());
        let after_delete = example_delete_inner(
            &app,
            contract::ExampleDeleteParams {
                request_id: request_id.clone(),
                example_id: saved.id,
            },
        )
        .await
        .unwrap_err();
        assert_eq!(after_delete.code, domain::error_codes::EXAMPLE_NOT_FOUND);
    }

    #[test]
    fn build_manifest_and_permission_files_list_all_commands() {
        let build_manifest = include_str!("../build.rs");
        let workspace_permissions = include_str!("../permissions/workspace.toml");
        let health_permissions = include_str!("../permissions/health.toml");
        for command in ALL_COMMAND_CONSTANTS {
            assert!(
                build_manifest.contains(&format!("\"{command}\"")),
                "build.rs is missing {command}"
            );
            if command == contract::HEALTH_CHECK_COMMAND {
                assert!(health_permissions.contains(command));
            } else {
                assert!(
                    workspace_permissions.contains(&format!("\"{command}\"")),
                    "workspace.toml is missing {command}"
                );
            }
        }
    }
}
