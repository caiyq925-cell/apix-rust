use std::sync::Arc;

use apix_adapters::compose_with_report;
use apix_core::application::Application;
use apix_core::contract::{
    ApiError, BodySlice, CancelResponse, ExecuteResponse, ExecutionEvent as ExecutionEventDto,
    HealthResponse, HistoryListParams, HistoryPage, ReadBodyParams, RequestCancelParams,
    RequestExecuteParams, RequestLoadParams, RequestSaveParams, WorkspaceOpenResponse,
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
    app.request_save(draft)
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
            execution_read_body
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
        BodyKind, DecimalU64, ExecutionId as ExecutionIdDto, KeyValue as KeyValueDto,
        RequestDraft as RequestDraftDto,
    };
    use apix_core::{contract, domain};
    use tempfile::TempDir;

    const ALL_COMMAND_CONSTANTS: [&str; 8] = [
        contract::HEALTH_CHECK_COMMAND,
        contract::WORKSPACE_OPEN_COMMAND,
        contract::REQUEST_LOAD_COMMAND,
        contract::REQUEST_SAVE_COMMAND,
        contract::REQUEST_EXECUTE_COMMAND,
        contract::REQUEST_CANCEL_COMMAND,
        contract::HISTORY_LIST_COMMAND,
        contract::EXECUTION_READ_BODY_COMMAND,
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
            method: method.into(),
            url: url.into(),
            query: vec![],
            headers: vec![],
            body_kind: BodyKind::None,
            body: String::new(),
            pre_request_script: None,
            post_response_script: None,
            timeout_ms: DecimalU64(5_000),
            base_revision: None,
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
        assert_eq!(ALL_COMMAND_CONSTANTS.len(), 8);
        assert_eq!(
            std::collections::BTreeSet::from(ALL_COMMAND_CONSTANTS).len(),
            8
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

        let mut invalid_draft = draft("post", "ftp://bad.test");
        invalid_draft.body_kind = BodyKind::Json;
        invalid_draft.body = "{bad".into();
        let invalid_save = request_save_inner(
            &app,
            RequestSaveParams {
                draft: invalid_draft,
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
        let updated = request_save_inner(&app, RequestSaveParams { draft: update })
            .await
            .unwrap();
        assert_ne!(updated.revision, created.revision);

        let mut stale = create;
        stale.id = Some(created.id.clone());
        stale.base_revision = Some(created.revision.clone());
        let conflict = request_save_inner(&app, RequestSaveParams { draft: stale })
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
}
