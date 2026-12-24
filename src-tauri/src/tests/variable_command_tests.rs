//! Regression tests for V0.1-008 variable scope Tauri command adapters.

use super::*;

#[tokio::test]
async fn variable_scope_commands_map_params_results_conflicts_and_temporary_params() {
    let (_temp, app) = temp_app();
    workspace_open_inner(&app).await.unwrap();

    let empty = globals_load_inner(&app).await.unwrap();
    assert!(empty.variables.is_empty());
    assert_eq!(empty.revision, None);
    let saved_globals = globals_update_inner(
        &app,
        contract::GlobalsUpdateParams {
            variables: vec![KeyValueDto {
                key: "base".into(),
                value: "https://api.example.test".into(),
                enabled: true,
            }],
            base_revision: None,
        },
    )
    .await
    .unwrap();
    let globals_rev = saved_globals.revision.clone().unwrap();
    assert!(globals_rev.starts_with("rev-"));
    let wire = serde_json::to_value(&saved_globals).unwrap();
    assert_eq!(wire["revision"], globals_rev);
    assert_eq!(wire["variables"][0]["key"], "base");
    let stale = globals_update_inner(
        &app,
        contract::GlobalsUpdateParams {
            variables: vec![],
            base_revision: None,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(stale.code, domain::error_codes::SAVE_CONFLICT);
    assert_eq!(
        stale
            .details
            .as_ref()
            .and_then(|details| details.get("currentRevision")),
        Some(&globals_rev)
    );

    let empty_collection = collection_variables_load_inner(
        &app,
        contract::CollectionVariablesLoadParams {
            collection_id: "col-default".into(),
        },
    )
    .await
    .unwrap();
    assert!(empty_collection.variables.is_empty());
    let saved_collection = collection_variables_update_inner(
        &app,
        contract::CollectionVariablesUpdateParams {
            collection_id: "col-default".into(),
            variables: vec![KeyValueDto {
                key: "collection_key".into(),
                value: "value".into(),
                enabled: true,
            }],
            base_revision: None,
        },
    )
    .await
    .unwrap();
    assert!(saved_collection.revision.is_some());
    let col_conflict = collection_variables_update_inner(
        &app,
        contract::CollectionVariablesUpdateParams {
            collection_id: "col-default".into(),
            variables: vec![],
            base_revision: None,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(col_conflict.code, domain::error_codes::SAVE_CONFLICT);
    let invalid_collection = collection_variables_load_inner(
        &app,
        contract::CollectionVariablesLoadParams {
            collection_id: "../escape".into(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(invalid_collection.code, domain::error_codes::INVALID_INPUT);
    let missing_collection = collection_variables_load_inner(
        &app,
        contract::CollectionVariablesLoadParams {
            collection_id: "col-ffffffffffffffffffffffffffffffff".into(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(
        missing_collection.code,
        domain::error_codes::COLLECTION_NOT_FOUND
    );

    let temporary = vec![KeyValueDto {
        key: "temp_only".into(),
        value: "ok".into(),
        enabled: true,
    }];
    let mut request = draft("GET", "http://127.0.0.1:1/{{temp_only}}");
    let saved_request = request_save_inner(
        &app,
        contract::RequestSaveParams {
            draft: request.clone(),
            placement: None,
            temporary_variables: temporary.clone(),
        },
    )
    .await
    .unwrap();
    assert_eq!(saved_request.url, "http://127.0.0.1:1/{{temp_only}}");
    request.id = Some(saved_request.id.clone());
    request.base_revision = Some(saved_request.revision.clone());
    let (sender, _receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(CollectSink { sender });
    let unresolved = request_execute_inner(
        &app,
        RequestExecuteParams {
            draft: request.clone(),
            collection_id: None,
            parent_folder_id: None,
            temporary_variables: vec![],
        },
        sink.clone(),
    )
    .await
    .unwrap_err();
    assert_eq!(unresolved.code, domain::error_codes::VARIABLE_UNRESOLVED);
    assert_eq!(unresolved.field_errors[0].field, "url");
    let (sender, _receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(CollectSink { sender });
    let execution = request_execute_inner(
        &app,
        RequestExecuteParams {
            draft: request,
            collection_id: None,
            parent_folder_id: None,
            temporary_variables: temporary.clone(),
        },
        sink,
    )
    .await
    .unwrap();
    assert!(execution.execution_id.0.starts_with("exec-"));

    let example_request = contract::SavedExampleRequest {
        method: "GET".into(),
        url: "http://127.0.0.1:1/{{temp_only}}".into(),
        query: vec![],
        headers: vec![],
        body_kind: BodyKind::None,
        body: String::new(),
        form_fields: vec![],
        pre_request_script: None,
        post_response_script: None,
        timeout_ms: DecimalU64(5_000),
        auth_mode: None,

        auth_ref: None,
        path_params: vec![],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![],
        network: None,
    };
    let example_draft = |request: contract::SavedExampleRequest| contract::ExampleSaveParams {
        draft: contract::SavedExampleDraft {
            id: None,
            request_id: saved_request.id.clone(),
            name: "Temp example".into(),
            request,
            response: None,
            base_revision: None,
        },
        temporary_variables: temporary.clone(),
    };
    let example_unresolved = example_save_inner(
        &app,
        contract::ExampleSaveParams {
            temporary_variables: vec![],
            ..example_draft(example_request.clone())
        },
    )
    .await
    .unwrap_err();
    assert_eq!(
        example_unresolved.code,
        domain::error_codes::VARIABLE_UNRESOLVED
    );
    let saved_example = example_save_inner(&app, example_draft(example_request))
        .await
        .unwrap();
    assert_eq!(
        saved_example.request.url,
        "http://127.0.0.1:1/{{temp_only}}"
    );
}
