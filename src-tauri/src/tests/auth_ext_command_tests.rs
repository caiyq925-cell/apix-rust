//! V0.1-010 Tauri command mapping tests for tree auth and OAuth2 commands.

use super::*;
use apix_core::contract::{
    AuthCreateParams, AuthMode, AuthOAuth2CompleteParams, AuthOAuth2Params, AuthType, OAuth2Config,
    OAuth2GrantType, TokenEndpointAuthMethod, TreeAuthNodeKind, TreeAuthUpdateParams,
};

fn oauth2_config(grant: OAuth2GrantType, method: TokenEndpointAuthMethod) -> OAuth2Config {
    OAuth2Config {
        grant_type: grant,
        authorization_url: (grant == OAuth2GrantType::AuthorizationCode)
            .then(|| "https://idp.example.test/authorize".into()),
        token_url: "https://idp.example.test/token".into(),
        client_id: "apix-client".into(),
        scopes: vec!["read".into()],
        redirect_uri: (grant == OAuth2GrantType::AuthorizationCode)
            .then(|| "http://127.0.0.1:53682/callback".into()),
        token_endpoint_auth_method: method,
        pkce: true,
        audience: None,
        extra_params: Default::default(),
    }
}

#[tokio::test]
async fn tree_auth_update_and_oauth2_commands_map_params_results_and_errors() {
    let temp = TempDir::new().unwrap();
    let keychain = Arc::new(apix_adapters::keychain::MemoryKeychain::new());
    let app =
        apix_adapters::compose_with_keychain(temp.path().join("workspace"), keychain).unwrap();
    let view = workspace_open_inner(&app).await.unwrap();
    let collection_id = view.collections[0].id.clone();
    let request_id = view.requests[0].id.as_str().to_owned();

    let opened = auth_oauth2_begin_inner(
        &app,
        AuthOAuth2Params {
            auth_id: "auth-0123456789abcdef0123456789abcdef".into(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(opened.code, domain::error_codes::AUTH_NOT_FOUND);

    let bearer = auth_create_inner(
        &app,
        AuthCreateParams {
            name: "Bearer".into(),
            auth_type: AuthType::Bearer,
            username: None,
            api_key_name: None,
            api_key_location: None,
            oauth2: None,
            jwt_bearer: None,
        },
    )
    .await
    .unwrap();
    let bearer_id = bearer.auth_configs[0].id.clone();

    // Collection auth update mapping and optimistic conflict.
    let updated = tree_auth_update_inner(
        &app,
        TreeAuthUpdateParams {
            collection_id: collection_id.clone(),
            node_kind: TreeAuthNodeKind::Collection,
            node_id: None,
            auth_mode: AuthMode::Config,
            auth_ref: Some(bearer_id.clone()),
            base_revision: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(updated.collections[0].auth_mode, Some(AuthMode::Config));
    assert_eq!(
        updated.collections[0].auth_ref.as_deref(),
        Some(bearer_id.as_str())
    );
    let wire = serde_json::to_value(&updated).unwrap();
    assert_eq!(wire["collections"][0]["authMode"], "config");
    assert_eq!(wire["collections"][0]["authRef"], bearer_id);

    let stale = tree_auth_update_inner(
        &app,
        TreeAuthUpdateParams {
            collection_id: collection_id.clone(),
            node_kind: TreeAuthNodeKind::Collection,
            node_id: None,
            auth_mode: AuthMode::None,
            auth_ref: None,
            base_revision: Some("rev-stale".into()),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(stale.code, domain::error_codes::SAVE_CONFLICT);

    let missing = tree_auth_update_inner(
        &app,
        TreeAuthUpdateParams {
            collection_id: collection_id.clone(),
            node_kind: TreeAuthNodeKind::Folder,
            node_id: Some("fld-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into()),
            auth_mode: AuthMode::None,
            auth_ref: None,
            base_revision: updated.collections[0].revision.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(missing.code, domain::error_codes::FOLDER_NOT_FOUND);

    let invalid_kind = tree_auth_update_inner(
        &app,
        TreeAuthUpdateParams {
            collection_id: collection_id.clone(),
            node_kind: TreeAuthNodeKind::Collection,
            node_id: Some("unexpected".into()),
            auth_mode: AuthMode::None,
            auth_ref: None,
            base_revision: updated.collections[0].revision.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(invalid_kind.code, domain::error_codes::INVALID_INPUT);
    assert_eq!(invalid_kind.field_errors[0].field, "nodeId");

    let oauth = auth_create_inner(
        &app,
        AuthCreateParams {
            name: "OAuth".into(),
            auth_type: AuthType::OAuth2,
            username: None,
            api_key_name: None,
            api_key_location: None,
            oauth2: Some(oauth2_config(
                OAuth2GrantType::AuthorizationCode,
                TokenEndpointAuthMethod::ClientSecretBasic,
            )),
            jwt_bearer: None,
        },
    )
    .await
    .unwrap();
    let oauth_dto = oauth
        .auth_configs
        .iter()
        .find(|item| item.name == "OAuth")
        .unwrap()
        .clone();
    let oauth_id = oauth_dto.id.clone();
    assert_eq!(oauth_dto.auth_type, AuthType::OAuth2);
    assert!(oauth_dto.oauth2.is_some());
    assert!(oauth_dto.oauth2_status.is_some());
    let wire = serde_json::to_value(&oauth_dto).unwrap();
    assert_eq!(wire["type"], "oauth2");
    assert_eq!(wire["oauth2"]["grantType"], "authorizationCode");

    let begin = auth_oauth2_begin_inner(
        &app,
        AuthOAuth2Params {
            auth_id: oauth_id.clone(),
        },
    )
    .await
    .unwrap();
    assert!(begin.auth_url.contains("code_challenge_method=S256"));
    assert!(!begin.state.is_empty());
    let begin_wire = serde_json::to_value(&begin).unwrap();
    assert!(begin_wire["expiresAt"].as_str().unwrap().ends_with('Z'));

    let bad_callback = auth_oauth2_complete_inner(
        &app,
        AuthOAuth2CompleteParams {
            auth_id: oauth_id.clone(),
            callback_url: "http://127.0.0.1:53682/callback?code=x&state=wrong".into(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(bad_callback.code, domain::error_codes::INVALID_INPUT);
    assert_eq!(bad_callback.field_errors[0].field, "callbackUrl");

    let wrong_grant = auth_oauth2_acquire_inner(
        &app,
        AuthOAuth2Params {
            auth_id: oauth_id.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(wrong_grant.code, domain::error_codes::INVALID_INPUT);

    let refresh_missing = auth_oauth2_refresh_inner(
        &app,
        AuthOAuth2Params {
            auth_id: oauth_id.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(refresh_missing.code, domain::error_codes::SECRET_NOT_FOUND);

    let cleared = auth_oauth2_clear_inner(
        &app,
        AuthOAuth2Params {
            auth_id: oauth_id.clone(),
        },
    )
    .await
    .unwrap();
    assert_eq!(cleared.auth_configs.len(), 2);

    let bearer_clear = auth_oauth2_clear_inner(
        &app,
        AuthOAuth2Params {
            auth_id: bearer_id.clone(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(bearer_clear.code, domain::error_codes::INVALID_INPUT);

    let jwt = auth_create_inner(
        &app,
        AuthCreateParams {
            name: "JWT".into(),
            auth_type: AuthType::JwtBearer,
            username: None,
            api_key_name: None,
            api_key_location: None,
            oauth2: None,
            jwt_bearer: Some(contract::JwtBearerConfig {
                algorithm: "HS256".into(),
                key_id: None,
                issuer: None,
                subject: None,
                audience: None,
                ttl_seconds: 120,
                claims: Default::default(),
            }),
        },
    )
    .await
    .unwrap();
    let jwt_dto = jwt
        .auth_configs
        .iter()
        .find(|item| item.name == "JWT")
        .unwrap()
        .clone();
    assert_eq!(jwt_dto.auth_type, AuthType::JwtBearer);
    assert!(jwt_dto.jwt_bearer.is_some());

    let loaded = request_load_inner(
        &app,
        RequestLoadParams {
            request_id: request_id.clone(),
        },
    )
    .await
    .unwrap();
    let wire = serde_json::to_value(&loaded).unwrap();
    assert!(!wire.as_object().unwrap().contains_key("authMode"));
    assert_eq!(request_id, loaded.id);
}
