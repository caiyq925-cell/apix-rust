//! Authentication DTOs and conversions (legacy + OAuth2 + JWT Bearer + tree auth).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::UtcTimestamp;
use crate::domain;

pub const AUTH_LIST_COMMAND: &str = "auth_list";
pub const AUTH_CREATE_COMMAND: &str = "auth_create";
pub const AUTH_UPDATE_COMMAND: &str = "auth_update";
pub const AUTH_DELETE_COMMAND: &str = "auth_delete";
pub const AUTH_SET_SECRET_COMMAND: &str = "auth_set_secret";
pub const AUTH_CLEAR_SECRET_COMMAND: &str = "auth_clear_secret";
pub const TREE_AUTH_UPDATE_COMMAND: &str = "tree_auth_update";
pub const AUTH_OAUTH2_BEGIN_COMMAND: &str = "auth_oauth2_begin";
pub const AUTH_OAUTH2_COMPLETE_COMMAND: &str = "auth_oauth2_complete";
pub const AUTH_OAUTH2_ACQUIRE_COMMAND: &str = "auth_oauth2_acquire";
pub const AUTH_OAUTH2_REFRESH_COMMAND: &str = "auth_oauth2_refresh";
pub const AUTH_OAUTH2_CLEAR_COMMAND: &str = "auth_oauth2_clear";
pub const AUTH_REFRESH_FAILED_ERROR_CODE: &str = domain::error_codes::AUTH_REFRESH_FAILED;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AuthType {
    Bearer,
    Basic,
    #[serde(rename = "apiKey")]
    #[ts(rename = "apiKey")]
    ApiKey,
    #[serde(rename = "oauth2")]
    #[ts(rename = "oauth2")]
    OAuth2,
    JwtBearer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ApiKeyLocation {
    Header,
    Query,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum AuthMode {
    Inherit,
    None,
    Config,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TreeAuthNodeKind {
    Collection,
    Folder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum OAuth2GrantType {
    AuthorizationCode,
    ClientCredentials,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TokenEndpointAuthMethod {
    None,
    ClientSecretBasic,
    ClientSecretPost,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OAuth2Config {
    pub grant_type: OAuth2GrantType,
    pub authorization_url: Option<String>,
    pub token_url: String,
    pub client_id: String,
    pub scopes: Vec<String>,
    pub redirect_uri: Option<String>,
    pub token_endpoint_auth_method: TokenEndpointAuthMethod,
    pub pkce: bool,
    pub audience: Option<String>,
    pub extra_params: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct JwtBearerConfig {
    pub algorithm: String,
    pub key_id: Option<String>,
    pub issuer: Option<String>,
    pub subject: Option<String>,
    pub audience: Option<String>,
    pub ttl_seconds: u32,
    pub claims: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthOAuth2Status {
    pub access_token_configured: bool,
    pub refresh_token_configured: bool,
    pub expires_at: Option<UtcTimestamp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthConfig {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub auth_type: AuthType,
    pub revision: String,
    pub token_secret_ref: Option<String>,
    pub username: Option<String>,
    pub password_secret_ref: Option<String>,
    pub api_key_name: Option<String>,
    pub api_key_location: Option<ApiKeyLocation>,
    pub api_key_value_secret_ref: Option<String>,
    pub secret_configured: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub oauth2: Option<OAuth2Config>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub jwt_bearer: Option<JwtBearerConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub oauth2_status: Option<AuthOAuth2Status>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthListResponse {
    pub auth_configs: Vec<AuthConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthCreateParams {
    pub name: String,
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub auth_type: AuthType,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub api_key_name: Option<String>,
    #[serde(default)]
    pub api_key_location: Option<ApiKeyLocation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub oauth2: Option<OAuth2Config>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub jwt_bearer: Option<JwtBearerConfig>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthUpdateParams {
    pub auth_id: String,
    pub name: String,
    #[serde(rename = "type")]
    #[ts(rename = "type")]
    pub auth_type: AuthType,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default)]
    pub api_key_name: Option<String>,
    #[serde(default)]
    pub api_key_location: Option<ApiKeyLocation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub oauth2: Option<OAuth2Config>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub jwt_bearer: Option<JwtBearerConfig>,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthDeleteParams {
    pub auth_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthSetSecretParams {
    pub auth_id: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthClearSecretParams {
    pub auth_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthOAuth2Params {
    pub auth_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthOAuth2CompleteParams {
    pub auth_id: String,
    pub callback_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AuthOAuth2BeginResponse {
    pub auth_url: String,
    pub state: String,
    pub expires_at: UtcTimestamp,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TreeAuthUpdateParams {
    pub collection_id: String,
    pub node_kind: TreeAuthNodeKind,
    #[serde(default)]
    pub node_id: Option<String>,
    pub auth_mode: AuthMode,
    #[serde(default)]
    pub auth_ref: Option<String>,
    pub base_revision: Option<String>,
}

// ---------------------------------------------------------------------------
// Conversions
// ---------------------------------------------------------------------------

impl From<domain::AuthType> for AuthType {
    fn from(value: domain::AuthType) -> Self {
        match value {
            domain::AuthType::Bearer => Self::Bearer,
            domain::AuthType::Basic => Self::Basic,
            domain::AuthType::ApiKey => Self::ApiKey,
            domain::AuthType::OAuth2 => Self::OAuth2,
            domain::AuthType::JwtBearer => Self::JwtBearer,
        }
    }
}

impl From<AuthType> for domain::AuthType {
    fn from(value: AuthType) -> Self {
        match value {
            AuthType::Bearer => Self::Bearer,
            AuthType::Basic => Self::Basic,
            AuthType::ApiKey => Self::ApiKey,
            AuthType::OAuth2 => Self::OAuth2,
            AuthType::JwtBearer => Self::JwtBearer,
        }
    }
}

impl From<domain::ApiKeyLocation> for ApiKeyLocation {
    fn from(value: domain::ApiKeyLocation) -> Self {
        match value {
            domain::ApiKeyLocation::Header => Self::Header,
            domain::ApiKeyLocation::Query => Self::Query,
        }
    }
}

impl From<ApiKeyLocation> for domain::ApiKeyLocation {
    fn from(value: ApiKeyLocation) -> Self {
        match value {
            ApiKeyLocation::Header => Self::Header,
            ApiKeyLocation::Query => Self::Query,
        }
    }
}

impl From<domain::AuthMode> for AuthMode {
    fn from(value: domain::AuthMode) -> Self {
        match value {
            domain::AuthMode::Inherit => Self::Inherit,
            domain::AuthMode::None => Self::None,
            domain::AuthMode::Config => Self::Config,
        }
    }
}

impl From<AuthMode> for domain::AuthMode {
    fn from(value: AuthMode) -> Self {
        match value {
            AuthMode::Inherit => Self::Inherit,
            AuthMode::None => Self::None,
            AuthMode::Config => Self::Config,
        }
    }
}

impl From<domain::OAuth2GrantType> for OAuth2GrantType {
    fn from(value: domain::OAuth2GrantType) -> Self {
        match value {
            domain::OAuth2GrantType::AuthorizationCode => Self::AuthorizationCode,
            domain::OAuth2GrantType::ClientCredentials => Self::ClientCredentials,
        }
    }
}

impl From<OAuth2GrantType> for domain::OAuth2GrantType {
    fn from(value: OAuth2GrantType) -> Self {
        match value {
            OAuth2GrantType::AuthorizationCode => Self::AuthorizationCode,
            OAuth2GrantType::ClientCredentials => Self::ClientCredentials,
        }
    }
}

impl From<domain::TokenEndpointAuthMethod> for TokenEndpointAuthMethod {
    fn from(value: domain::TokenEndpointAuthMethod) -> Self {
        match value {
            domain::TokenEndpointAuthMethod::None => Self::None,
            domain::TokenEndpointAuthMethod::ClientSecretBasic => Self::ClientSecretBasic,
            domain::TokenEndpointAuthMethod::ClientSecretPost => Self::ClientSecretPost,
        }
    }
}

impl From<TokenEndpointAuthMethod> for domain::TokenEndpointAuthMethod {
    fn from(value: TokenEndpointAuthMethod) -> Self {
        match value {
            TokenEndpointAuthMethod::None => Self::None,
            TokenEndpointAuthMethod::ClientSecretBasic => Self::ClientSecretBasic,
            TokenEndpointAuthMethod::ClientSecretPost => Self::ClientSecretPost,
        }
    }
}

impl From<domain::OAuth2Config> for OAuth2Config {
    fn from(value: domain::OAuth2Config) -> Self {
        Self {
            grant_type: value.grant_type.into(),
            authorization_url: value.authorization_url,
            token_url: value.token_url,
            client_id: value.client_id,
            scopes: value.scopes,
            redirect_uri: value.redirect_uri,
            token_endpoint_auth_method: value.token_endpoint_auth_method.into(),
            pkce: value.pkce,
            audience: value.audience,
            extra_params: value.extra_params,
        }
    }
}

impl From<OAuth2Config> for domain::OAuth2Config {
    fn from(value: OAuth2Config) -> Self {
        Self {
            grant_type: value.grant_type.into(),
            authorization_url: value.authorization_url,
            token_url: value.token_url,
            client_id: value.client_id,
            scopes: value.scopes,
            redirect_uri: value.redirect_uri,
            token_endpoint_auth_method: value.token_endpoint_auth_method.into(),
            pkce: value.pkce,
            audience: value.audience,
            extra_params: value.extra_params,
        }
    }
}

impl From<domain::JwtBearerConfig> for JwtBearerConfig {
    fn from(value: domain::JwtBearerConfig) -> Self {
        Self {
            algorithm: value.algorithm,
            key_id: value.key_id,
            issuer: value.issuer,
            subject: value.subject,
            audience: value.audience,
            ttl_seconds: value.ttl_seconds,
            claims: value.claims,
        }
    }
}

impl From<JwtBearerConfig> for domain::JwtBearerConfig {
    fn from(value: JwtBearerConfig) -> Self {
        Self {
            algorithm: value.algorithm,
            key_id: value.key_id,
            issuer: value.issuer,
            subject: value.subject,
            audience: value.audience,
            ttl_seconds: value.ttl_seconds,
            claims: value.claims,
        }
    }
}

impl From<domain::OAuth2TokenStatus> for AuthOAuth2Status {
    fn from(value: domain::OAuth2TokenStatus) -> Self {
        Self {
            access_token_configured: value.access_token_configured,
            refresh_token_configured: value.refresh_token_configured,
            expires_at: value.expires_at.map(Into::into),
        }
    }
}

impl From<domain::AuthConfigView> for AuthConfig {
    fn from(value: domain::AuthConfigView) -> Self {
        let config = value.config;
        let mut dto = Self {
            id: config.id.0,
            name: config.name,
            auth_type: config.params.auth_type().into(),
            revision: config.revision,
            token_secret_ref: None,
            username: None,
            password_secret_ref: None,
            api_key_name: None,
            api_key_location: None,
            api_key_value_secret_ref: None,
            secret_configured: value.secret_configured,
            oauth2: None,
            jwt_bearer: None,
            oauth2_status: value.oauth2_status.map(Into::into),
        };
        match config.params {
            domain::AuthParams::Bearer { token_secret_ref } => {
                dto.token_secret_ref = Some(token_secret_ref.to_uri());
            }
            domain::AuthParams::Basic {
                username,
                password_secret_ref,
            } => {
                dto.username = Some(username);
                dto.password_secret_ref = Some(password_secret_ref.to_uri());
            }
            domain::AuthParams::ApiKey {
                api_key_name,
                api_key_location,
                api_key_value_secret_ref,
            } => {
                dto.api_key_name = Some(api_key_name);
                dto.api_key_location = Some(api_key_location.into());
                dto.api_key_value_secret_ref = Some(api_key_value_secret_ref.to_uri());
            }
            domain::AuthParams::OAuth2 { config, .. } => {
                dto.oauth2 = Some(config.into());
            }
            domain::AuthParams::JwtBearer { config, .. } => {
                dto.jwt_bearer = Some(config.into());
            }
        }
        dto
    }
}

/// Converts an auth configuration DTO back to the domain model while enforcing type/field
/// mutual exclusion and canonical SecretRef ownership.
impl TryFrom<AuthConfig> for domain::AuthConfigView {
    type Error = domain::AppError;

    fn try_from(value: AuthConfig) -> Result<Self, Self::Error> {
        let AuthConfig {
            id,
            name,
            auth_type,
            revision,
            token_secret_ref,
            username,
            password_secret_ref,
            api_key_name,
            api_key_location,
            api_key_value_secret_ref,
            secret_configured,
            oauth2,
            jwt_bearer,
            oauth2_status,
        } = value;
        let id = domain::AuthId(id);
        let auth_type: domain::AuthType = auth_type.into();
        let validation_error = |field: &str, message: &str| {
            domain::AppError::validation(
                "Authentication validation failed",
                vec![domain::FieldIssue::new(field, message)],
            )
        };
        let parse_ref = |raw: Option<String>| -> Result<domain::SecretRef, domain::AppError> {
            match raw {
                Some(raw) => domain::SecretRef::parse(&raw)
                    .map_err(|_| validation_error("secretRef", "Invalid secret reference")),
                None => Err(validation_error(
                    "secretRef",
                    "Secret reference is required",
                )),
            }
        };
        let legacy_present = token_secret_ref.is_some()
            || username.is_some()
            || password_secret_ref.is_some()
            || api_key_name.is_some()
            || api_key_location.is_some()
            || api_key_value_secret_ref.is_some();
        let params = match auth_type {
            domain::AuthType::Bearer => {
                let extra = username.is_some()
                    || password_secret_ref.is_some()
                    || api_key_name.is_some()
                    || api_key_location.is_some()
                    || api_key_value_secret_ref.is_some()
                    || oauth2.is_some()
                    || jwt_bearer.is_some();
                if extra {
                    return Err(validation_error(
                        "type",
                        "Authentication type and fields are mutually exclusive",
                    ));
                }
                domain::AuthParams::Bearer {
                    token_secret_ref: parse_ref(token_secret_ref)?,
                }
            }
            domain::AuthType::Basic => {
                let extra = token_secret_ref.is_some()
                    || api_key_name.is_some()
                    || api_key_location.is_some()
                    || api_key_value_secret_ref.is_some()
                    || oauth2.is_some()
                    || jwt_bearer.is_some();
                if extra {
                    return Err(validation_error(
                        "type",
                        "Authentication type and fields are mutually exclusive",
                    ));
                }
                domain::AuthParams::Basic {
                    username: username.unwrap_or_default(),
                    password_secret_ref: parse_ref(password_secret_ref)?,
                }
            }
            domain::AuthType::ApiKey => {
                let extra = token_secret_ref.is_some()
                    || username.is_some()
                    || password_secret_ref.is_some()
                    || oauth2.is_some()
                    || jwt_bearer.is_some();
                if extra {
                    return Err(validation_error(
                        "type",
                        "Authentication type and fields are mutually exclusive",
                    ));
                }
                let location = api_key_location.ok_or_else(|| {
                    validation_error(
                        "apiKeyLocation",
                        "apiKeyLocation is required for apiKey authentication",
                    )
                })?;
                domain::AuthParams::ApiKey {
                    api_key_name: api_key_name.unwrap_or_default(),
                    api_key_location: location.into(),
                    api_key_value_secret_ref: parse_ref(api_key_value_secret_ref)?,
                }
            }
            domain::AuthType::OAuth2 => {
                if legacy_present || jwt_bearer.is_some() {
                    return Err(validation_error(
                        "type",
                        "Authentication type and fields are mutually exclusive",
                    ));
                }
                let config = oauth2.ok_or_else(|| {
                    validation_error("oauth2", "oauth2 configuration is required")
                })?;
                let config: domain::OAuth2Config = config.into();
                let client_secret_ref = if config.token_endpoint_auth_method
                    == domain::TokenEndpointAuthMethod::None
                {
                    None
                } else {
                    Some(
                        domain::SecretRef::from_account(&domain::oauth2_client_secret_account(&id))
                            .map_err(|_| {
                                validation_error("secretRef", "Invalid secret reference")
                            })?,
                    )
                };
                domain::AuthParams::OAuth2 {
                    config,
                    client_secret_ref,
                }
            }
            domain::AuthType::JwtBearer => {
                if legacy_present || oauth2.is_some() {
                    return Err(validation_error(
                        "type",
                        "Authentication type and fields are mutually exclusive",
                    ));
                }
                let config = jwt_bearer.ok_or_else(|| {
                    validation_error("jwtBearer", "jwtBearer configuration is required")
                })?;
                domain::AuthParams::JwtBearer {
                    config: config.into(),
                    signing_key_secret_ref: domain::SecretRef::from_account(
                        &domain::jwt_signing_key_account(&id),
                    )
                    .map_err(|_| validation_error("secretRef", "Invalid secret reference"))?,
                }
            }
        };
        let config = domain::AuthConfig {
            id,
            name,
            revision,
            params,
        };
        let issues = domain::validate_auth_config(&config);
        if !issues.is_empty() {
            return Err(domain::AppError::validation(
                "Authentication validation failed",
                issues,
            ));
        }
        Ok(domain::AuthConfigView {
            config,
            secret_configured,
            oauth2_status: oauth2_status.map(|status| domain::OAuth2TokenStatus {
                access_token_configured: status.access_token_configured,
                refresh_token_configured: status.refresh_token_configured,
                expires_at: status.expires_at.map(Into::into),
            }),
        })
    }
}

impl From<domain::AuthConfigList> for AuthListResponse {
    fn from(value: domain::AuthConfigList) -> Self {
        Self {
            auth_configs: value.auth_configs.into_iter().map(Into::into).collect(),
        }
    }
}

fn spec_from_params(
    auth_type: AuthType,
    username: Option<String>,
    api_key_name: Option<String>,
    api_key_location: Option<ApiKeyLocation>,
    oauth2: Option<OAuth2Config>,
    jwt_bearer: Option<JwtBearerConfig>,
) -> domain::AuthConfigSpec {
    domain::AuthConfigSpec {
        auth_type: auth_type.into(),
        username,
        api_key_name,
        api_key_location: api_key_location.map(Into::into),
        oauth2: oauth2.map(Into::into),
        jwt_bearer: jwt_bearer.map(Into::into),
    }
}

impl From<AuthCreateParams> for domain::AuthConfigCreate {
    fn from(value: AuthCreateParams) -> Self {
        Self {
            name: value.name,
            spec: spec_from_params(
                value.auth_type,
                value.username,
                value.api_key_name,
                value.api_key_location,
                value.oauth2,
                value.jwt_bearer,
            ),
        }
    }
}

impl From<AuthUpdateParams> for domain::AuthConfigDraft {
    fn from(value: AuthUpdateParams) -> Self {
        Self {
            id: domain::AuthId(value.auth_id),
            name: value.name,
            spec: spec_from_params(
                value.auth_type,
                value.username,
                value.api_key_name,
                value.api_key_location,
                value.oauth2,
                value.jwt_bearer,
            ),
            base_revision: value.base_revision,
        }
    }
}

impl From<TreeAuthUpdateParams> for domain::TreeAuthUpdate {
    fn from(value: TreeAuthUpdateParams) -> Self {
        Self {
            collection_id: value.collection_id,
            node_kind: match value.node_kind {
                TreeAuthNodeKind::Collection => "collection".to_owned(),
                TreeAuthNodeKind::Folder => "folder".to_owned(),
            },
            node_id: value.node_id,
            auth_mode: value.auth_mode.into(),
            auth_ref: value.auth_ref,
            base_revision: value.base_revision,
        }
    }
}

impl From<domain::OAuth2BeginResult> for AuthOAuth2BeginResponse {
    fn from(value: domain::OAuth2BeginResult) -> Self {
        Self {
            auth_url: value.auth_url,
            state: value.state,
            expires_at: value.expires_at.into(),
        }
    }
}
