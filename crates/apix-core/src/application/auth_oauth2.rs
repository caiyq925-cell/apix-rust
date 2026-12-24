//! OAuth2 authorization/token flows and execution-time token resolution.

use std::collections::HashMap;
use std::time::Duration;

use base64::Engine as _;
use futures_util::StreamExt;

use super::*;
use crate::domain::{
    auth_refresh_failed, build_authorization_url, generate_pkce_and_state,
    oauth2_access_token_account, oauth2_refresh_token_account, parse_oauth2_callback,
    parse_oauth2_token_response, timestamp_add_seconds, timestamp_after, AuthType,
    OAuth2BeginResult, OAuth2Config, OAuth2TokenRecord, OAuth2TokenResponse,
    TokenEndpointAuthMethod,
};
use crate::ports::{TransportNetwork, TransportRequest};

#[derive(Default)]
pub(super) struct OAuth2SessionStore {
    sessions: HashMap<String, PendingOAuth2Session>,
}

struct PendingOAuth2Session {
    state: String,
    code_verifier: String,
    expires_at: Timestamp,
}

impl Application {
    pub async fn auth_oauth2_begin(&self, auth_id: &AuthId) -> Result<OAuth2BeginResult, AppError> {
        self.validate_auth_id(auth_id)?;
        let config = self.inner.deps.workspace.load_auth_config(auth_id).await?;
        let oauth2 = config.params.oauth2_config().ok_or_else(|| {
            AppError::validation(
                "OAuth2 authorization validation failed",
                vec![FieldIssue::new(
                    "type",
                    "OAuth2 authorization requires an oauth2 configuration",
                )],
            )
        })?;
        if oauth2.grant_type != crate::domain::OAuth2GrantType::AuthorizationCode {
            return Err(AppError::validation(
                "OAuth2 authorization validation failed",
                vec![FieldIssue::new(
                    "grantType",
                    "Authorization URL requires authorizationCode grant",
                )],
            ));
        }
        let (verifier, challenge, state) = generate_pkce_and_state()?;
        let auth_url = build_authorization_url(oauth2, &state, &challenge)?;
        let now = self.inner.deps.clock.now();
        let expires_at = timestamp_add_seconds(now, crate::domain::OAUTH2_AUTH_SESSION_TTL_SECONDS)
            .ok_or_else(auth_refresh_failed)?;
        {
            let mut sessions = self.inner.oauth2_sessions.lock().await;
            sessions.sessions.insert(
                auth_id.as_str().to_owned(),
                PendingOAuth2Session {
                    state: state.clone(),
                    code_verifier: verifier,
                    expires_at,
                },
            );
        }
        Ok(OAuth2BeginResult {
            auth_url,
            state,
            expires_at,
        })
    }

    pub async fn auth_oauth2_complete(
        &self,
        auth_id: &AuthId,
        callback_url: &str,
    ) -> Result<AuthConfigList, AppError> {
        self.validate_auth_id(auth_id)?;
        let config = self.inner.deps.workspace.load_auth_config(auth_id).await?;
        let oauth2 = config.params.oauth2_config().ok_or_else(|| {
            AppError::validation(
                "OAuth2 authorization validation failed",
                vec![FieldIssue::new(
                    "type",
                    "OAuth2 authorization requires an oauth2 configuration",
                )],
            )
        })?;
        if oauth2.grant_type != crate::domain::OAuth2GrantType::AuthorizationCode {
            return Err(AppError::validation(
                "OAuth2 authorization validation failed",
                vec![FieldIssue::new(
                    "grantType",
                    "Authorization callback requires authorizationCode grant",
                )],
            ));
        }
        let now = self.inner.deps.clock.now();
        let session = {
            let mut sessions = self.inner.oauth2_sessions.lock().await;
            sessions.sessions.remove(auth_id.as_str())
        };
        let session = session.ok_or_else(|| {
            AppError::validation(
                "OAuth2 authorization callback is invalid",
                vec![FieldIssue::new(
                    "callbackUrl",
                    "No pending OAuth2 authorization session",
                )],
            )
        })?;
        if timestamp_after(now, session.expires_at) {
            return Err(AppError::validation(
                "OAuth2 authorization callback is invalid",
                vec![FieldIssue::new(
                    "callbackUrl",
                    "OAuth2 authorization session has expired",
                )],
            ));
        }
        let code = parse_oauth2_callback(callback_url, &session.state)?;
        let redirect_uri = oauth2
            .redirect_uri
            .clone()
            .ok_or_else(auth_refresh_failed)?;
        let mut form = vec![
            ("grant_type".to_owned(), "authorization_code".to_owned()),
            ("code".to_owned(), code),
            ("redirect_uri".to_owned(), redirect_uri),
            ("code_verifier".to_owned(), session.code_verifier),
        ];
        let response = self
            .post_token_request(&config, oauth2, &mut form, false)
            .await?;
        self.store_oauth2_tokens(&config, &response, now, true)?;
        self.auth_list().await
    }

    pub async fn auth_oauth2_acquire(&self, auth_id: &AuthId) -> Result<AuthConfigList, AppError> {
        self.validate_auth_id(auth_id)?;
        let config = self.inner.deps.workspace.load_auth_config(auth_id).await?;
        let oauth2 = config.params.oauth2_config().ok_or_else(|| {
            AppError::validation(
                "OAuth2 authorization validation failed",
                vec![FieldIssue::new(
                    "type",
                    "OAuth2 token acquisition requires an oauth2 configuration",
                )],
            )
        })?;
        if oauth2.grant_type != crate::domain::OAuth2GrantType::ClientCredentials {
            return Err(AppError::validation(
                "OAuth2 authorization validation failed",
                vec![FieldIssue::new(
                    "grantType",
                    "Token acquisition requires clientCredentials grant",
                )],
            ));
        }
        let now = self.inner.deps.clock.now();
        let mut form = vec![("grant_type".to_owned(), "client_credentials".to_owned())];
        let response = self
            .post_token_request(&config, oauth2, &mut form, true)
            .await?;
        self.store_oauth2_tokens(&config, &response, now, false)?;
        self.auth_list().await
    }

    pub async fn auth_oauth2_refresh(&self, auth_id: &AuthId) -> Result<AuthConfigList, AppError> {
        self.validate_auth_id(auth_id)?;
        let config = self.inner.deps.workspace.load_auth_config(auth_id).await?;
        let oauth2 = config.params.oauth2_config().ok_or_else(|| {
            AppError::validation(
                "OAuth2 authorization validation failed",
                vec![FieldIssue::new(
                    "type",
                    "OAuth2 refresh requires an oauth2 configuration",
                )],
            )
        })?;
        let refresh_token = self.read_refresh_token(auth_id)?;
        let now = self.inner.deps.clock.now();
        let response = self
            .refresh_oauth2_token(&config, oauth2, &refresh_token)
            .await?;
        self.store_oauth2_tokens(&config, &response, now, false)?;
        self.auth_list().await
    }

    pub async fn auth_oauth2_clear(&self, auth_id: &AuthId) -> Result<AuthConfigList, AppError> {
        self.validate_auth_id(auth_id)?;
        let config = self.inner.deps.workspace.load_auth_config(auth_id).await?;
        if config.auth_type() != AuthType::OAuth2 {
            return Err(AppError::validation(
                "OAuth2 authorization validation failed",
                vec![FieldIssue::new(
                    "type",
                    "OAuth2 token clearing requires an oauth2 configuration",
                )],
            ));
        }
        for account in [
            oauth2_access_token_account(auth_id),
            oauth2_refresh_token_account(auth_id),
        ] {
            match self.inner.deps.keychain.delete_secret(&account) {
                Ok(()) | Err(domain::KeychainError::NotFound) => {}
                Err(error) => return Err(domain::keychain_error_to_app(error)),
            }
        }
        self.auth_list().await
    }

    fn validate_auth_id(&self, auth_id: &AuthId) -> Result<(), AppError> {
        if domain::is_safe_auth_id(auth_id.as_str()) {
            Ok(())
        } else {
            Err(AppError::validation(
                "Invalid authentication id",
                vec![FieldIssue::new(
                    "authId",
                    "Invalid authentication identifier",
                )],
            ))
        }
    }

    fn read_refresh_token(&self, auth_id: &AuthId) -> Result<String, AppError> {
        match self
            .inner
            .deps
            .keychain
            .get_secret(&oauth2_refresh_token_account(auth_id))
        {
            Ok(value) if !value.is_empty() => Ok(value),
            Ok(_) | Err(domain::KeychainError::NotFound) => Err(AppError::secret_not_found()),
            Err(error) => Err(domain::keychain_error_to_app(error)),
        }
    }

    async fn refresh_oauth2_token(
        &self,
        config: &AuthConfig,
        oauth2: &OAuth2Config,
        refresh_token: &str,
    ) -> Result<OAuth2TokenResponse, AppError> {
        let mut form = vec![
            ("grant_type".to_owned(), "refresh_token".to_owned()),
            ("refresh_token".to_owned(), refresh_token.to_owned()),
        ];
        self.post_token_request(config, oauth2, &mut form, false)
            .await
    }

    fn store_oauth2_tokens(
        &self,
        config: &AuthConfig,
        response: &OAuth2TokenResponse,
        now: Timestamp,
        replace_refresh: bool,
    ) -> Result<(), AppError> {
        let auth_id = &config.id;
        let record = OAuth2TokenRecord {
            access_token: response.access_token.clone(),
            token_type: response.token_type.clone(),
            expires_at: domain::oauth2_token_expires_at(now, response.expires_in),
            scope: response.scope.clone(),
        };
        let json = record.to_json()?;
        self.inner
            .deps
            .keychain
            .set_secret(&oauth2_access_token_account(auth_id), &json)
            .map_err(domain::keychain_error_to_app)?;
        match &response.refresh_token {
            Some(refresh) => self
                .inner
                .deps
                .keychain
                .set_secret(&oauth2_refresh_token_account(auth_id), refresh)
                .map_err(domain::keychain_error_to_app)?,
            None if replace_refresh => {
                match self
                    .inner
                    .deps
                    .keychain
                    .delete_secret(&oauth2_refresh_token_account(auth_id))
                {
                    Ok(()) | Err(domain::KeychainError::NotFound) => {}
                    Err(error) => return Err(domain::keychain_error_to_app(error)),
                }
            }
            None => {}
        }
        Ok(())
    }

    async fn post_token_request(
        &self,
        config: &AuthConfig,
        oauth2: &OAuth2Config,
        form: &mut Vec<(String, String)>,
        include_scope: bool,
    ) -> Result<OAuth2TokenResponse, AppError> {
        let secret = match config.secret_ref() {
            Some(secret_ref) => Some(
                self.inner
                    .deps
                    .keychain
                    .get_secret(secret_ref.account())
                    .map_err(domain::keychain_error_to_app)?,
            ),
            None => None,
        };
        form.push(("client_id".to_owned(), oauth2.client_id.clone()));
        if include_scope && !oauth2.scopes.is_empty() {
            form.push(("scope".to_owned(), oauth2.scopes.join(" ")));
        }
        if let Some(audience) = oauth2.audience.as_deref() {
            form.push(("audience".to_owned(), audience.to_owned()));
        }
        for (key, value) in &oauth2.extra_params {
            form.push((key.clone(), value.clone()));
        }
        let mut headers = vec![
            (
                "Content-Type".to_owned(),
                "application/x-www-form-urlencoded".to_owned(),
            ),
            ("Accept".to_owned(), "application/json".to_owned()),
        ];
        match oauth2.token_endpoint_auth_method {
            TokenEndpointAuthMethod::None => {}
            TokenEndpointAuthMethod::ClientSecretBasic => {
                let secret = secret
                    .as_deref()
                    .ok_or_else(domain::AppError::secret_not_found)?;
                let encoded = base64::engine::general_purpose::STANDARD
                    .encode(format!("{}:{secret}", oauth2.client_id).as_bytes());
                headers.push(("Authorization".to_owned(), format!("Basic {encoded}")));
            }
            TokenEndpointAuthMethod::ClientSecretPost => {
                let secret = secret
                    .as_deref()
                    .ok_or_else(domain::AppError::secret_not_found)?;
                form.push(("client_secret".to_owned(), secret.to_owned()));
            }
        }
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(
                form.iter()
                    .map(|(key, value)| (key.as_str(), value.as_str())),
            )
            .finish();
        let (network_defaults, ca_pem, client_identity_pem, _jar) =
            self.execution_network_context().await?;
        let request = TransportRequest {
            method: "POST".to_owned(),
            url: oauth2.token_url.clone(),
            headers,
            body: Some(body.into_bytes()),
            network: TransportNetwork {
                settings: network_defaults,
                ca_pem,
                client_identity_pem,
                cookie_jar: None,
                now: self.inner.deps.clock.now(),
            },
        };
        let result = tokio::time::timeout(
            Duration::from_secs(domain::OAUTH2_TOKEN_TIMEOUT_SECONDS),
            async {
                let response = self
                    .inner
                    .deps
                    .transport
                    .send(request)
                    .await
                    .map_err(|_| auth_refresh_failed())?;
                if !(200..300).contains(&response.status) {
                    return Err(auth_refresh_failed());
                }
                let mut body = Vec::new();
                let mut stream = response.body;
                while let Some(chunk) = stream.next().await {
                    let chunk = chunk.map_err(|_| auth_refresh_failed())?;
                    if body.len() + chunk.len() > domain::MAX_OAUTH2_TOKEN_RESPONSE_BYTES {
                        return Err(auth_refresh_failed());
                    }
                    body.extend_from_slice(&chunk);
                }
                parse_oauth2_token_response(&body)
            },
        )
        .await;
        match result {
            Ok(value) => value,
            Err(_) => Err(auth_refresh_failed()),
        }
    }

    /// Reads (and refreshes once if missing/expired) the OAuth2 access token for execution.
    pub(super) async fn resolve_oauth2_access_token(
        &self,
        config: &AuthConfig,
    ) -> Result<String, AppError> {
        let oauth2 = config
            .params
            .oauth2_config()
            .ok_or_else(auth_refresh_failed)?;
        let now = self.inner.deps.clock.now();
        let access_account = oauth2_access_token_account(&config.id);
        match self.inner.deps.keychain.get_secret(&access_account) {
            Ok(raw) => {
                if let Some(record) = OAuth2TokenRecord::from_json(&raw) {
                    if record.is_usable_at(now) {
                        return Ok(record.access_token);
                    }
                }
            }
            Err(domain::KeychainError::NotFound) => {}
            Err(error) => return Err(domain::keychain_error_to_app(error)),
        }
        let refresh_token = self.read_refresh_token(&config.id)?;
        let response = self
            .refresh_oauth2_token(config, oauth2, &refresh_token)
            .await?;
        self.store_oauth2_tokens(config, &response, now, false)?;
        Ok(response.access_token)
    }
}
