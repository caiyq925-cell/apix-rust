//! Authentication configuration, OAuth2/JWT extensions, secret references, effective auth
//! inheritance and credential helpers (PKCE, OAuth2 token JSON, HS256 JWT).
//! Pure domain code: no Tauri, React, SQLite, reqwest or IPC DTOs.

use std::collections::BTreeMap;
use std::fmt;

use super::{limits, Timestamp, DEFAULT_MAX_SECRET_ACCOUNT_SEGMENTS, SECRET_REF_PREFIX};

pub const MAX_OAUTH2_URL_BYTES: usize = 2048;
pub const MAX_OAUTH2_CLIENT_ID_BYTES: usize = 256;
pub const MAX_OAUTH2_SCOPE_BYTES: usize = 128;
pub const MAX_OAUTH2_SCOPES: usize = 50;
pub const MAX_OAUTH2_EXTRA_PARAMS: usize = 20;
pub const MAX_OAUTH2_EXTRA_VALUE_BYTES: usize = 1024;
pub const MAX_JWT_CLAIMS_BYTES: usize = 4096;
pub const MAX_JWT_TTL_SECONDS: u32 = 86_400;
pub const MIN_JWT_SIGNING_KEY_BYTES: usize = 32;
pub const MAX_OAUTH2_TOKEN_BYTES: usize = 4096;
pub const MAX_OAUTH2_TOKEN_RESPONSE_BYTES: usize = 64 * 1024;
pub const OAUTH2_TOKEN_TIMEOUT_SECONDS: u64 = 30;
pub const OAUTH2_EXPIRY_SKEW_SECONDS: i64 = 30;
pub const OAUTH2_AUTH_SESSION_TTL_SECONDS: i64 = 600;
pub const MAX_OAUTH2_TOKEN_SCOPE_BYTES: usize = 2048;
pub const MAX_OAUTH2_EXPIRES_IN_SECONDS: u64 = 2_592_000;

/// Stable authentication configuration identity (`auth-<32 lowercase hex>`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AuthId(pub String);

impl AuthId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Authentication configuration identifiers are exactly `auth-` plus 32 lowercase hex digits.
pub fn is_safe_auth_id(value: &str) -> bool {
    let Some(hex) = value.strip_prefix("auth-") else {
        return false;
    };
    hex.len() == 32
        && hex
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretRefError {
    InvalidFormat,
    InvalidAccount,
}

impl fmt::Display for SecretRefError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFormat => {
                formatter.write_str("secret reference must use keychain://apix-rust/<account>")
            }
            Self::InvalidAccount => {
                formatter.write_str("secret account is empty or contains unsafe characters")
            }
        }
    }
}

impl std::error::Error for SecretRefError {}

/// True for a single safe account path segment: ASCII letters, digits, '-' or '_', 1..=64 bytes.
pub fn is_safe_secret_account_segment(segment: &str) -> bool {
    !segment.is_empty()
        && segment.len() <= 64
        && segment
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// True for path-like account identifiers such as `auth/<authId>/token`.
pub fn is_safe_secret_account(account: &str) -> bool {
    if account.is_empty() || account.len() > limits::MAX_SECRET_ACCOUNT_BYTES {
        return false;
    }
    let segments: Vec<&str> = account.split('/').collect();
    !segments.is_empty()
        && segments.len() <= DEFAULT_MAX_SECRET_ACCOUNT_SEGMENTS
        && segments
            .iter()
            .all(|segment| is_safe_secret_account_segment(segment))
}

/// Unique persisted secret reference: `keychain://apix-rust/<account>`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SecretRef {
    account: String,
}

impl SecretRef {
    pub fn from_account(account: &str) -> Result<Self, SecretRefError> {
        if !is_safe_secret_account(account) {
            return Err(SecretRefError::InvalidAccount);
        }
        Ok(Self {
            account: account.to_owned(),
        })
    }

    pub fn parse(raw: &str) -> Result<Self, SecretRefError> {
        let Some(account) = raw.strip_prefix(SECRET_REF_PREFIX) else {
            return Err(SecretRefError::InvalidFormat);
        };
        if raw.len() != SECRET_REF_PREFIX.len() + account.len() {
            return Err(SecretRefError::InvalidFormat);
        }
        Self::from_account(account)
    }

    pub fn account(&self) -> &str {
        &self.account
    }

    pub fn to_uri(&self) -> String {
        format!("{SECRET_REF_PREFIX}{}", self.account)
    }
}

impl fmt::Display for SecretRef {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_uri())
    }
}

impl std::str::FromStr for SecretRef {
    type Err = SecretRefError;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        Self::parse(raw)
    }
}

/// Deterministic account for one legacy authentication configuration secret.
pub fn auth_secret_account(auth_id: &AuthId, auth_type: AuthType) -> String {
    let slot = match auth_type {
        AuthType::Bearer => "token",
        AuthType::Basic => "password",
        AuthType::ApiKey => "apiKey",
        AuthType::OAuth2 => "client-secret",
        AuthType::JwtBearer => "signing-key",
    };
    format!("auth/{}/{slot}", auth_id.as_str())
}

pub fn oauth2_client_secret_account(auth_id: &AuthId) -> String {
    format!("auth/{}/client-secret", auth_id.as_str())
}

pub fn oauth2_access_token_account(auth_id: &AuthId) -> String {
    format!("auth/{}/access-token", auth_id.as_str())
}

pub fn oauth2_refresh_token_account(auth_id: &AuthId) -> String {
    format!("auth/{}/refresh-token", auth_id.as_str())
}

pub fn jwt_signing_key_account(auth_id: &AuthId) -> String {
    format!("auth/{}/signing-key", auth_id.as_str())
}

/// Prefix used for prefix-matched keychain cleanup when an auth configuration is deleted.
pub fn auth_account_prefix(auth_id: &AuthId) -> String {
    format!("auth/{}/", auth_id.as_str())
}

pub fn auth_account_prefix_is_valid(prefix: &str) -> bool {
    let Some(rest) = prefix.strip_prefix("auth/") else {
        return false;
    };
    let Some(id) = rest.strip_suffix('/') else {
        return false;
    };
    is_safe_auth_id(id)
}

pub fn auth_secret_ref(auth_id: &AuthId, auth_type: AuthType) -> SecretRef {
    SecretRef::from_account(&auth_secret_account(auth_id, auth_type))
        .expect("validated auth ids always yield a safe account")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthType {
    Bearer,
    Basic,
    ApiKey,
    OAuth2,
    JwtBearer,
}

impl AuthType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bearer => "bearer",
            Self::Basic => "basic",
            Self::ApiKey => "apiKey",
            Self::OAuth2 => "oauth2",
            Self::JwtBearer => "jwtBearer",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiKeyLocation {
    Header,
    Query,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OAuth2GrantType {
    AuthorizationCode,
    ClientCredentials,
}

impl OAuth2GrantType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AuthorizationCode => "authorizationCode",
            Self::ClientCredentials => "clientCredentials",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenEndpointAuthMethod {
    None,
    ClientSecretBasic,
    ClientSecretPost,
}

impl TokenEndpointAuthMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::ClientSecretBasic => "clientSecretBasic",
            Self::ClientSecretPost => "clientSecretPost",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JwtBearerConfig {
    pub algorithm: String,
    pub key_id: Option<String>,
    pub issuer: Option<String>,
    pub subject: Option<String>,
    pub audience: Option<String>,
    pub ttl_seconds: u32,
    pub claims: BTreeMap<String, serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthParams {
    Bearer {
        token_secret_ref: SecretRef,
    },
    Basic {
        username: String,
        password_secret_ref: SecretRef,
    },
    ApiKey {
        api_key_name: String,
        api_key_location: ApiKeyLocation,
        api_key_value_secret_ref: SecretRef,
    },
    OAuth2 {
        config: OAuth2Config,
        client_secret_ref: Option<SecretRef>,
    },
    JwtBearer {
        config: JwtBearerConfig,
        signing_key_secret_ref: SecretRef,
    },
}

impl AuthParams {
    pub fn auth_type(&self) -> AuthType {
        match self {
            Self::Bearer { .. } => AuthType::Bearer,
            Self::Basic { .. } => AuthType::Basic,
            Self::ApiKey { .. } => AuthType::ApiKey,
            Self::OAuth2 { .. } => AuthType::OAuth2,
            Self::JwtBearer { .. } => AuthType::JwtBearer,
        }
    }

    /// Primary secret reference controlled by `auth_set_secret` / `auth_clear_secret`.
    pub fn secret_ref(&self) -> Option<&SecretRef> {
        match self {
            Self::Bearer { token_secret_ref } => Some(token_secret_ref),
            Self::Basic {
                password_secret_ref,
                ..
            } => Some(password_secret_ref),
            Self::ApiKey {
                api_key_value_secret_ref,
                ..
            } => Some(api_key_value_secret_ref),
            Self::OAuth2 {
                client_secret_ref, ..
            } => client_secret_ref.as_ref(),
            Self::JwtBearer {
                signing_key_secret_ref,
                ..
            } => Some(signing_key_secret_ref),
        }
    }

    /// Header name injected into the request, if this auth type uses a header.
    pub fn injected_header_name(&self) -> Option<&str> {
        match self {
            Self::Bearer { .. }
            | Self::Basic { .. }
            | Self::OAuth2 { .. }
            | Self::JwtBearer { .. } => Some("Authorization"),
            Self::ApiKey {
                api_key_name,
                api_key_location: ApiKeyLocation::Header,
                ..
            } => Some(api_key_name.as_str()),
            Self::ApiKey {
                api_key_location: ApiKeyLocation::Query,
                ..
            } => None,
        }
    }

    pub fn api_key_query_name(&self) -> Option<&str> {
        match self {
            Self::ApiKey {
                api_key_name,
                api_key_location: ApiKeyLocation::Query,
                ..
            } => Some(api_key_name.as_str()),
            _ => None,
        }
    }

    pub fn api_key_header_name(&self) -> Option<&str> {
        match self {
            Self::ApiKey {
                api_key_name,
                api_key_location: ApiKeyLocation::Header,
                ..
            } => Some(api_key_name.as_str()),
            _ => None,
        }
    }

    /// OAuth2 public clients have no client secret and reject `auth_set_secret`.
    pub fn accepts_secret_write(&self) -> bool {
        !matches!(
            self,
            Self::OAuth2 {
                config: OAuth2Config {
                    token_endpoint_auth_method: TokenEndpointAuthMethod::None,
                    ..
                },
                ..
            }
        )
    }

    pub fn oauth2_config(&self) -> Option<&OAuth2Config> {
        match self {
            Self::OAuth2 { config, .. } => Some(config),
            _ => None,
        }
    }

    pub fn jwt_bearer_config(&self) -> Option<&JwtBearerConfig> {
        match self {
            Self::JwtBearer { config, .. } => Some(config),
            _ => None,
        }
    }
}

/// Persisted authentication configuration. Sensitive values never live here: only SecretRefs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthConfig {
    pub id: AuthId,
    pub name: String,
    pub revision: String,
    pub params: AuthParams,
}

impl AuthConfig {
    pub fn auth_type(&self) -> AuthType {
        self.params.auth_type()
    }

    pub fn secret_ref(&self) -> Option<&SecretRef> {
        self.params.secret_ref()
    }
}

/// Non-sensitive auth parameters supplied by the API/UI. SecretRefs are always derived from
/// the configuration id and type, never accepted from callers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthConfigSpec {
    pub auth_type: AuthType,
    pub username: Option<String>,
    pub api_key_name: Option<String>,
    pub api_key_location: Option<ApiKeyLocation>,
    pub oauth2: Option<OAuth2Config>,
    pub jwt_bearer: Option<JwtBearerConfig>,
}

impl AuthConfigSpec {
    pub fn bearer() -> Self {
        Self {
            auth_type: AuthType::Bearer,
            username: None,
            api_key_name: None,
            api_key_location: None,
            oauth2: None,
            jwt_bearer: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthConfigCreate {
    pub name: String,
    pub spec: AuthConfigSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthConfigDraft {
    pub id: AuthId,
    pub name: String,
    pub spec: AuthConfigSpec,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OAuth2TokenStatus {
    pub access_token_configured: bool,
    pub refresh_token_configured: bool,
    pub expires_at: Option<Timestamp>,
}

/// Result of combining a stored auth configuration with its keychain presence status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthConfigView {
    pub config: AuthConfig,
    pub secret_configured: bool,
    pub oauth2_status: Option<OAuth2TokenStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthConfigList {
    pub auth_configs: Vec<AuthConfigView>,
}

/// Non-secret cleanup ledger recorded when keychain deletions fail during auth deletion.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SecretCleanupRecord {
    pub prefixes: Vec<String>,
    pub accounts: Vec<String>,
}

impl SecretCleanupRecord {
    pub fn is_empty(&self) -> bool {
        self.prefixes.is_empty() && self.accounts.is_empty()
    }
}

/// Keychain error categories; messages never carry secret values or platform details.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeychainError {
    NotFound,
    Unavailable,
    Io,
}

/// Port abstraction for secret storage. Execution and application code depend only on this trait;
/// persistence/OS integration lives in adapters (Windows Credential Manager / macOS Keychain).
pub trait KeychainPort: Send + Sync {
    fn set_secret(&self, account: &str, value: &str) -> Result<(), KeychainError>;
    fn get_secret(&self, account: &str) -> Result<String, KeychainError>;
    fn delete_secret(&self, account: &str) -> Result<(), KeychainError>;
    fn list_accounts(&self) -> Result<Vec<String>, KeychainError>;
}

/// Request / folder / collection authentication mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthMode {
    Inherit,
    None,
    Config,
}

impl AuthMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inherit => "inherit",
            Self::None => "none",
            Self::Config => "config",
        }
    }
}

/// One folder/collection auth setting used while resolving the effective authentication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthSetting {
    pub mode: AuthMode,
    pub auth_ref: Option<String>,
}

impl AuthSetting {
    pub fn none() -> Self {
        Self {
            mode: AuthMode::None,
            auth_ref: None,
        }
    }

    pub fn inherit() -> Self {
        Self {
            mode: AuthMode::Inherit,
            auth_ref: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthSource {
    Request,
    Folder,
    Collection,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveAuth {
    pub auth_id: Option<AuthId>,
    pub source: AuthSource,
}

impl EffectiveAuth {
    pub fn none() -> Self {
        Self {
            auth_id: None,
            source: AuthSource::None,
        }
    }
}
