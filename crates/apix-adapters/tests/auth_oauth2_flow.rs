//! V0.1-010 OAuth2 flow and execution integration tests against the loopback test server.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use apix_adapters::compose_with_keychain;
use apix_adapters::keychain::MemoryKeychain;
use apix_core::application::Application;
use apix_core::domain::{
    error_codes, oauth2_access_token_account, oauth2_refresh_token_account, AuthConfigCreate,
    AuthConfigSpec, AuthId, AuthMode, AuthType, BodyKind, ExecutionEvent, ExecutionEventKind,
    KeychainPort, OAuth2Config, OAuth2GrantType, OAuth2TokenRecord, RequestDraft, RequestHooks,
    TokenEndpointAuthMethod,
};
use apix_core::ports::EventSink;
use tempfile::TempDir;
use tokio::sync::mpsc;

struct ChannelSink {
    sender: mpsc::UnboundedSender<ExecutionEvent>,
}

impl EventSink for ChannelSink {
    fn emit(&self, event: ExecutionEvent) {
        let _ = self.sender.send(event);
    }
}

struct ExecResult {
    http_status: Option<u16>,
    body: String,
    error_code: Option<String>,
    error_message: Option<String>,
}

fn draft(url: &str, auth_id: &str) -> RequestDraft {
    RequestDraft {
        id: None,
        name: None,
        method: "GET".into(),
        url: url.into(),
        query: vec![],
        headers: vec![],
        body_kind: BodyKind::None,
        body: String::new(),
        form_fields: vec![],
        path_params: vec![],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![],
        hooks: RequestHooks::default(),
        timeout_ms: 5_000,
        base_revision: None,
        auth_mode: Some(AuthMode::Config),
        auth_ref: Some(auth_id.to_owned()),
        network: None,
    }
}

fn oauth_spec(
    grant: OAuth2GrantType,
    method: TokenEndpointAuthMethod,
    base: &str,
    scopes: Vec<&str>,
) -> AuthConfigSpec {
    AuthConfigSpec {
        auth_type: AuthType::OAuth2,
        username: None,
        api_key_name: None,
        api_key_location: None,
        oauth2: Some(OAuth2Config {
            grant_type: grant,
            authorization_url: (grant == OAuth2GrantType::AuthorizationCode)
                .then(|| format!("{base}/oauth/authorize")),
            token_url: format!("{base}/oauth/token"),
            client_id: if method == TokenEndpointAuthMethod::None {
                "apix-public".into()
            } else {
                "apix-client".into()
            },
            scopes: scopes.into_iter().map(str::to_owned).collect(),
            redirect_uri: (grant == OAuth2GrantType::AuthorizationCode)
                .then(|| "http://127.0.0.1:53682/callback".into()),
            token_endpoint_auth_method: method,
            pkce: true,
            audience: None,
            extra_params: BTreeMap::new(),
        }),
        jwt_bearer: None,
    }
}

fn app_at(root: std::path::PathBuf, keychain: Arc<MemoryKeychain>) -> Application {
    compose_with_keychain(root, keychain).unwrap()
}

async fn execute(app: &Application, request: RequestDraft) -> ExecResult {
    let (sender, mut receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(ChannelSink { sender });
    if let Err(error) = app.request_execute(request, sink).await {
        return ExecResult {
            http_status: None,
            body: String::new(),
            error_code: Some(error.code),
            error_message: Some(error.message),
        };
    }
    let mut body = String::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(12), receiver.recv())
            .await
            .expect("timed out waiting for event")
            .expect("channel closed");
        match event.kind {
            ExecutionEventKind::Preview { text, .. } => body.push_str(&text),
            ExecutionEventKind::Completed { status_code, .. } => {
                return ExecResult {
                    http_status: Some(status_code),
                    body,
                    error_code: None,
                    error_message: None,
                }
            }
            ExecutionEventKind::Failed { error, .. } => {
                return ExecResult {
                    http_status: None,
                    body,
                    error_code: Some(error.code),
                    error_message: Some(error.message),
                }
            }
            ExecutionEventKind::Cancelled { .. } => {
                return ExecResult {
                    http_status: None,
                    body,
                    error_code: Some(error_codes::CANCELLED.into()),
                    error_message: None,
                }
            }
            _ => {}
        }
    }
}

async fn create_oauth(
    app: &Application,
    name: &str,
    spec: AuthConfigSpec,
    secret: Option<&str>,
) -> String {
    let list = app
        .auth_create(AuthConfigCreate {
            name: name.into(),
            spec,
        })
        .await
        .unwrap();
    let id = list
        .auth_configs
        .iter()
        .find(|view| view.config.name == name)
        .unwrap()
        .config
        .id
        .0
        .clone();
    if let Some(secret) = secret {
        app.auth_set_secret(&AuthId(id.clone()), secret)
            .await
            .unwrap();
    }
    id
}

async fn authorize_callback(base: &str, authorize_url: &str) -> String {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .unwrap();
    let response = client.get(authorize_url).send().await.unwrap();
    assert_eq!(
        response.status().as_u16(),
        302,
        "authorize endpoint redirects"
    );
    let location = response
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(location.starts_with("http://127.0.0.1:53682/callback?"));
    assert!(location.contains("state="));
    let _ = base;
    location
}

fn workspace_files(root: &std::path::Path) -> String {
    let mut out = String::new();
    fn visit(path: &std::path::Path, out: &mut String) {
        let Ok(entries) = std::fs::read_dir(path) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                visit(&path, out);
            } else if let Ok(bytes) = std::fs::read(&path) {
                out.push_str(&String::from_utf8_lossy(&bytes));
            }
        }
    }
    visit(root, &mut out);
    out
}

#[tokio::test]
async fn client_credentials_acquire_refresh_execute_and_clear_keep_tokens_in_keychain() {
    let (addr, _handle) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{addr}");
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = app_at(root.clone(), keychain.clone());
    app.workspace_open().await.unwrap();

    let id = create_oauth(
        &app,
        "CC",
        oauth_spec(
            OAuth2GrantType::ClientCredentials,
            TokenEndpointAuthMethod::ClientSecretBasic,
            &base,
            vec!["withrefresh", "read"],
        ),
        Some("test-client-secret"),
    )
    .await;
    let acquired = app.auth_oauth2_acquire(&AuthId(id.clone())).await.unwrap();
    let view = &acquired.auth_configs[0];
    let status = view.oauth2_status.as_ref().unwrap();
    assert!(view.secret_configured);
    assert!(status.access_token_configured);
    assert!(status.refresh_token_configured);
    assert!(status.expires_at.is_some());
    let access_raw = keychain
        .get_secret(&oauth2_access_token_account(&AuthId(id.clone())))
        .unwrap();
    let record = OAuth2TokenRecord::from_json(&access_raw).unwrap();
    assert!(record.access_token.starts_with("at-"));
    assert_eq!(record.token_type, "Bearer");
    let refresh = keychain
        .get_secret(&oauth2_refresh_token_account(&AuthId(id.clone())))
        .unwrap();
    assert!(refresh.starts_with("rt-"));

    let result = execute(&app, draft(&format!("{base}/oauth/resource"), &id)).await;
    assert_eq!(result.http_status, Some(200));
    assert!(result.body.contains("\"authorized\":true"));

    // 401 responses are never replayed (body shows exactly one attempt).
    let baseline = app.history_list(None, Some(50)).await.unwrap().items.len();
    let result = execute(
        &app,
        draft(
            &format!("{base}/retry?key=oauth401&fails=100&status=401"),
            &id,
        ),
    )
    .await;
    assert_eq!(result.http_status, Some(401));
    assert!(result.body.contains("\"attempt\":1"));
    assert_eq!(
        app.history_list(None, Some(50)).await.unwrap().items.len(),
        baseline + 1
    );

    let refreshed = app.auth_oauth2_refresh(&AuthId(id.clone())).await.unwrap();
    assert!(
        refreshed.auth_configs[0]
            .oauth2_status
            .as_ref()
            .unwrap()
            .access_token_configured
    );

    // No plaintext token or client secret is persisted in workspace files/history.
    let files = workspace_files(&root);
    assert!(!files.contains(&record.access_token));
    assert!(!files.contains(&refresh));
    assert!(!files.contains("test-client-secret"));
    let history = app.history_list(None, Some(50)).await.unwrap();
    let history_json = format!("{history:?}");
    assert!(!history_json.contains(&record.access_token));
    assert!(!history_json.contains(&refresh));

    let cleared = app.auth_oauth2_clear(&AuthId(id.clone())).await.unwrap();
    let status = cleared.auth_configs[0].oauth2_status.as_ref().unwrap();
    assert!(!status.access_token_configured);
    assert!(!status.refresh_token_configured);
    assert!(cleared.auth_configs[0].secret_configured);
    assert!(keychain.contains(&format!("auth/{id}/client-secret")));
    assert!(!keychain.contains(&oauth2_access_token_account(&AuthId(id.clone()))));

    let missing = execute(&app, draft(&format!("{base}/oauth/resource"), &id)).await;
    assert_eq!(
        missing.error_code.as_deref(),
        Some(error_codes::SECRET_NOT_FOUND)
    );
    assert_eq!(
        missing.error_message.as_deref(),
        Some("Secret was not found")
    );
}

#[tokio::test]
async fn authorization_code_pkce_begin_complete_and_sanitized_errors() {
    let (addr, _handle) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{addr}");
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = app_at(root, keychain.clone());
    app.workspace_open().await.unwrap();

    let id = create_oauth(
        &app,
        "AC",
        oauth_spec(
            OAuth2GrantType::AuthorizationCode,
            TokenEndpointAuthMethod::ClientSecretPost,
            &base,
            vec!["read", "write"],
        ),
        Some("test-client-secret"),
    )
    .await;
    let begin = app.auth_oauth2_begin(&AuthId(id.clone())).await.unwrap();
    assert!(begin
        .auth_url
        .starts_with(&format!("{base}/oauth/authorize?")));
    assert!(begin.auth_url.contains("response_type=code"));
    assert!(begin.auth_url.contains("code_challenge_method=S256"));
    assert!(begin.auth_url.contains(&format!("state={}", begin.state)));
    let callback = authorize_callback(&base, &begin.auth_url).await;
    let completed = app
        .auth_oauth2_complete(&AuthId(id.clone()), &callback)
        .await
        .unwrap();
    assert!(
        completed.auth_configs[0]
            .oauth2_status
            .as_ref()
            .unwrap()
            .access_token_configured
    );
    // Single use: replaying the callback has no pending session.
    let replay = app
        .auth_oauth2_complete(&AuthId(id.clone()), &callback)
        .await
        .unwrap_err();
    assert_eq!(replay.code, error_codes::INVALID_INPUT);
    assert_eq!(replay.field_errors[0].field, "callbackUrl");

    // Wrong state and denial responses.
    let begin = app.auth_oauth2_begin(&AuthId(id.clone())).await.unwrap();
    let wrong = app
        .auth_oauth2_complete(
            &AuthId(id.clone()),
            "http://127.0.0.1:53682/callback?code=code-x&state=wrong",
        )
        .await
        .unwrap_err();
    assert_eq!(wrong.code, error_codes::INVALID_INPUT);
    let begin2 = app.auth_oauth2_begin(&AuthId(id.clone())).await.unwrap();
    let denied = app
        .auth_oauth2_complete(
            &AuthId(id.clone()),
            &format!(
                "http://127.0.0.1:53682/callback?error=access_denied&error_description=secret-marker&state={}",
                begin2.state
            ),
        )
        .await
        .unwrap_err();
    assert_eq!(denied.code, error_codes::AUTH_REFRESH_FAILED);
    assert!(!denied.retryable);
    assert_eq!(denied.message, "OAuth2 token refresh failed");
    assert!(!format!("{denied:?}").contains("secret-marker"));
    assert_ne!(begin.state, begin2.state);

    // Non-Bearer token_type and malformed JSON map to the fixed sanitized error.
    for scope in ["nonbearer", "badjson"] {
        let bad_id = create_oauth(
            &app,
            scope,
            oauth_spec(
                OAuth2GrantType::AuthorizationCode,
                TokenEndpointAuthMethod::ClientSecretBasic,
                &base,
                vec![scope],
            ),
            Some("test-client-secret"),
        )
        .await;
        let begin = app
            .auth_oauth2_begin(&AuthId(bad_id.clone()))
            .await
            .unwrap();
        let callback = authorize_callback(&base, &begin.auth_url).await;
        let error = app
            .auth_oauth2_complete(&AuthId(bad_id.clone()), &callback)
            .await
            .unwrap_err();
        assert_eq!(error.code, error_codes::AUTH_REFRESH_FAILED);
        assert_eq!(error.message, "OAuth2 token refresh failed");
        assert!(!keychain.contains(&oauth2_access_token_account(&AuthId(bad_id))));
    }

    // Missing client secret is a fixed keychain error; wrong secret is a sanitized refresh error.
    let missing_secret = create_oauth(
        &app,
        "NoSecret",
        oauth_spec(
            OAuth2GrantType::AuthorizationCode,
            TokenEndpointAuthMethod::ClientSecretBasic,
            &base,
            vec!["read"],
        ),
        None,
    )
    .await;
    let begin = app
        .auth_oauth2_begin(&AuthId(missing_secret.clone()))
        .await
        .unwrap();
    let callback = authorize_callback(&base, &begin.auth_url).await;
    let error = app
        .auth_oauth2_complete(&AuthId(missing_secret), &callback)
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::SECRET_NOT_FOUND);

    let wrong_secret = create_oauth(
        &app,
        "WrongSecret",
        oauth_spec(
            OAuth2GrantType::AuthorizationCode,
            TokenEndpointAuthMethod::ClientSecretBasic,
            &base,
            vec!["read"],
        ),
        Some("wrong-client-secret"),
    )
    .await;
    let begin = app
        .auth_oauth2_begin(&AuthId(wrong_secret.clone()))
        .await
        .unwrap();
    let callback = authorize_callback(&base, &begin.auth_url).await;
    let error = app
        .auth_oauth2_complete(&AuthId(wrong_secret), &callback)
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::AUTH_REFRESH_FAILED);
    assert_eq!(error.message, "OAuth2 token refresh failed");

    // Public client (none) never sends a secret.
    let public_id = create_oauth(
        &app,
        "Public",
        oauth_spec(
            OAuth2GrantType::AuthorizationCode,
            TokenEndpointAuthMethod::None,
            &base,
            vec!["read"],
        ),
        None,
    )
    .await;
    let begin = app
        .auth_oauth2_begin(&AuthId(public_id.clone()))
        .await
        .unwrap();
    let callback = authorize_callback(&base, &begin.auth_url).await;
    let public_result = app
        .auth_oauth2_complete(&AuthId(public_id), &callback)
        .await;
    assert!(public_result.is_ok(), "{public_result:?}");

    // Unreachable token endpoint maps to the fixed error.
    let unreachable = create_oauth(
        &app,
        "Unreachable",
        oauth_spec(
            OAuth2GrantType::ClientCredentials,
            TokenEndpointAuthMethod::ClientSecretBasic,
            "http://127.0.0.1:9",
            vec!["read"],
        ),
        Some("test-client-secret"),
    )
    .await;
    let error = app
        .auth_oauth2_acquire(&AuthId(unreachable))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::AUTH_REFRESH_FAILED);
    assert_eq!(error.message, "OAuth2 token refresh failed");
}

#[tokio::test]
async fn expired_oauth2_token_refreshes_once_during_execution_and_failures_send_nothing() {
    let (addr, _handle) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{addr}");
    let temp = TempDir::new().unwrap();
    let root = temp.path().join("workspace");
    let keychain = Arc::new(MemoryKeychain::new());
    let app = app_at(root, keychain.clone());
    app.workspace_open().await.unwrap();

    // expires_in=1 => immediately considered expired under the 30s skew; refresh succeeds.
    let id = create_oauth(
        &app,
        "Short",
        oauth_spec(
            OAuth2GrantType::AuthorizationCode,
            TokenEndpointAuthMethod::ClientSecretBasic,
            &base,
            vec!["short", "read"],
        ),
        Some("test-client-secret"),
    )
    .await;
    let begin = app.auth_oauth2_begin(&AuthId(id.clone())).await.unwrap();
    let callback = authorize_callback(&base, &begin.auth_url).await;
    app.auth_oauth2_complete(&AuthId(id.clone()), &callback)
        .await
        .unwrap();
    let before = keychain
        .get_secret(&oauth2_access_token_account(&AuthId(id.clone())))
        .unwrap();
    let result = execute(&app, draft(&format!("{base}/oauth/resource"), &id)).await;
    assert_eq!(result.http_status, Some(200), "body: {}", result.body);
    assert!(result.body.contains("\"authorized\":true"));
    let after = keychain
        .get_secret(&oauth2_access_token_account(&AuthId(id.clone())))
        .unwrap();
    assert_ne!(
        before, after,
        "expired token is refreshed once before executing"
    );

    // Failed refresh returns fixed AUTH_REFRESH_FAILED and writes no history.
    keychain
        .set_secret(
            &oauth2_refresh_token_account(&AuthId(id.clone())),
            "rt-invalid",
        )
        .unwrap();
    let mut record = OAuth2TokenRecord::from_json(&after).unwrap();
    record.expires_at =
        Some(apix_core::domain::Timestamp::parse_rfc3339("2020-01-01T00:00:00Z").unwrap());
    keychain
        .set_secret(
            &oauth2_access_token_account(&AuthId(id.clone())),
            &record.to_json().unwrap(),
        )
        .unwrap();
    let history_before = app.history_list(None, Some(50)).await.unwrap().items.len();
    let failed = execute(&app, draft(&format!("{base}/oauth/resource"), &id)).await;
    assert_eq!(
        failed.error_code.as_deref(),
        Some(error_codes::AUTH_REFRESH_FAILED)
    );
    assert_eq!(
        failed.error_message.as_deref(),
        Some("OAuth2 token refresh failed")
    );
    assert_eq!(
        app.history_list(None, Some(50)).await.unwrap().items.len(),
        history_before
    );

    // Expired token without refresh token fails with fixed SECRET_NOT_FOUND.
    let no_refresh = create_oauth(
        &app,
        "NoRefresh",
        oauth_spec(
            OAuth2GrantType::AuthorizationCode,
            TokenEndpointAuthMethod::ClientSecretBasic,
            &base,
            vec!["short", "norefresh"],
        ),
        Some("test-client-secret"),
    )
    .await;
    let begin = app
        .auth_oauth2_begin(&AuthId(no_refresh.clone()))
        .await
        .unwrap();
    let callback = authorize_callback(&base, &begin.auth_url).await;
    app.auth_oauth2_complete(&AuthId(no_refresh.clone()), &callback)
        .await
        .unwrap();
    assert!(!keychain.contains(&oauth2_refresh_token_account(&AuthId(no_refresh.clone()))));
    let history_before = app.history_list(None, Some(50)).await.unwrap().items.len();
    let missing = execute(&app, draft(&format!("{base}/oauth/resource"), &no_refresh)).await;
    assert_eq!(
        missing.error_code.as_deref(),
        Some(error_codes::SECRET_NOT_FOUND)
    );
    assert_eq!(
        app.history_list(None, Some(50)).await.unwrap().items.len(),
        history_before
    );
}
