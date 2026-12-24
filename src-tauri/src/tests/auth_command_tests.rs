use super::*;
use apix_core::domain::KeychainPort as _;

#[tokio::test]
async fn auth_commands_map_params_results_conflicts_and_errors() {
    let temp = TempDir::new().unwrap();
    let keychain = Arc::new(apix_adapters::keychain::MemoryKeychain::new());
    let app = apix_adapters::compose_with_keychain(temp.path().join("workspace"), keychain.clone())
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
            oauth2: None,
            jwt_bearer: None,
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
            oauth2: None,
            jwt_bearer: None,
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
            oauth2: None,
            jwt_bearer: None,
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
            oauth2: None,
            jwt_bearer: None,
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
            oauth2: None,
            jwt_bearer: None,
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
            oauth2: None,
            jwt_bearer: None,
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
            oauth2: None,
            jwt_bearer: None,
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
            temporary_variables: vec![],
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
            temporary_variables: vec![],
        },
    )
    .await
    .unwrap_err();
    assert_eq!(dangling_error.code, domain::error_codes::AUTH_NOT_FOUND);

    let sink: Arc<dyn EventSink> = Arc::new(CollectSink {
        sender: mpsc::unbounded_channel().0,
    });
    let execute_error = request_execute_inner(
        &app,
        RequestExecuteParams {
            draft: dangling,
            collection_id: None,
            parent_folder_id: None,
            temporary_variables: vec![],
        },
        sink,
    )
    .await
    .unwrap_err();
    assert_eq!(execute_error.code, domain::error_codes::AUTH_NOT_FOUND);

    let mut no_secret = draft("GET", "http://127.0.0.1:8787/echo");
    no_secret.auth_ref = Some(bearer.id.clone());
    let sink: Arc<dyn EventSink> = Arc::new(CollectSink {
        sender: mpsc::unbounded_channel().0,
    });
    let missing_secret = request_execute_inner(
        &app,
        RequestExecuteParams {
            draft: no_secret,
            collection_id: None,
            parent_folder_id: None,
            temporary_variables: vec![],
        },
        sink,
    )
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
