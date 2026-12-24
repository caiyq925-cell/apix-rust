//! Strict YAML shape for `authConfigs/<authId>.yaml` (legacy + OAuth2 + JWT Bearer).

use std::collections::BTreeMap;

use apix_core::domain::{
    error_codes, jwt_signing_key_account, oauth2_client_secret_account, validate_auth_config,
    ApiKeyLocation, AppError, AuthConfig, AuthId, AuthParams, AuthType, JwtBearerConfig,
    OAuth2Config, OAuth2GrantType, SecretRef, TokenEndpointAuthMethod,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum AuthTypeFile {
    Bearer,
    Basic,
    ApiKey,
    #[serde(rename = "oauth2")]
    OAuth2,
    JwtBearer,
}

use AuthTypeFile::*;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum ApiKeyLocationFile {
    Header,
    Query,
}

impl From<ApiKeyLocationFile> for ApiKeyLocation {
    fn from(value: ApiKeyLocationFile) -> Self {
        match value {
            ApiKeyLocationFile::Header => Self::Header,
            ApiKeyLocationFile::Query => Self::Query,
        }
    }
}

impl From<ApiKeyLocation> for ApiKeyLocationFile {
    fn from(value: ApiKeyLocation) -> Self {
        match value {
            ApiKeyLocation::Header => Self::Header,
            ApiKeyLocation::Query => Self::Query,
        }
    }
}

impl From<AuthType> for AuthTypeFile {
    fn from(value: AuthType) -> Self {
        match value {
            AuthType::Bearer => Bearer,
            AuthType::Basic => Basic,
            AuthType::ApiKey => ApiKey,
            AuthType::OAuth2 => OAuth2,
            AuthType::JwtBearer => JwtBearer,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum OAuth2GrantTypeFile {
    AuthorizationCode,
    ClientCredentials,
}

impl From<OAuth2GrantTypeFile> for OAuth2GrantType {
    fn from(value: OAuth2GrantTypeFile) -> Self {
        match value {
            OAuth2GrantTypeFile::AuthorizationCode => Self::AuthorizationCode,
            OAuth2GrantTypeFile::ClientCredentials => Self::ClientCredentials,
        }
    }
}

impl From<OAuth2GrantType> for OAuth2GrantTypeFile {
    fn from(value: OAuth2GrantType) -> Self {
        match value {
            OAuth2GrantType::AuthorizationCode => Self::AuthorizationCode,
            OAuth2GrantType::ClientCredentials => Self::ClientCredentials,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum TokenEndpointAuthMethodFile {
    None,
    ClientSecretBasic,
    ClientSecretPost,
}

impl From<TokenEndpointAuthMethodFile> for TokenEndpointAuthMethod {
    fn from(value: TokenEndpointAuthMethodFile) -> Self {
        match value {
            TokenEndpointAuthMethodFile::None => Self::None,
            TokenEndpointAuthMethodFile::ClientSecretBasic => Self::ClientSecretBasic,
            TokenEndpointAuthMethodFile::ClientSecretPost => Self::ClientSecretPost,
        }
    }
}

impl From<TokenEndpointAuthMethod> for TokenEndpointAuthMethodFile {
    fn from(value: TokenEndpointAuthMethod) -> Self {
        match value {
            TokenEndpointAuthMethod::None => Self::None,
            TokenEndpointAuthMethod::ClientSecretBasic => Self::ClientSecretBasic,
            TokenEndpointAuthMethod::ClientSecretPost => Self::ClientSecretPost,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OAuth2ConfigFile {
    grant_type: OAuth2GrantTypeFile,
    authorization_url: Option<String>,
    token_url: String,
    client_id: String,
    #[serde(default)]
    scopes: Vec<String>,
    redirect_uri: Option<String>,
    token_endpoint_auth_method: TokenEndpointAuthMethodFile,
    #[serde(default)]
    pkce: bool,
    audience: Option<String>,
    #[serde(default)]
    extra_params: BTreeMap<String, String>,
}

impl OAuth2ConfigFile {
    fn from_domain(config: &OAuth2Config) -> Self {
        Self {
            grant_type: config.grant_type.into(),
            authorization_url: config.authorization_url.clone(),
            token_url: config.token_url.clone(),
            client_id: config.client_id.clone(),
            scopes: config.scopes.clone(),
            redirect_uri: config.redirect_uri.clone(),
            token_endpoint_auth_method: config.token_endpoint_auth_method.into(),
            pkce: config.pkce,
            audience: config.audience.clone(),
            extra_params: config.extra_params.clone(),
        }
    }

    fn into_domain(self) -> OAuth2Config {
        OAuth2Config {
            grant_type: self.grant_type.into(),
            authorization_url: self.authorization_url,
            token_url: self.token_url,
            client_id: self.client_id,
            scopes: self.scopes,
            redirect_uri: self.redirect_uri,
            token_endpoint_auth_method: self.token_endpoint_auth_method.into(),
            pkce: self.pkce,
            audience: self.audience,
            extra_params: self.extra_params,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct JwtBearerConfigFile {
    algorithm: String,
    key_id: Option<String>,
    issuer: Option<String>,
    subject: Option<String>,
    audience: Option<String>,
    ttl_seconds: u32,
    #[serde(default)]
    claims: BTreeMap<String, serde_json::Value>,
}

impl JwtBearerConfigFile {
    fn from_domain(config: &JwtBearerConfig) -> Self {
        Self {
            algorithm: config.algorithm.clone(),
            key_id: config.key_id.clone(),
            issuer: config.issuer.clone(),
            subject: config.subject.clone(),
            audience: config.audience.clone(),
            ttl_seconds: config.ttl_seconds,
            claims: config.claims.clone(),
        }
    }

    fn into_domain(self) -> JwtBearerConfig {
        JwtBearerConfig {
            algorithm: self.algorithm,
            key_id: self.key_id,
            issuer: self.issuer,
            subject: self.subject,
            audience: self.audience,
            ttl_seconds: self.ttl_seconds,
            claims: self.claims,
        }
    }
}

/// Persisted authentication configuration. Only SecretRef URIs appear here; plaintext secret
/// values are never written to YAML (unknown fields such as `token`/`password` are rejected).
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct AuthConfigFile {
    format_version: u32,
    pub(super) id: String,
    pub(super) revision: String,
    pub(super) name: String,
    #[serde(rename = "type")]
    pub(super) auth_type: AuthTypeFile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    token_secret_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    password_secret_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    api_key_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    api_key_location: Option<ApiKeyLocationFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    api_key_value_secret_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    oauth2: Option<OAuth2ConfigFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    jwt_bearer: Option<JwtBearerConfigFile>,
}

pub(super) fn invalid_stored_auth() -> AppError {
    AppError::storage("Stored authentication configuration is invalid")
}

impl AuthConfigFile {
    pub(super) fn into_config(self) -> Result<AuthConfig, AppError> {
        if self.format_version != apix_core::domain::limits::WORKSPACE_FORMAT_VERSION {
            return Err(AppError::new(
                error_codes::UNSUPPORTED_FORMAT,
                "Authentication file formatVersion is not supported",
                false,
            ));
        }
        if !apix_core::domain::is_safe_auth_id(&self.id) {
            return Err(AppError::storage(
                "Stored authentication configuration has an invalid id",
            ));
        }
        if self.revision.is_empty() {
            return Err(AppError::storage(
                "Stored authentication configuration has an empty revision",
            ));
        }
        let AuthConfigFile {
            format_version: _,
            id,
            revision,
            name,
            auth_type,
            token_secret_ref,
            username,
            password_secret_ref,
            api_key_name,
            api_key_location,
            api_key_value_secret_ref,
            oauth2,
            jwt_bearer,
        } = self;
        let parse_ref = |raw: Option<String>| -> Result<SecretRef, AppError> {
            let raw = raw.ok_or_else(invalid_stored_auth)?;
            SecretRef::parse(&raw).map_err(|_| invalid_stored_auth())
        };
        let has_api_extras = api_key_name.is_some()
            || api_key_location.is_some()
            || api_key_value_secret_ref.is_some();
        let has_legacy = token_secret_ref.is_some()
            || username.is_some()
            || password_secret_ref.is_some()
            || has_api_extras;
        let auth_id = AuthId(id);
        let params = match auth_type {
            Bearer => {
                if username.is_some()
                    || password_secret_ref.is_some()
                    || has_api_extras
                    || oauth2.is_some()
                    || jwt_bearer.is_some()
                {
                    return Err(invalid_stored_auth());
                }
                AuthParams::Bearer {
                    token_secret_ref: parse_ref(token_secret_ref)?,
                }
            }
            Basic => {
                if token_secret_ref.is_some()
                    || has_api_extras
                    || oauth2.is_some()
                    || jwt_bearer.is_some()
                {
                    return Err(invalid_stored_auth());
                }
                AuthParams::Basic {
                    username: username.ok_or_else(invalid_stored_auth)?,
                    password_secret_ref: parse_ref(password_secret_ref)?,
                }
            }
            ApiKey => {
                if token_secret_ref.is_some()
                    || username.is_some()
                    || password_secret_ref.is_some()
                    || oauth2.is_some()
                    || jwt_bearer.is_some()
                {
                    return Err(invalid_stored_auth());
                }
                AuthParams::ApiKey {
                    api_key_name: api_key_name.ok_or_else(invalid_stored_auth)?,
                    api_key_location: api_key_location.ok_or_else(invalid_stored_auth)?.into(),
                    api_key_value_secret_ref: parse_ref(api_key_value_secret_ref)?,
                }
            }
            OAuth2 => {
                if has_legacy || jwt_bearer.is_some() {
                    return Err(invalid_stored_auth());
                }
                let config = oauth2.ok_or_else(invalid_stored_auth)?.into_domain();
                let client_secret_ref =
                    if config.token_endpoint_auth_method == TokenEndpointAuthMethod::None {
                        None
                    } else {
                        Some(
                            SecretRef::from_account(&oauth2_client_secret_account(&auth_id))
                                .map_err(|_| invalid_stored_auth())?,
                        )
                    };
                AuthParams::OAuth2 {
                    config,
                    client_secret_ref,
                }
            }
            JwtBearer => {
                if has_legacy || oauth2.is_some() {
                    return Err(invalid_stored_auth());
                }
                let config = jwt_bearer.ok_or_else(invalid_stored_auth)?.into_domain();
                AuthParams::JwtBearer {
                    config,
                    signing_key_secret_ref: SecretRef::from_account(&jwt_signing_key_account(
                        &auth_id,
                    ))
                    .map_err(|_| invalid_stored_auth())?,
                }
            }
        };
        let config = AuthConfig {
            id: auth_id,
            name,
            revision,
            params,
        };
        if !validate_auth_config(&config).is_empty() {
            return Err(invalid_stored_auth());
        }
        Ok(config)
    }

    pub(super) fn from_config(config: &AuthConfig) -> Self {
        let mut file = Self {
            format_version: apix_core::domain::limits::WORKSPACE_FORMAT_VERSION,
            id: config.id.0.clone(),
            revision: config.revision.clone(),
            name: config.name.clone(),
            auth_type: config.auth_type().into(),
            token_secret_ref: None,
            username: None,
            password_secret_ref: None,
            api_key_name: None,
            api_key_location: None,
            api_key_value_secret_ref: None,
            oauth2: None,
            jwt_bearer: None,
        };
        match &config.params {
            AuthParams::Bearer { token_secret_ref } => {
                file.token_secret_ref = Some(token_secret_ref.to_uri());
            }
            AuthParams::Basic {
                username,
                password_secret_ref,
            } => {
                file.username = Some(username.clone());
                file.password_secret_ref = Some(password_secret_ref.to_uri());
            }
            AuthParams::ApiKey {
                api_key_name,
                api_key_location,
                api_key_value_secret_ref,
            } => {
                file.api_key_name = Some(api_key_name.clone());
                file.api_key_location = Some((*api_key_location).into());
                file.api_key_value_secret_ref = Some(api_key_value_secret_ref.to_uri());
            }
            AuthParams::OAuth2 { config, .. } => {
                file.oauth2 = Some(OAuth2ConfigFile::from_domain(config));
            }
            AuthParams::JwtBearer { config, .. } => {
                file.jwt_bearer = Some(JwtBearerConfigFile::from_domain(config));
            }
        }
        file
    }
}
