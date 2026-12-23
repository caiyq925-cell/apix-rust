//! Pure request, execution, history and error vocabulary.
//! This module has no dependency on Tauri, React, SQLite, reqwest or IPC DTOs.

use std::collections::BTreeMap;
use std::fmt;

use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};
use url::Url;

/// Bounded, explicit limits shared by application, adapters, UI and tests.
pub mod limits {
    pub const WORKSPACE_FORMAT_VERSION: u32 = 1;
    pub const PREVIEW_LIMIT_BYTES: usize = 64 * 1024;
    pub const PREVIEW_EVENT_MAX_BYTES: usize = 16 * 1024;
    pub const PROGRESS_STEP_BYTES: u64 = 32 * 1024;
    pub const PROGRESS_INTERVAL_MS: u64 = 100;
    pub const BODY_PAGE_MAX_BYTES: u64 = 64 * 1024;
    pub const DEFAULT_HISTORY_PAGE_SIZE: u32 = 20;
    pub const MAX_HISTORY_PAGE_SIZE: u32 = 50;
    pub const DEFAULT_TIMEOUT_MS: u64 = 30_000;
    pub const MIN_TIMEOUT_MS: u64 = 1;
    pub const MAX_TIMEOUT_MS: u64 = 300_000;
    pub const MAX_URL_BYTES: usize = 8 * 1024;
    pub const MAX_HEADERS: usize = 256;
    pub const MAX_METHOD_BYTES: usize = 16;
    pub const MAX_ENVIRONMENT_NAME_BYTES: usize = 128;
    pub const MAX_VARIABLE_NAME_BYTES: usize = 64;
    pub const MAX_AUTH_NAME_BYTES: usize = 128;
    pub const MAX_AUTH_USERNAME_BYTES: usize = 256;
    pub const MAX_API_KEY_NAME_BYTES: usize = 128;
    pub const MAX_SECRET_VALUE_BYTES: usize = 4096;
    pub const MAX_SECRET_ACCOUNT_BYTES: usize = 160;
    pub const MAX_COLLECTION_NODES: usize = 5000;
    pub const MAX_FOLDER_DEPTH: usize = 8;
    pub const MAX_COLLECTION_NAME_BYTES: usize = 128;
    pub const MAX_FOLDER_NAME_BYTES: usize = 128;
    pub const MAX_REQUEST_NAME_BYTES: usize = 128;
    pub const MAX_EXAMPLES_PER_REQUEST: usize = 200;
    pub const MAX_EXAMPLE_NAME_BYTES: usize = 128;
    pub const MAX_EXAMPLE_RESPONSE_BODY_BYTES: usize = 262_144;
    pub const MAX_RESPONSE_HEADER_BYTES: usize = 64 * 1024;
    pub const MAX_PATH_PARAMS: usize = 64;
    pub const MAX_PATH_PARAM_VALUE_BYTES: usize = 2048;
    pub const MAX_MULTIPART_FIELDS: usize = 32;
    pub const MAX_MULTIPART_TEXT_BYTES: usize = 65536;
    pub const MAX_MULTIPART_FILE_BYTES: usize = 2 * 1024 * 1024;
    pub const MAX_MULTIPART_TOTAL_FILE_BYTES: usize = 4 * 1024 * 1024;
    pub const MAX_BINARY_BODY_BYTES: usize = 2 * 1024 * 1024;
    pub const MAX_FILE_NAME_BYTES: usize = 255;
    pub const MAX_GRAPHQL_VARIABLES_BYTES: usize = 262_144;
    pub const MAX_GRAPHQL_OPERATION_NAME_BYTES: usize = 128;
    pub const MAX_MULTIPART_KEY_BYTES: usize = 128;
}

pub mod error_codes {
    pub const INVALID_INPUT: &str = "INVALID_INPUT";
    pub const SAVE_CONFLICT: &str = "SAVE_CONFLICT";
    pub const REQUEST_NOT_FOUND: &str = "REQUEST_NOT_FOUND";
    pub const EXECUTION_NOT_FOUND: &str = "EXECUTION_NOT_FOUND";
    pub const BODY_NOT_AVAILABLE: &str = "BODY_NOT_AVAILABLE";
    pub const RANGE_OUT_OF_BOUNDS: &str = "RANGE_OUT_OF_BOUNDS";
    pub const STORAGE_ERROR: &str = "STORAGE_ERROR";
    pub const UNSUPPORTED_FORMAT: &str = "UNSUPPORTED_FORMAT";
    pub const WORKSPACE_LOCKED: &str = "WORKSPACE_LOCKED";
    pub const TIMEOUT: &str = "TIMEOUT";
    pub const CONNECT_FAILED: &str = "CONNECT_FAILED";
    pub const TRANSPORT_ERROR: &str = "TRANSPORT_ERROR";
    pub const TLS_ERROR: &str = "TLS_ERROR";
    pub const CANCELLED: &str = "CANCELLED";
    pub const ENVIRONMENT_NOT_FOUND: &str = "ENVIRONMENT_NOT_FOUND";
    pub const VARIABLE_UNRESOLVED: &str = "VARIABLE_UNRESOLVED";
    pub const AUTH_NOT_FOUND: &str = "AUTH_NOT_FOUND";
    pub const KEYCHAIN_UNAVAILABLE: &str = "KEYCHAIN_UNAVAILABLE";
    pub const SECRET_NOT_FOUND: &str = "SECRET_NOT_FOUND";
    pub const COLLECTION_NOT_FOUND: &str = "COLLECTION_NOT_FOUND";
    pub const FOLDER_NOT_FOUND: &str = "FOLDER_NOT_FOUND";
    pub const EXAMPLE_NOT_FOUND: &str = "EXAMPLE_NOT_FOUND";
}

/// Fixed OS keychain coordinates. SecretRef is the only persisted representation.
pub const KEYCHAIN_SERVICE: &str = "apix-rust";
pub const SECRET_REF_PREFIX: &str = "keychain://apix-rust/";
pub const AUTH_HEADER_CONFLICT_MESSAGE: &str = "Header conflicts with authentication";
pub const DEFAULT_MAX_SECRET_ACCOUNT_SEGMENTS: usize = 8;

/// Stable object identity stored as text, never derived from a filesystem path.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RequestId(pub String);

impl RequestId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ExecutionId(pub String);

impl ExecutionId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Stable environment identity (`env-<32 hex>`), never derived from a filesystem path.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EnvironmentId(pub String);

impl EnvironmentId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Variable value kind for environment variables: plaintext stored in YAML, or a secret whose
/// plaintext lives only in the OS keychain and is referenced through a derived `SecretRef`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnvironmentVariableKind {
    Plain,
    Secret,
}

/// One environment variable row. `plain` rows carry `value` and never `secret_ref`; `secret` rows
/// carry `secret_ref` and never `value` (mutual exclusion is validated).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentVariable {
    pub key: String,
    pub enabled: bool,
    pub value_kind: EnvironmentVariableKind,
    pub value: Option<String>,
    pub secret_ref: Option<SecretRef>,
}

impl EnvironmentVariable {
    pub fn plain(key: impl Into<String>, value: impl Into<String>, enabled: bool) -> Self {
        Self {
            key: key.into(),
            enabled,
            value_kind: EnvironmentVariableKind::Plain,
            value: Some(value.into()),
            secret_ref: None,
        }
    }

    pub fn secret(key: impl Into<String>, secret_ref: SecretRef, enabled: bool) -> Self {
        Self {
            key: key.into(),
            enabled,
            value_kind: EnvironmentVariableKind::Secret,
            value: None,
            secret_ref: Some(secret_ref),
        }
    }
}

/// Environment-level variables; secret rows hold only a `SecretRef`, never plaintext.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Environment {
    pub id: EnvironmentId,
    pub name: String,
    pub revision: String,
    pub variables: Vec<EnvironmentVariable>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentDraft {
    pub id: EnvironmentId,
    pub name: String,
    pub variables: Vec<EnvironmentVariable>,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentList {
    pub environments: Vec<Environment>,
    pub active_environment_id: Option<EnvironmentId>,
}

/// Environment variable paired with its non-sensitive keychain presence flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentVariableView {
    pub variable: EnvironmentVariable,
    pub secret_configured: bool,
}

/// Environment view returned by the application layer; secret plaintext is never included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentView {
    pub id: EnvironmentId,
    pub name: String,
    pub revision: String,
    pub variables: Vec<EnvironmentVariableView>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentListView {
    pub environments: Vec<EnvironmentView>,
    pub active_environment_id: Option<EnvironmentId>,
}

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
/// Slashes separate non-empty safe segments; empty segments, dot segments, backslashes,
/// percent-encoding, query/fragment characters, whitespace and control characters are rejected.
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
/// The service is fixed to `apix-rust`; only the validated account is stored internally.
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

/// Deterministic account for one authentication configuration secret.
pub fn auth_secret_account(auth_id: &AuthId, auth_type: AuthType) -> String {
    let slot = match auth_type {
        AuthType::Bearer => "token",
        AuthType::Basic => "password",
        AuthType::ApiKey => "apiKey",
    };
    format!("auth/{}/{slot}", auth_id.as_str())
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

/// Prefix used for prefix-matched keychain cleanup when an environment is deleted.
pub fn env_secret_account_prefix(env_id: &EnvironmentId) -> String {
    format!("env/{}/", env_id.as_str())
}

/// True for an environment cleanup prefix of the form `env/<envId>/`.
pub fn env_secret_account_prefix_is_valid(prefix: &str) -> bool {
    let Some(rest) = prefix.strip_prefix("env/") else {
        return false;
    };
    let Some(id) = rest.strip_suffix('/') else {
        return false;
    };
    is_safe_environment_id(id)
}

/// True for any cleanup-ledger prefix this application can write: auth or environment.
pub fn secret_account_prefix_is_valid(prefix: &str) -> bool {
    auth_account_prefix_is_valid(prefix) || env_secret_account_prefix_is_valid(prefix)
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Pure-std SHA-256 used to derive stable, collision-resistant keychain segments for variable
/// names outside the keychain account charset. No extra dependency is introduced.
fn sha256_hex(data: &[u8]) -> String {
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.chunks_exact(64) {
        let mut words = [0u32; 64];
        for (index, word) in words.iter_mut().take(16).enumerate() {
            let base = index * 4;
            *word = u32::from_be_bytes([
                chunk[base],
                chunk[base + 1],
                chunk[base + 2],
                chunk[base + 3],
            ]);
        }
        for index in 16..64 {
            let s0 = words[index - 15].rotate_right(7)
                ^ words[index - 15].rotate_right(18)
                ^ (words[index - 15] >> 3);
            let s1 = words[index - 2].rotate_right(17)
                ^ words[index - 2].rotate_right(19)
                ^ (words[index - 2] >> 10);
            words[index] = words[index - 16]
                .wrapping_add(s0)
                .wrapping_add(words[index - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for index in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[index])
                .wrapping_add(words[index]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
        state[4] = state[4].wrapping_add(e);
        state[5] = state[5].wrapping_add(f);
        state[6] = state[6].wrapping_add(g);
        state[7] = state[7].wrapping_add(h);
    }
    let mut output = String::with_capacity(64);
    for word in state {
        output.push_str(&format!("{word:08x}"));
    }
    output
}

const HASHED_ENV_KEY_PREFIX: &str = "sha256-";

/// Normalized account segment for one environment variable name.
/// - Variable names already inside the account charset (ASCII letters/digits/`-`/`_`, 1..=64
///   bytes, and not starting with the reserved `sha256-` prefix) are used verbatim (reversible).
/// - Any other name (Unicode/CJK/other symbols, over-long names, or `sha256-`-prefixed names)
///   maps to `sha256-<first 32 hex of SHA-256(envId || 0x00 || key bytes)>`. Direct names never
///   start with `sha256-`, so the two namespaces cannot collide; hashed names are one-way but
///   deterministic and stable across runs/platforms.
pub fn normalize_env_variable_key(env_id: &EnvironmentId, key: &str) -> String {
    if is_safe_secret_account_segment(key) && !key.starts_with(HASHED_ENV_KEY_PREFIX) {
        return key.to_owned();
    }
    let mut input = Vec::with_capacity(env_id.as_str().len() + 1 + key.len());
    input.extend_from_slice(env_id.as_str().as_bytes());
    input.push(0);
    input.extend_from_slice(key.as_bytes());
    let digest = sha256_hex(&input);
    format!("{HASHED_ENV_KEY_PREFIX}{}", &digest[..32])
}

/// Deterministic secret account for one environment variable: `env/<envId>/<normalizedKey>`.
pub fn env_secret_account(env_id: &EnvironmentId, key: &str) -> Option<String> {
    if !is_safe_environment_id(env_id.as_str()) || key.is_empty() {
        return None;
    }
    Some(format!(
        "env/{}/{}",
        env_id.as_str(),
        normalize_env_variable_key(env_id, key)
    ))
}

/// Deterministic SecretRef derived server-side for one secret environment variable.
pub fn build_secret_ref(env_id: &EnvironmentId, key: &str) -> Result<SecretRef, SecretRefError> {
    let Some(account) = env_secret_account(env_id, key) else {
        return Err(SecretRefError::InvalidAccount);
    };
    SecretRef::from_account(&account)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthType {
    Bearer,
    Basic,
    ApiKey,
}

impl AuthType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Bearer => "bearer",
            Self::Basic => "basic",
            Self::ApiKey => "apiKey",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiKeyLocation {
    Header,
    Query,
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
}

impl AuthParams {
    pub fn auth_type(&self) -> AuthType {
        match self {
            Self::Bearer { .. } => AuthType::Bearer,
            Self::Basic { .. } => AuthType::Basic,
            Self::ApiKey { .. } => AuthType::ApiKey,
        }
    }

    pub fn secret_ref(&self) -> &SecretRef {
        match self {
            Self::Bearer { token_secret_ref } => token_secret_ref,
            Self::Basic {
                password_secret_ref,
                ..
            } => password_secret_ref,
            Self::ApiKey {
                api_key_value_secret_ref,
                ..
            } => api_key_value_secret_ref,
        }
    }

    /// Header name injected into the request, if this auth type uses a header.
    pub fn injected_header_name(&self) -> Option<&str> {
        match self {
            Self::Bearer { .. } | Self::Basic { .. } => Some("Authorization"),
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

    pub fn secret_ref(&self) -> &SecretRef {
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
}

impl AuthConfigSpec {
    pub fn bearer() -> Self {
        Self {
            auth_type: AuthType::Bearer,
            username: None,
            api_key_name: None,
            api_key_location: None,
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

/// Result of combining a stored auth configuration with its keychain presence status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthConfigView {
    pub config: AuthConfig,
    pub secret_configured: bool,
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

/// Pipeline stages in their agreed order; no stage executes user scripts in M0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionStage {
    Validate,
    Resolve,
    Policy,
    Snapshot,
    PreHookDisabled,
    Transport,
    StreamAndPersist,
    PostHookDisabled,
    Result,
}

/// A local file/object identifier must never be usable as a path traversal.
pub fn is_safe_local_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// Environment IDs share the safe-local-ID grammar and require the `env-` prefix.
pub fn is_safe_environment_id(value: &str) -> bool {
    is_safe_local_id(value) && value.starts_with("env-") && value.len() > 4
}

/// Environment names are single-line, trimmed, 1..=128 bytes and contain no control characters.
pub fn is_valid_environment_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= limits::MAX_ENVIRONMENT_NAME_BYTES
        && name.trim() == name
        && !name.chars().any(char::is_control)
}

/// Variable names used by `{{name}}` and enabled environment variable rows:
/// ASCII letter or `_` first, then ASCII letters/digits/`_`, max 64 bytes.
pub fn is_valid_variable_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if name.len() > limits::MAX_VARIABLE_NAME_BYTES {
        return false;
    }
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// Unified domain time: always normalized to UTC and formatted as RFC 3339.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(OffsetDateTime);

impl Timestamp {
    pub fn from_utc(value: OffsetDateTime) -> Self {
        Self(value.to_offset(UtcOffset::UTC))
    }

    pub fn parse_rfc3339(raw: &str) -> Result<Self, TimestampError> {
        let parsed = OffsetDateTime::parse(raw, &Rfc3339).map_err(|_| TimestampError)?;
        Ok(Self::from_utc(parsed))
    }

    pub fn to_rfc3339(&self) -> String {
        self.0
            .format(&Rfc3339)
            .expect("a UTC offset datetime always formats as RFC 3339")
    }
}

impl fmt::Display for Timestamp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_rfc3339())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimestampError;

impl fmt::Display for TimestampError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("timestamp must be a valid RFC 3339 date-time with an explicit offset")
    }
}

impl std::error::Error for TimestampError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    None,
    Json,
    Raw,
    FormUrlEncoded,
    Xml,
    Binary,
    Graphql,
    FormData,
}

/// Supported HTTP request methods. Persisted request methods are canonical uppercase.
pub const SUPPORTED_METHODS: [&str; 7] =
    ["GET", "POST", "PUT", "DELETE", "PATCH", "HEAD", "OPTIONS"];

pub const JSON_MEDIA_TYPE: &str = "application/json";
pub const FORM_URLENCODED_MEDIA_TYPE: &str = "application/x-www-form-urlencoded";
pub const XML_MEDIA_TYPE: &str = "application/xml; charset=utf-8";
pub const BINARY_MEDIA_TYPE: &str = "application/octet-stream";
pub const MULTIPART_MEDIA_TYPE: &str = "multipart/form-data";
/// Default environment created for new workspaces and legacy workspaces without environment fields.
pub const DEFAULT_ENVIRONMENT_ID: &str = "env-default";

/// Canonical method representation: HTTP method names are always uppercased.
pub fn normalize_method(raw: &str) -> String {
    raw.to_ascii_uppercase()
}

/// Method validation is case-insensitive against the fixed seven-method whitelist.
pub fn is_supported_method(raw: &str) -> bool {
    let normalized = normalize_method(raw);
    SUPPORTED_METHODS.contains(&normalized.as_str())
}

/// Media type comparison ignores parameters (for example `; charset=utf-8`) and case.
pub fn media_type_of(value: &str) -> &str {
    value.split(';').next().unwrap_or_default().trim()
}

pub fn is_form_urlencoded_content_type(value: &str) -> bool {
    media_type_of(value).eq_ignore_ascii_case(FORM_URLENCODED_MEDIA_TYPE)
}

/// Encodes enabled form rows using W3C application/x-www-form-urlencoded rules:
/// spaces become `+`, other octets are UTF-8 percent-encoded, row order and duplicate keys
/// are preserved, and disabled rows are skipped. An empty form encodes to an empty string.
pub fn encode_form_fields(fields: &[KeyValue]) -> String {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    for field in fields.iter().filter(|field| field.enabled) {
        serializer.append_pair(&field.key, &field.value);
    }
    serializer.finish()
}

pub fn is_valid_path_param_key(raw: &str) -> bool {
    let mut chars = raw.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

const WINDOWS_RESERVED_FILE_STEMS: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Single safe file name (no path separators, control characters, Windows-reserved characters or
/// Windows device names). The checked value is trimmed; callers persist the trimmed name.
pub fn is_valid_single_file_name(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > limits::MAX_FILE_NAME_BYTES {
        return false;
    }
    if trimmed == "." || trimmed == ".." || trimmed.ends_with('.') {
        return false;
    }
    if trimmed.chars().any(char::is_control)
        || trimmed.bytes().any(|byte| {
            matches!(
                byte,
                b'/' | b'\\' | b'<' | b'>' | b':' | b'"' | b'|' | b'?' | b'*'
            )
        })
    {
        return false;
    }
    let stem = trimmed
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    !WINDOWS_RESERVED_FILE_STEMS.contains(&stem.as_str())
}

/// RFC-style media type check: `type/subtype` tokens with printable, control-free parameters.
pub fn is_valid_media_type(raw: &str) -> bool {
    if raw.is_empty() || raw.trim() != raw || raw.chars().any(char::is_control) {
        return false;
    }
    let mut parts = raw.split(';');
    let essence = parts.next().unwrap_or_default().trim();
    let Some((top, sub)) = essence.split_once('/') else {
        return false;
    };
    if !is_valid_header_name(top) || !is_valid_header_name(sub) {
        return false;
    }
    parts.all(|parameter| {
        let parameter = parameter.trim();
        !parameter.is_empty() && !parameter.chars().any(char::is_control) && parameter.contains('=')
    })
}

pub fn is_multipart_form_content_type(value: &str) -> bool {
    media_type_of(value).eq_ignore_ascii_case(MULTIPART_MEDIA_TYPE)
}

/// Strict standard Base64 decoder: rejects non-alphabet characters, missing/incorrect padding,
/// whitespace and non-canonical trailing bits.
pub fn decode_base64_strict(raw: &str) -> Option<Vec<u8>> {
    use base64::Engine as _;
    let engine = base64::engine::general_purpose::STANDARD;
    let decoded = engine.decode(raw).ok()?;
    if engine.encode(&decoded) != raw {
        return None;
    }
    Some(decoded)
}

/// Percent-encodes a UTF-8 path segment value (unreserved characters remain literal).
pub fn encode_path_segment(value: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut output = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            output.push(*byte as char);
        } else {
            output.push('%');
            output.push(HEX[(byte >> 4) as usize] as char);
            output.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
    output
}

fn split_url_path(raw_url: &str) -> Option<(&str, &str, &str)> {
    let before_suffix = raw_url.split(['?', '#']).next().unwrap_or(raw_url);
    let scheme_start = before_suffix.find("://")? + 3;
    let after_scheme = &before_suffix[scheme_start..];
    let path_index = after_scheme.find('/')?;
    let absolute_path_index = scheme_start + path_index;
    let path_and_suffix = &raw_url[absolute_path_index..];
    let suffix_index = path_and_suffix
        .find(['?', '#'])
        .unwrap_or(path_and_suffix.len());
    let path = &path_and_suffix[..suffix_index];
    let suffix = &path_and_suffix[suffix_index..];
    Some((&raw_url[..absolute_path_index], path, suffix))
}

/// Extracts unique path placeholders (`:name` and `{name}`) from the URL path only. Scheme,
/// host, port, query, fragment and `{{envVar}}` sequences are not scanned.
pub fn extract_path_placeholders(raw_url: &str) -> Vec<String> {
    let Some((_prefix, path, _suffix)) = split_url_path(raw_url) else {
        return Vec::new();
    };
    let bytes = path.as_bytes();
    let mut output: Vec<String> = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        match bytes[index] {
            b'{' => {
                if bytes.get(index + 1) == Some(&b'{') {
                    if let Some(end) = path[index + 2..].find("}}") {
                        index = index + 2 + end + 2;
                    } else {
                        index += 2;
                    }
                    continue;
                }
                if let Some(end) = path[index + 1..].find('}') {
                    let name = &path[index + 1..index + 1 + end];
                    if is_valid_path_param_key(name) {
                        if !output.iter().any(|item| item == name) {
                            output.push(name.to_owned());
                        }
                        index = index + 1 + end + 1;
                        continue;
                    }
                }
                index += 1;
            }
            b':' if index == 0 || bytes[index - 1] == b'/' => {
                let start = index + 1;
                let mut end = start;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                {
                    end += 1;
                }
                let name = &path[start..end];
                if is_valid_path_param_key(name) {
                    if !output.iter().any(|item| item == name) {
                        output.push(name.to_owned());
                    }
                    index = end;
                    continue;
                }
                index += 1;
            }
            _ => index += 1,
        }
    }
    output
}

pub fn validate_path_params(path_params: &[KeyValue]) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if path_params.len() > limits::MAX_PATH_PARAMS {
        issues.push(FieldIssue::new(
            "pathParams",
            format!(
                "At most {} path parameter rows are allowed",
                limits::MAX_PATH_PARAMS
            ),
        ));
    }
    let mut seen = std::collections::BTreeSet::new();
    for (index, row) in path_params.iter().enumerate() {
        if !is_valid_path_param_key(&row.key) {
            issues.push(FieldIssue::new(
                format!("pathParams[{index}].key"),
                "Path parameter names must start with an ASCII letter or '_' and contain only ASCII letters, digits and '_'",
            ));
        } else if !seen.insert(row.key.clone()) {
            issues.push(FieldIssue::new(
                format!("pathParams[{index}].key"),
                "Path parameter names must be unique",
            ));
        }
        if row.value.len() > limits::MAX_PATH_PARAM_VALUE_BYTES {
            issues.push(FieldIssue::new(
                format!("pathParams[{index}].value"),
                format!(
                    "Path parameter values must be at most {} bytes",
                    limits::MAX_PATH_PARAM_VALUE_BYTES
                ),
            ));
        }
    }
    issues
}

/// Every placeholder present in the URL path must have an enabled `pathParams` row.
pub fn validate_path_placeholders(url: &str, path_params: &[KeyValue]) -> Vec<FieldIssue> {
    let enabled: std::collections::BTreeSet<&str> = path_params
        .iter()
        .filter(|row| row.enabled)
        .map(|row| row.key.as_str())
        .collect();
    let mut issues = Vec::new();
    for name in extract_path_placeholders(url) {
        if !enabled.contains(name.as_str()) {
            issues.push(FieldIssue::new(
                format!("pathParams.{name}"),
                "Path parameter is missing an enabled value",
            ));
        }
    }
    issues
}

/// Replaces enabled path placeholders with percent-encoded path-segment values. Returns field
/// issues when a placeholder has no enabled row.
pub fn replace_path_placeholders(
    raw_url: &str,
    path_params: &[KeyValue],
) -> Result<String, Vec<FieldIssue>> {
    let Some((prefix, path, suffix)) = split_url_path(raw_url) else {
        return Ok(raw_url.to_owned());
    };
    let mut values: BTreeMap<&str, &str> = BTreeMap::new();
    for row in path_params.iter().filter(|row| row.enabled) {
        values.entry(row.key.as_str()).or_insert(row.value.as_str());
    }
    let bytes = path.as_bytes();
    let mut output = String::with_capacity(path.len());
    let mut issues: Vec<FieldIssue> = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'{' {
            if bytes.get(index + 1) == Some(&b'{') {
                if let Some(end) = path[index + 2..].find("}}") {
                    output.push_str(&path[index..index + 2 + end + 2]);
                    index = index + 2 + end + 2;
                } else {
                    output.push_str(&path[index..]);
                    index = bytes.len();
                }
                continue;
            }
            if let Some(end) = path[index + 1..].find('}') {
                let name = &path[index + 1..index + 1 + end];
                if is_valid_path_param_key(name) {
                    if let Some(value) = values.get(name) {
                        output.push_str(&encode_path_segment(value));
                    } else {
                        let field = format!("pathParams.{name}");
                        if !issues.iter().any(|issue| issue.field == field) {
                            issues.push(FieldIssue::new(
                                field,
                                "Path parameter is missing an enabled value",
                            ));
                        }
                        output.push_str(&path[index..index + 1 + end + 1]);
                    }
                    index = index + 1 + end + 1;
                    continue;
                }
            }
            output.push('{');
            index += 1;
            continue;
        }
        if bytes[index] == b':' && (index == 0 || bytes[index - 1] == b'/') {
            let start = index + 1;
            let mut end = start;
            while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
                end += 1;
            }
            let name = &path[start..end];
            if is_valid_path_param_key(name) {
                if let Some(value) = values.get(name) {
                    output.push_str(&encode_path_segment(value));
                } else {
                    let field = format!("pathParams.{name}");
                    if !issues.iter().any(|issue| issue.field == field) {
                        issues.push(FieldIssue::new(
                            field,
                            "Path parameter is missing an enabled value",
                        ));
                    }
                    output.push_str(&path[index..end]);
                }
                index = end;
                continue;
            }
        }
        // Copy one full UTF-8 character to keep indices on character boundaries.
        let ch = path[index..].chars().next().unwrap_or_default();
        output.push(ch);
        index += ch.len_utf8();
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    let _ = prefix;
    Ok(format!("{prefix}{output}{suffix}"))
}

pub fn validate_multipart_fields(fields: &[MultipartField]) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if fields.len() > limits::MAX_MULTIPART_FIELDS {
        issues.push(FieldIssue::new(
            "multipartFields",
            format!(
                "At most {} multipart fields are allowed",
                limits::MAX_MULTIPART_FIELDS
            ),
        ));
    }
    let mut total_file_bytes = 0usize;
    for (index, field) in fields.iter().enumerate() {
        if !field.enabled {
            continue;
        }
        if field.key.trim().is_empty()
            || field.key.len() > limits::MAX_MULTIPART_KEY_BYTES
            || field.key.chars().any(char::is_control)
        {
            issues.push(FieldIssue::new(
                format!("multipartFields[{index}].key"),
                "Multipart field names must be 1-128 bytes without control characters",
            ));
        }
        match field.kind {
            MultipartFieldKind::Text => {
                if field.value.len() > limits::MAX_MULTIPART_TEXT_BYTES {
                    issues.push(FieldIssue::new(
                        format!("multipartFields[{index}].value"),
                        format!(
                            "Multipart text values must be at most {} bytes",
                            limits::MAX_MULTIPART_TEXT_BYTES
                        ),
                    ));
                }
            }
            MultipartFieldKind::File => {
                match field.file_name.as_deref() {
                    Some(name) if is_valid_single_file_name(name) => {}
                    _ => issues.push(FieldIssue::new(
                        format!("multipartFields[{index}].fileName"),
                        "Multipart file fields require a valid single file name",
                    )),
                }
                if let Some(content_type) = field.content_type.as_deref() {
                    if !is_valid_media_type(content_type) {
                        issues.push(FieldIssue::new(
                            format!("multipartFields[{index}].contentType"),
                            "Multipart content type must be a valid media type",
                        ));
                    }
                }
                match decode_base64_strict(&field.value) {
                    Some(decoded) => {
                        if decoded.len() > limits::MAX_MULTIPART_FILE_BYTES {
                            issues.push(FieldIssue::new(
                                format!("multipartFields[{index}].value"),
                                format!(
                                    "Multipart files must be at most {} bytes",
                                    limits::MAX_MULTIPART_FILE_BYTES
                                ),
                            ));
                        }
                        total_file_bytes = total_file_bytes.saturating_add(decoded.len());
                    }
                    None => issues.push(FieldIssue::new(
                        format!("multipartFields[{index}].value"),
                        "Multipart file content must be valid base64",
                    )),
                }
            }
        }
    }
    if total_file_bytes > limits::MAX_MULTIPART_TOTAL_FILE_BYTES {
        issues.push(FieldIssue::new(
            "multipartFields",
            format!(
                "Total multipart file content must be at most {} bytes",
                limits::MAX_MULTIPART_TOTAL_FILE_BYTES
            ),
        ));
    }
    issues
}

/// Validates the structural row-count limit for multipart fields regardless of the active body
/// mode. Content validation for rows only runs for `formData` enabled rows.
pub fn validate_multipart_row_limit(fields: &[MultipartField]) -> Vec<FieldIssue> {
    if fields.len() > limits::MAX_MULTIPART_FIELDS {
        vec![FieldIssue::new(
            "multipartFields",
            format!(
                "At most {} multipart fields are allowed",
                limits::MAX_MULTIPART_FIELDS
            ),
        )]
    } else {
        Vec::new()
    }
}

/// Structural validation shared by request save validation and example storage validation. It
/// validates new request fields without resolving `{{variables}}` or parsing JSON/GraphQL
/// variables payloads.
#[allow(clippy::too_many_arguments)]
pub fn validate_request_extension_fields(
    path_params: &[KeyValue],
    multipart_fields: &[MultipartField],
    body_kind: BodyKind,
    body: &str,
    body_file_name: Option<&str>,
    graphql_variables: &str,
    graphql_operation_name: Option<&str>,
) -> Vec<FieldIssue> {
    let mut issues = validate_path_params(path_params);
    // Row-count limits are structural and stay active even while the mode is hidden; row
    // content is validated only when its owning body mode is active.
    if body_kind == BodyKind::FormData {
        issues.extend(validate_multipart_fields(multipart_fields));
    } else {
        issues.extend(validate_multipart_row_limit(multipart_fields));
    }
    if body_kind == BodyKind::Binary {
        if let Some(name) = body_file_name {
            if !is_valid_single_file_name(name) {
                issues.push(FieldIssue::new(
                    "bodyFileName",
                    "File name must be a single 1-255 byte name without path separators, control characters or Windows reserved names",
                ));
            }
        }
    }
    if body_kind == BodyKind::Graphql {
        if let Some(name) = graphql_operation_name {
            let trimmed = name.trim();
            if trimmed.is_empty()
                || trimmed.len() > limits::MAX_GRAPHQL_OPERATION_NAME_BYTES
                || trimmed.chars().any(char::is_control)
            {
                issues.push(FieldIssue::new(
                    "graphqlOperationName",
                    "GraphQL operation name must be 1-128 bytes without control characters",
                ));
            }
        }
        if graphql_variables.len() > limits::MAX_GRAPHQL_VARIABLES_BYTES {
            issues.push(FieldIssue::new(
                "graphqlVariables",
                format!(
                    "GraphQL variables must be at most {} bytes",
                    limits::MAX_GRAPHQL_VARIABLES_BYTES
                ),
            ));
        }
    }
    match body_kind {
        BodyKind::Binary => match decode_base64_strict(body) {
            Some(decoded) => {
                if decoded.len() > limits::MAX_BINARY_BODY_BYTES {
                    issues.push(FieldIssue::new(
                        "body",
                        format!(
                            "Binary body must be at most {} bytes",
                            limits::MAX_BINARY_BODY_BYTES
                        ),
                    ));
                }
            }
            None => issues.push(FieldIssue::new("body", "Binary body must be valid base64")),
        },
        BodyKind::Graphql if body.trim().is_empty() => {
            issues.push(FieldIssue::new("body", "GraphQL query must not be empty"));
        }
        _ => {}
    }
    issues
}

/// Encodes a JSON GraphQL envelope for the resolved query/variables/operation name.
pub fn build_graphql_body(
    query: &str,
    variables_raw: &str,
    operation_name: Option<&str>,
) -> Result<Vec<u8>, FieldIssue> {
    if query.trim().is_empty() {
        return Err(FieldIssue::new("body", "GraphQL query must not be empty"));
    }
    let variables = if variables_raw.trim().is_empty() {
        serde_json::Value::Object(serde_json::Map::new())
    } else {
        let value: serde_json::Value = serde_json::from_str(variables_raw).map_err(|_| {
            FieldIssue::new("graphqlVariables", "GraphQL variables must be valid JSON")
        })?;
        if !value.is_object() {
            return Err(FieldIssue::new(
                "graphqlVariables",
                "GraphQL variables must be a JSON object",
            ));
        }
        value
    };
    let mut envelope = serde_json::Map::new();
    envelope.insert("query".into(), serde_json::Value::String(query.to_owned()));
    envelope.insert("variables".into(), variables);
    if let Some(name) = operation_name {
        let trimmed = name.trim();
        if !trimmed.is_empty() {
            envelope.insert(
                "operationName".into(),
                serde_json::Value::String(trimmed.to_owned()),
            );
        }
    }
    serde_json::to_vec(&serde_json::Value::Object(envelope))
        .map_err(|_| FieldIssue::new("body", "Failed to encode GraphQL request body"))
}

fn escape_multipart_parameter(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(['\r', '\n'], "")
}

fn bytes_contain(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty()
        && haystack.len() >= needle.len()
        && haystack
            .windows(needle.len())
            .any(|window| window == needle)
}

fn multipart_content_type(field: &MultipartField) -> &str {
    field
        .content_type
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("application/octet-stream")
}

/// Detects a boundary collision against the actual bytes written into the multipart stream:
/// escaped keys/file names, text values, content types and decoded file bytes.
fn multipart_boundary_conflicts(
    fields: &[MultipartField],
    boundary: &str,
) -> Result<bool, FieldIssue> {
    let needle = boundary.as_bytes();
    for field in fields.iter().filter(|field| field.enabled) {
        let escaped_key = escape_multipart_parameter(&field.key);
        if bytes_contain(escaped_key.as_bytes(), needle) {
            return Ok(true);
        }
        match field.kind {
            MultipartFieldKind::Text => {
                if bytes_contain(field.value.as_bytes(), needle) {
                    return Ok(true);
                }
            }
            MultipartFieldKind::File => {
                let file_name = field
                    .file_name
                    .as_deref()
                    .ok_or_else(|| FieldIssue::new("multipartFields", "Missing file name"))?;
                let escaped_name = escape_multipart_parameter(file_name.trim());
                if bytes_contain(escaped_name.as_bytes(), needle) {
                    return Ok(true);
                }
                let content_type = multipart_content_type(field);
                if bytes_contain(content_type.as_bytes(), needle) {
                    return Ok(true);
                }
                let decoded = decode_base64_strict(&field.value).ok_or_else(|| {
                    FieldIssue::new(
                        "multipartFields",
                        "Multipart file content must be valid base64",
                    )
                })?;
                if bytes_contain(&decoded, needle) {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

/// Builds a standard multipart/form-data byte stream for enabled fields using the given boundary.
/// Returns the body bytes; callers wrap it with the matching Content-Type header.
pub fn encode_multipart_body(
    fields: &[MultipartField],
    boundary: &str,
) -> Result<Vec<u8>, FieldIssue> {
    if multipart_boundary_conflicts(fields, boundary)? {
        return Err(FieldIssue::new(
            "multipartFields",
            "Multipart boundary conflicts with field content",
        ));
    }
    let mut body: Vec<u8> = Vec::new();
    for field in fields.iter().filter(|field| field.enabled) {
        body.extend_from_slice(b"--");
        body.extend_from_slice(boundary.as_bytes());
        body.extend_from_slice(b"\r\n");
        let escaped_key = escape_multipart_parameter(&field.key);
        match field.kind {
            MultipartFieldKind::Text => {
                body.extend_from_slice(
                    format!("Content-Disposition: form-data; name=\"{escaped_key}\"\r\n")
                        .as_bytes(),
                );
                body.extend_from_slice(b"Content-Type: text/plain; charset=utf-8\r\n\r\n");
                body.extend_from_slice(field.value.as_bytes());
                body.extend_from_slice(b"\r\n");
            }
            MultipartFieldKind::File => {
                let file_name = field
                    .file_name
                    .as_deref()
                    .ok_or_else(|| FieldIssue::new("multipartFields", "Missing file name"))?;
                let escaped_name = escape_multipart_parameter(file_name.trim());
                body.extend_from_slice(
                    format!(
                        "Content-Disposition: form-data; name=\"{escaped_key}\"; filename=\"{escaped_name}\"\r\n"
                    )
                    .as_bytes(),
                );
                let content_type = multipart_content_type(field);
                body.extend_from_slice(format!("Content-Type: {content_type}\r\n\r\n").as_bytes());
                let decoded = decode_base64_strict(&field.value).ok_or_else(|| {
                    FieldIssue::new(
                        "multipartFields",
                        "Multipart file content must be valid base64",
                    )
                })?;
                body.extend_from_slice(&decoded);
                body.extend_from_slice(b"\r\n");
            }
        }
    }
    body.extend_from_slice(b"--");
    body.extend_from_slice(boundary.as_bytes());
    body.extend_from_slice(b"--\r\n");
    Ok(body)
}

/// Trims optional file names / GraphQL operation name and multipart file metadata for storage.
pub fn normalize_request_extension_fields(draft: &mut RequestDraft) {
    draft.body_file_name = trim_optional(draft.body_file_name.take());
    draft.graphql_operation_name = trim_optional(draft.graphql_operation_name.take());
    for field in &mut draft.multipart_fields {
        field.file_name = trim_optional(field.file_name.take());
        field.content_type = trim_optional(field.content_type.take());
    }
}

pub fn normalize_saved_example_request_extensions(request: &mut SavedExampleRequest) {
    request.body_file_name = trim_optional(request.body_file_name.take());
    request.graphql_operation_name = trim_optional(request.graphql_operation_name.take());
    for field in &mut request.multipart_fields {
        field.file_name = trim_optional(field.file_name.take());
        field.content_type = trim_optional(field.content_type.take());
    }
}

fn trim_optional(value: Option<String>) -> Option<String> {
    value
        .map(|item| item.trim().to_owned())
        .filter(|item| !item.is_empty())
}

fn multipart_boundary_seed_hash(seed: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in seed.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub(crate) fn candidate_multipart_boundary(seed: &str, suffix: u32) -> String {
    let hash = multipart_boundary_seed_hash(seed);
    if suffix == 0 {
        format!("----apix-{hash:016x}")
    } else {
        format!("----apix-{hash:016x}-{suffix}")
    }
}

/// Generates a unique boundary for the multipart stream and returns the encoded body bytes and
/// the Content-Type header value (`multipart/form-data; boundary=...`).
pub fn build_multipart_payload(
    fields: &[MultipartField],
    seed: &str,
) -> Result<(Vec<u8>, String), FieldIssue> {
    let mut suffix = 0u32;
    loop {
        let boundary = candidate_multipart_boundary(seed, suffix);
        if !multipart_boundary_conflicts(fields, &boundary)? {
            let body = encode_multipart_body(fields, &boundary)?;
            return Ok((body, format!("{MULTIPART_MEDIA_TYPE}; boundary={boundary}")));
        }
        suffix = suffix.checked_add(1).ok_or_else(|| {
            FieldIssue::new(
                "multipartFields",
                "Multipart boundary conflicts with field content",
            )
        })?;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RequestHooks {
    pub pre_request: Option<String>,
    pub post_response: Option<String>,
}

/// Ordered key/value pair used for query and headers; duplicates and disabled rows survive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyValue {
    pub key: String,
    pub value: String,
    pub enabled: bool,
}

impl KeyValue {
    pub fn enabled(key: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MultipartFieldKind {
    Text,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultipartField {
    pub key: String,
    pub kind: MultipartFieldKind,
    pub value: String,
    pub file_name: Option<String>,
    pub content_type: Option<String>,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestDraft {
    pub id: Option<RequestId>,
    /// Optional display name; `None` keeps the legacy behavior of showing `METHOD + URL`.
    pub name: Option<String>,
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    pub form_fields: Vec<KeyValue>,
    pub path_params: Vec<KeyValue>,
    pub multipart_fields: Vec<MultipartField>,
    pub body_file_name: Option<String>,
    pub graphql_variables: String,
    pub graphql_operation_name: Option<String>,
    pub hooks: RequestHooks,
    pub timeout_ms: u64,
    pub base_revision: Option<String>,
    /// Optional authentication configuration id; `None` means no authentication.
    pub auth_ref: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestDefinition {
    pub id: RequestId,
    pub revision: String,
    pub name: Option<String>,
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    pub form_fields: Vec<KeyValue>,
    pub path_params: Vec<KeyValue>,
    pub multipart_fields: Vec<MultipartField>,
    pub body_file_name: Option<String>,
    pub graphql_variables: String,
    pub graphql_operation_name: Option<String>,
    pub hooks: RequestHooks,
    pub timeout_ms: u64,
    /// Optional authentication configuration id; `None` means no authentication.
    pub auth_ref: Option<String>,
}

impl RequestDefinition {
    pub fn summary(&self) -> RequestSummary {
        RequestSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            method: self.method.clone(),
            url: self.url.clone(),
            revision: self.revision.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestSummary {
    pub id: RequestId,
    pub name: Option<String>,
    pub method: String,
    pub url: String,
    pub revision: String,
}

/// Ordered collection tree node. Folder and request identity is the stable id, never the name
/// or array position. The order of `Vec<CollectionNode>` (and folder `children`) is the display
/// order; there is no numeric sortOrder field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollectionNode {
    Folder {
        id: String,
        name: String,
        children: Vec<CollectionNode>,
    },
    Request {
        request_id: String,
    },
}

impl CollectionNode {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Folder { .. } => "folder",
            Self::Request { .. } => "request",
        }
    }
}

/// Pure DFS preorder derivation of the compatibility `requestIds` field.
pub fn collect_request_ids(nodes: &[CollectionNode], output: &mut Vec<String>) {
    for node in nodes {
        match node {
            CollectionNode::Request { request_id } => output.push(request_id.clone()),
            CollectionNode::Folder { children, .. } => collect_request_ids(children, output),
        }
    }
}

pub fn collection_request_ids(nodes: &[CollectionNode]) -> Vec<String> {
    let mut output = Vec::new();
    collect_request_ids(nodes, &mut output);
    output
}

/// Total node count: every folder and every request counts as one node.
pub fn count_collection_nodes(nodes: &[CollectionNode]) -> usize {
    nodes
        .iter()
        .map(|node| match node {
            CollectionNode::Request { .. } => 1,
            CollectionNode::Folder { children, .. } => 1 + count_collection_nodes(children),
        })
        .sum()
}

pub fn find_folder<'a>(nodes: &'a [CollectionNode], folder_id: &str) -> Option<&'a CollectionNode> {
    for node in nodes {
        if let CollectionNode::Folder { id, children, .. } = node {
            if id == folder_id {
                return Some(node);
            }
            if let Some(found) = find_folder(children, folder_id) {
                return Some(found);
            }
        }
    }
    None
}

pub fn folder_contains_folder(nodes: &[CollectionNode], folder_id: &str) -> bool {
    find_folder(nodes, folder_id).is_some()
}

pub fn tree_contains_request(nodes: &[CollectionNode], request_id: &str) -> bool {
    nodes.iter().any(|node| match node {
        CollectionNode::Request { request_id: id } => id == request_id,
        CollectionNode::Folder { children, .. } => tree_contains_request(children, request_id),
    })
}

/// Validates the structural invariants of one collection tree: node limit, maximum folder depth
/// (root layer = depth 0, folders are depth 1..=8), safe unique folder ids and unique safe request
/// ids. Names and request existence are validated by the storage adapter / application layer.
pub fn validate_collection_tree(nodes: &[CollectionNode]) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    let mut folder_ids = std::collections::BTreeSet::new();
    let mut request_ids = std::collections::BTreeSet::new();
    let total = count_collection_nodes(nodes);
    if total > limits::MAX_COLLECTION_NODES {
        issues.push(FieldIssue::new(
            "nodes",
            format!(
                "A collection may contain at most {} nodes",
                limits::MAX_COLLECTION_NODES
            ),
        ));
    }
    fn visit(
        nodes: &[CollectionNode],
        parent_depth: usize,
        folder_ids: &mut std::collections::BTreeSet<String>,
        request_ids: &mut std::collections::BTreeSet<String>,
        issues: &mut Vec<FieldIssue>,
    ) {
        for (index, node) in nodes.iter().enumerate() {
            match node {
                CollectionNode::Request { request_id } => {
                    if !is_safe_local_id(request_id) || !request_id.starts_with("req-") {
                        issues.push(FieldIssue::new(
                            format!("nodes[{index}].requestId"),
                            "Request id must be a stable req- identifier",
                        ));
                    } else if !request_ids.insert(request_id.clone()) {
                        issues.push(FieldIssue::new(
                            format!("nodes[{index}].requestId"),
                            "Request appears more than once in the collection tree",
                        ));
                    }
                }
                CollectionNode::Folder { id, children, .. } => {
                    let depth = parent_depth + 1;
                    if depth > limits::MAX_FOLDER_DEPTH {
                        issues.push(FieldIssue::new(
                            format!("nodes[{index}]"),
                            format!(
                                "Folder nesting depth must not exceed {}",
                                limits::MAX_FOLDER_DEPTH
                            ),
                        ));
                    }
                    if !is_safe_folder_id(id) {
                        issues.push(FieldIssue::new(
                            format!("nodes[{index}].id"),
                            "Folder id must be fld- followed by 32 lowercase hex characters",
                        ));
                    } else if !folder_ids.insert(id.clone()) {
                        issues.push(FieldIssue::new(
                            format!("nodes[{index}].id"),
                            "Folder id appears more than once in the collection tree",
                        ));
                    }
                    visit(children, depth, folder_ids, request_ids, issues);
                }
            }
        }
    }
    visit(nodes, 0, &mut folder_ids, &mut request_ids, &mut issues);
    issues
}

/// Computes the maximum folder nesting depth of a subtree (a lone request has height 0, a folder
/// with no children has height 1).
pub fn subtree_folder_height(node: &CollectionNode) -> usize {
    match node {
        CollectionNode::Request { .. } => 0,
        CollectionNode::Folder { children, .. } => {
            1 + children
                .iter()
                .map(subtree_folder_height)
                .max()
                .unwrap_or(0)
        }
    }
}

/// Depth of the parent layer (0 for root).
pub fn parent_folder_depth(nodes: &[CollectionNode], folder_id: &str) -> Option<usize> {
    fn visit(nodes: &[CollectionNode], id: &str, depth: usize) -> Option<usize> {
        for node in nodes {
            if let CollectionNode::Folder {
                id: folder,
                children,
                ..
            } = node
            {
                if folder == id {
                    return Some(depth);
                }
                if let Some(found) = visit(children, id, depth + 1) {
                    return Some(found);
                }
            }
        }
        None
    }
    visit(nodes, folder_id, 0)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collection {
    pub id: String,
    pub name: String,
    /// `None` only for legacy `requestIds` files that have not been upgraded yet.
    pub revision: Option<String>,
    pub nodes: Vec<CollectionNode>,
    /// Compatibility projection derived as DFS preorder of `nodes`.
    pub request_ids: Vec<String>,
}

impl Collection {
    pub fn new(
        id: String,
        name: String,
        revision: Option<String>,
        nodes: Vec<CollectionNode>,
    ) -> Self {
        let request_ids = collection_request_ids(&nodes);
        Self {
            id,
            name,
            revision,
            nodes,
            request_ids,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceView {
    pub workspace_id: String,
    pub workspace_name: String,
    pub format_version: u32,
    pub collections: Vec<Collection>,
    pub requests: Vec<RequestSummary>,
}

/// Placement for a newly created request. Only valid when the request draft has no id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestPlacement {
    pub collection_id: String,
    pub parent_folder_id: Option<String>,
    pub index: Option<usize>,
    pub base_revision: Option<String>,
}

/// Saved example request snapshot. It carries exactly the request content fields of a
/// `RequestDraft` (no id, revision, name or baseRevision).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedExampleRequest {
    pub method: String,
    pub url: String,
    pub query: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub body_kind: BodyKind,
    pub body: String,
    pub form_fields: Vec<KeyValue>,
    pub path_params: Vec<KeyValue>,
    pub multipart_fields: Vec<MultipartField>,
    pub body_file_name: Option<String>,
    pub graphql_variables: String,
    pub graphql_operation_name: Option<String>,
    pub pre_request_script: Option<String>,
    pub post_response_script: Option<String>,
    pub timeout_ms: u64,
    pub auth_ref: Option<String>,
}

impl SavedExampleRequest {
    pub fn to_request_draft(&self) -> RequestDraft {
        RequestDraft {
            id: None,
            name: None,
            method: self.method.clone(),
            url: self.url.clone(),
            query: self.query.clone(),
            headers: self.headers.clone(),
            body_kind: self.body_kind,
            body: self.body.clone(),
            form_fields: self.form_fields.clone(),
            path_params: self.path_params.clone(),
            multipart_fields: self.multipart_fields.clone(),
            body_file_name: self.body_file_name.clone(),
            graphql_variables: self.graphql_variables.clone(),
            graphql_operation_name: self.graphql_operation_name.clone(),
            hooks: RequestHooks {
                pre_request: self.pre_request_script.clone(),
                post_response: self.post_response_script.clone(),
            },
            timeout_ms: self.timeout_ms,
            base_revision: None,
            auth_ref: self.auth_ref.clone(),
        }
    }

    pub fn from_request_draft(draft: &RequestDraft) -> Self {
        Self {
            method: normalize_method(&draft.method),
            url: draft.url.clone(),
            query: draft.query.clone(),
            headers: draft.headers.clone(),
            body_kind: draft.body_kind,
            body: draft.body.clone(),
            form_fields: draft.form_fields.clone(),
            path_params: draft.path_params.clone(),
            multipart_fields: draft.multipart_fields.clone(),
            body_file_name: draft.body_file_name.clone(),
            graphql_variables: draft.graphql_variables.clone(),
            graphql_operation_name: draft.graphql_operation_name.clone(),
            pre_request_script: draft.hooks.pre_request.clone(),
            post_response_script: draft.hooks.post_response.clone(),
            timeout_ms: draft.timeout_ms,
            auth_ref: draft.auth_ref.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedResponseHeader {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedExampleResponse {
    pub status: u16,
    pub headers: Vec<SavedResponseHeader>,
    pub body: String,
    pub body_truncated: bool,
    pub body_invalid_utf8: bool,
    pub body_bytes: u64,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedExampleSummary {
    pub id: String,
    pub request_id: String,
    pub name: String,
    pub revision: String,
    pub order: u32,
    pub response_status: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedExampleList {
    pub request_id: String,
    pub examples: Vec<SavedExampleSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedExample {
    pub id: String,
    pub request_id: String,
    pub revision: String,
    pub order: u32,
    pub name: String,
    pub request: SavedExampleRequest,
    pub response: Option<SavedExampleResponse>,
}

impl SavedExample {
    pub fn summary(&self) -> SavedExampleSummary {
        SavedExampleSummary {
            id: self.id.clone(),
            request_id: self.request_id.clone(),
            name: self.name.clone(),
            revision: self.revision.clone(),
            order: self.order,
            response_status: self.response.as_ref().map(|response| response.status),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedExampleDraft {
    pub id: Option<String>,
    pub request_id: String,
    pub name: String,
    pub request: SavedExampleRequest,
    pub response: Option<SavedExampleResponse>,
    pub base_revision: Option<String>,
}

/// ID grammar for saved examples: exactly `ex-<32 lowercase hex>`.
pub fn is_safe_example_id(value: &str) -> bool {
    is_prefixed_hex_id(value, "ex-")
}

/// Example names use the same display-name rules as request names (trimmed 1..=128 bytes, no
/// control characters).
pub fn normalize_example_name(raw: &str) -> Result<String, FieldIssue> {
    normalize_display_name(raw, limits::MAX_EXAMPLE_NAME_BYTES, "name")
}

/// Response snapshot content validation: status must be 100..=599, the preview body must be at
/// most 262144 bytes, and headers must use valid HTTP token names/values within count and total
/// size limits. Redaction happens after this validation.
pub fn validate_saved_example_response(response: &SavedExampleResponse) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !(100..=599).contains(&response.status) {
        issues.push(FieldIssue::new(
            "response.status",
            "Response status must be between 100 and 599",
        ));
    }
    if response.body.len() > limits::MAX_EXAMPLE_RESPONSE_BODY_BYTES {
        issues.push(FieldIssue::new(
            "response.body",
            format!(
                "Response body must be at most {} bytes",
                limits::MAX_EXAMPLE_RESPONSE_BODY_BYTES
            ),
        ));
    }
    if response.headers.len() > limits::MAX_HEADERS {
        issues.push(FieldIssue::new(
            "response.headers",
            format!(
                "At most {} response headers are allowed",
                limits::MAX_HEADERS
            ),
        ));
    }
    let total_bytes: usize = response
        .headers
        .iter()
        .map(|header| header.key.len() + header.value.len())
        .sum();
    if total_bytes > limits::MAX_RESPONSE_HEADER_BYTES {
        issues.push(FieldIssue::new(
            "response.headers",
            format!(
                "Response headers must be at most {} bytes",
                limits::MAX_RESPONSE_HEADER_BYTES
            ),
        ));
    }
    for (index, header) in response.headers.iter().enumerate() {
        if !is_valid_header_name(&header.key) {
            issues.push(FieldIssue::new(
                format!("response.headers[{index}].key"),
                "Response header names must use valid HTTP token characters",
            ));
        }
        if !is_valid_header_value(&header.value) {
            issues.push(FieldIssue::new(
                format!("response.headers[{index}].value"),
                "Response header values must not contain CR, LF or NUL",
            ));
        }
    }
    issues
}

/// Structural validation for a stored example request snapshot. This deliberately does not run
/// variable interpolation or parsed-content validation (JSON body parsing, URL scheme, header
/// token checks after substitution, authentication existence, etc.): unresolved templates such
/// as `{{payload}}` in the body, dynamic header names or templated URLs are valid on disk. The
/// resolved-content validation lives in the Application `example_save` use case.
pub fn validate_saved_example_request_storage(request: &SavedExampleRequest) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_supported_method(&request.method) {
        issues.push(FieldIssue::new(
            "method",
            "Method must be one of GET, POST, PUT, DELETE, PATCH, HEAD or OPTIONS",
        ));
    }
    if request.url.is_empty() {
        issues.push(FieldIssue::new("url", "URL is required"));
    } else if request.url.len() > limits::MAX_URL_BYTES {
        issues.push(FieldIssue::new(
            "url",
            format!("URL must be at most {} bytes", limits::MAX_URL_BYTES),
        ));
    }
    if request.headers.len() > limits::MAX_HEADERS {
        issues.push(FieldIssue::new(
            "headers",
            format!("At most {} header rows are allowed", limits::MAX_HEADERS),
        ));
    }
    for (index, header) in request.headers.iter().enumerate() {
        if !header.enabled {
            continue;
        }
        if header.key.is_empty() || header.key.chars().any(char::is_control) {
            issues.push(FieldIssue::new(
                format!("headers[{index}].key"),
                "Header names must not be empty or contain control characters",
            ));
        }
        if !is_valid_header_value(&header.value) {
            issues.push(FieldIssue::new(
                format!("headers[{index}].value"),
                "Header values must not contain CR, LF or NUL",
            ));
        }
    }
    if request.timeout_ms < limits::MIN_TIMEOUT_MS || request.timeout_ms > limits::MAX_TIMEOUT_MS {
        issues.push(FieldIssue::new(
            "timeoutMs",
            format!(
                "Timeout must be between {} and {} ms",
                limits::MIN_TIMEOUT_MS,
                limits::MAX_TIMEOUT_MS
            ),
        ));
    }
    if let Err(issue) = normalize_auth_ref(request.auth_ref.clone()) {
        issues.push(issue);
    }
    issues.extend(validate_request_extension_fields(
        &request.path_params,
        &request.multipart_fields,
        request.body_kind,
        &request.body,
        request.body_file_name.as_deref(),
        &request.graphql_variables,
        request.graphql_operation_name.as_deref(),
    ));
    issues
}

const SENSITIVE_RESPONSE_HEADER_NAMES: &[&str] = &[
    "set-cookie",
    "cookie",
    "authorization",
    "proxy-authorization",
    "x-api-key",
    "x-auth-token",
    "x-access-token",
];

pub fn is_sensitive_response_header(name: &str) -> bool {
    SENSITIVE_RESPONSE_HEADER_NAMES
        .iter()
        .any(|candidate| name.eq_ignore_ascii_case(candidate))
}

/// Replaces sensitive response header values with `[REDACTED]` while preserving key order and
/// duplicates. Case-insensitive; the body is untouched.
pub fn redact_saved_response_headers(response: &mut SavedExampleResponse) {
    for header in &mut response.headers {
        if is_sensitive_response_header(&header.key) {
            header.value = "[REDACTED]".to_owned();
        }
    }
}

/// ID grammar for new collections (`col-<32 lowercase hex>`) plus the legacy `col-default`.
pub fn is_safe_collection_id(value: &str) -> bool {
    value == "col-default" || is_prefixed_hex_id(value, "col-")
}

/// ID grammar for folders: exactly `fld-<32 lowercase hex>`.
pub fn is_safe_folder_id(value: &str) -> bool {
    is_prefixed_hex_id(value, "fld-")
}

fn is_prefixed_hex_id(value: &str, prefix: &str) -> bool {
    let Some(hex) = value.strip_prefix(prefix) else {
        return false;
    };
    hex.len() == 32
        && hex
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Stable revision grammar generated by the id generator (`rev-<32 lowercase hex>`).
pub fn is_safe_revision(value: &str) -> bool {
    is_prefixed_hex_id(value, "rev-")
}

/// Collection/folder names: trimmed 1..=128 bytes, no control characters. Returns the trimmed
/// value so callers can persist it consistently.
pub fn normalize_collection_name(raw: &str) -> Result<String, FieldIssue> {
    normalize_display_name(raw, limits::MAX_COLLECTION_NAME_BYTES, "name")
}

pub fn normalize_folder_name(raw: &str) -> Result<String, FieldIssue> {
    normalize_display_name(raw, limits::MAX_FOLDER_NAME_BYTES, "name")
}

pub fn normalize_request_name(raw: &str) -> Result<String, FieldIssue> {
    normalize_display_name(raw, limits::MAX_REQUEST_NAME_BYTES, "name")
}

fn normalize_display_name(raw: &str, max_bytes: usize, field: &str) -> Result<String, FieldIssue> {
    if raw.chars().any(char::is_control) {
        return Err(FieldIssue::new(
            field,
            "Name must not contain control characters",
        ));
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > max_bytes {
        return Err(FieldIssue::new(
            field,
            format!("Name must be 1-{max_bytes} bytes after trimming whitespace"),
        ));
    }
    Ok(trimmed.to_owned())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldIssue {
    pub field: String,
    pub message: String,
}

impl FieldIssue {
    pub fn new(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            field: field.into(),
            message: message.into(),
        }
    }
}

/// Application-facing error with no transport-specific fields and no secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    pub field_errors: Vec<FieldIssue>,
    pub details: BTreeMap<String, String>,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable,
            field_errors: Vec::new(),
            details: BTreeMap::new(),
        }
    }

    pub fn validation(message: impl Into<String>, field_errors: Vec<FieldIssue>) -> Self {
        Self {
            code: error_codes::INVALID_INPUT.to_owned(),
            message: message.into(),
            retryable: false,
            field_errors,
            details: BTreeMap::new(),
        }
    }

    pub fn conflict(current_revision: &str) -> Self {
        let mut details = BTreeMap::new();
        details.insert("currentRevision".to_owned(), current_revision.to_owned());
        Self {
            code: error_codes::SAVE_CONFLICT.to_owned(),
            message: "The request was changed after this draft was loaded".to_owned(),
            retryable: false,
            field_errors: Vec::new(),
            details,
        }
    }

    pub fn environment_conflict(current_revision: &str) -> Self {
        let mut details = BTreeMap::new();
        details.insert("currentRevision".to_owned(), current_revision.to_owned());
        Self {
            code: error_codes::SAVE_CONFLICT.to_owned(),
            message: "The environment was changed after this draft was loaded".to_owned(),
            retryable: false,
            field_errors: Vec::new(),
            details,
        }
    }

    pub fn collection_conflict(current_revision: Option<&str>) -> Self {
        let mut details = BTreeMap::new();
        details.insert(
            "currentRevision".to_owned(),
            current_revision.unwrap_or("null").to_owned(),
        );
        Self {
            code: error_codes::SAVE_CONFLICT.to_owned(),
            message: "The collection was changed after it was loaded".to_owned(),
            retryable: false,
            field_errors: Vec::new(),
            details,
        }
    }

    pub fn collection_not_found() -> Self {
        Self::new(
            error_codes::COLLECTION_NOT_FOUND,
            "Collection was not found",
            false,
        )
    }

    pub fn folder_not_found() -> Self {
        Self::new(error_codes::FOLDER_NOT_FOUND, "Folder was not found", false)
    }

    pub fn request_not_found() -> Self {
        Self::new(
            error_codes::REQUEST_NOT_FOUND,
            "Request was not found",
            false,
        )
    }

    pub fn example_not_found() -> Self {
        Self::new(
            error_codes::EXAMPLE_NOT_FOUND,
            "Saved example was not found",
            false,
        )
    }

    pub fn example_conflict(current_revision: Option<&str>) -> Self {
        let mut details = BTreeMap::new();
        details.insert(
            "currentRevision".to_owned(),
            current_revision.unwrap_or("null").to_owned(),
        );
        Self {
            code: error_codes::SAVE_CONFLICT.to_owned(),
            message: "The saved example was changed after this draft was loaded".to_owned(),
            retryable: false,
            field_errors: Vec::new(),
            details,
        }
    }

    pub fn environment_not_found() -> Self {
        Self::new(
            error_codes::ENVIRONMENT_NOT_FOUND,
            "Environment was not found",
            false,
        )
    }

    pub fn auth_not_found() -> Self {
        Self::new(
            error_codes::AUTH_NOT_FOUND,
            "Authentication configuration was not found",
            false,
        )
    }

    pub fn auth_conflict(current_revision: &str) -> Self {
        let mut details = BTreeMap::new();
        details.insert("currentRevision".to_owned(), current_revision.to_owned());
        Self {
            code: error_codes::SAVE_CONFLICT.to_owned(),
            message: "The authentication configuration was changed after this draft was loaded"
                .to_owned(),
            retryable: false,
            field_errors: Vec::new(),
            details,
        }
    }

    pub fn keychain_unavailable() -> Self {
        Self::new(
            error_codes::KEYCHAIN_UNAVAILABLE,
            "OS keychain is unavailable",
            false,
        )
    }

    pub fn secret_not_found() -> Self {
        Self::new(error_codes::SECRET_NOT_FOUND, "Secret was not found", false)
    }

    pub fn keychain_io() -> Self {
        Self::new(
            error_codes::STORAGE_ERROR,
            "Keychain operation failed",
            false,
        )
    }

    /// Unresolved, empty, invalid or unclosed variable references. Messages carry field paths and
    /// (for undefined variables) only the variable name, never values, URLs or query strings.
    pub fn variable_unresolved(issues: Vec<FieldIssue>) -> Self {
        Self {
            code: error_codes::VARIABLE_UNRESOLVED.to_owned(),
            message: "Unresolved variable references".to_owned(),
            retryable: false,
            field_errors: issues,
            details: BTreeMap::new(),
        }
    }

    pub fn storage(message: impl Into<String>) -> Self {
        Self::new(error_codes::STORAGE_ERROR, message, false)
    }

    /// Another OS process currently holds the workspace write lock. The message is fixed and
    /// never contains filesystem paths or credentials.
    pub fn workspace_locked() -> Self {
        Self::new(
            error_codes::WORKSPACE_LOCKED,
            "Workspace is locked by another process",
            true,
        )
    }

    /// TLS negotiation failed. The message is fixed and never includes certificate chains,
    /// URLs/query strings, headers, cookies or internal error strings.
    pub fn tls_failed() -> Self {
        Self::new(error_codes::TLS_ERROR, "TLS handshake failed", false)
    }

    pub fn with_detail(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.details.insert(key.into(), value.into());
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExecutionStatus {
    Success,
    HttpError,
    TransportFailed,
    Cancelled,
}

impl ExecutionStatus {
    pub fn as_wire_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::HttpError => "httpError",
            Self::TransportFailed => "transportFailed",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse_wire(value: &str) -> Option<Self> {
        match value {
            "success" => Some(Self::Success),
            "httpError" => Some(Self::HttpError),
            "transportFailed" => Some(Self::TransportFailed),
            "cancelled" => Some(Self::Cancelled),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancelOutcomeKind {
    Requested,
    AlreadyRequested,
    AlreadyFinished,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelResult {
    pub execution_id: ExecutionId,
    pub outcome: CancelOutcomeKind,
}

/// Redacted request digest persisted in history. Never contains a body or secret value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestDigest {
    pub method: String,
    pub url: String,
    pub headers: Vec<KeyValue>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionRecord {
    pub execution_id: ExecutionId,
    pub request_id: Option<RequestId>,
    pub request: RequestDigest,
    pub status: ExecutionStatus,
    pub http_status: Option<u16>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub started_at: Timestamp,
    pub finished_at: Timestamp,
    pub duration_ms: u64,
    pub body_size_bytes: u64,
    pub blob_ref: Option<String>,
    pub preview_truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryPage {
    pub items: Vec<ExecutionRecord>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodySlice {
    pub execution_id: ExecutionId,
    pub offset: u64,
    pub data: Vec<u8>,
    pub total_bytes: u64,
    pub eof: bool,
    pub utf8_valid: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventEnvelope {
    pub execution_id: ExecutionId,
    pub sequence: u64,
    pub timestamp: Timestamp,
}

/// Domain event kind: the single discriminant that maps to the IPC tagged union.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExecutionEventKind {
    Started,
    ResponseMetadata {
        status_code: u16,
        headers: Vec<KeyValue>,
    },
    Progress {
        received_bytes: u64,
    },
    Preview {
        text: String,
        truncated: bool,
        invalid_utf8: bool,
    },
    Completed {
        status_code: u16,
        duration_ms: u64,
        body_size_bytes: u64,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    },
    Failed {
        error: AppError,
        duration_ms: u64,
        body_size_bytes: u64,
        http_status: Option<u16>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    },
    Cancelled {
        duration_ms: u64,
        body_size_bytes: u64,
        http_status: Option<u16>,
        preview_truncated: bool,
        preview_invalid_utf8: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionEvent {
    pub envelope: EventEnvelope,
    pub kind: ExecutionEventKind,
}

/// True when a pair has a stable identity and a revision.
pub fn validate_request_content(draft: &RequestDraft) -> Vec<FieldIssue> {
    let mut issues = Vec::new();

    if !is_supported_method(&draft.method) {
        issues.push(FieldIssue::new(
            "method",
            "Method must be one of GET, POST, PUT, DELETE, PATCH, HEAD or OPTIONS",
        ));
    }

    validate_url(&draft.url, &mut issues);

    if draft.headers.len() > limits::MAX_HEADERS {
        issues.push(FieldIssue::new(
            "headers",
            format!("At most {} header rows are allowed", limits::MAX_HEADERS),
        ));
    }
    for (index, header) in draft.headers.iter().enumerate() {
        if !header.enabled {
            continue;
        }
        if !is_valid_header_name(&header.key) {
            issues.push(FieldIssue::new(
                format!("headers[{index}].key"),
                "Enabled header names must use valid HTTP token characters",
            ));
        }
        if !is_valid_header_value(&header.value) {
            issues.push(FieldIssue::new(
                format!("headers[{index}].value"),
                "Header values must not contain CR, LF or NUL",
            ));
        }
    }

    if draft.body_kind == BodyKind::Json {
        if let Err(error) = serde_json::from_str::<serde_json::Value>(&draft.body) {
            issues.push(FieldIssue::new(
                "body",
                format!("Body is not valid JSON: {error}"),
            ));
        }
    }

    if draft.body_kind == BodyKind::FormUrlEncoded {
        for (index, header) in draft.headers.iter().enumerate() {
            if header.enabled
                && header.key.eq_ignore_ascii_case("content-type")
                && !is_form_urlencoded_content_type(&header.value)
            {
                issues.push(FieldIssue::new(
                    format!("headers[{index}].value"),
                    "Content-Type conflicts with form-urlencoded body; use application/x-www-form-urlencoded",
                ));
            }
        }
    }

    issues.extend(validate_request_extension_fields(
        &draft.path_params,
        &draft.multipart_fields,
        draft.body_kind,
        &draft.body,
        draft.body_file_name.as_deref(),
        &draft.graphql_variables,
        draft.graphql_operation_name.as_deref(),
    ));
    issues.extend(validate_path_placeholders(&draft.url, &draft.path_params));

    if draft.body_kind == BodyKind::Graphql && !draft.graphql_variables.trim().is_empty() {
        match serde_json::from_str::<serde_json::Value>(&draft.graphql_variables) {
            Ok(value) if value.is_object() => {}
            Ok(_) => issues.push(FieldIssue::new(
                "graphqlVariables",
                "GraphQL variables must be a JSON object",
            )),
            Err(_) => issues.push(FieldIssue::new(
                "graphqlVariables",
                "GraphQL variables must be valid JSON",
            )),
        }
    }

    if draft.body_kind == BodyKind::FormData {
        for (index, header) in draft.headers.iter().enumerate() {
            if header.enabled
                && header.key.eq_ignore_ascii_case("content-type")
                && !is_multipart_form_content_type(&header.value)
            {
                issues.push(FieldIssue::new(
                    format!("headers[{index}].value"),
                    "Content-Type conflicts with multipart/form-data body; use multipart/form-data",
                ));
            }
        }
    }

    if draft.timeout_ms < limits::MIN_TIMEOUT_MS || draft.timeout_ms > limits::MAX_TIMEOUT_MS {
        issues.push(FieldIssue::new(
            "timeoutMs",
            format!(
                "Timeout must be between {} and {} ms",
                limits::MIN_TIMEOUT_MS,
                limits::MAX_TIMEOUT_MS
            ),
        ));
    }

    issues
}

/// Save adds optimistic concurrency preconditions to content validation.
pub fn validate_save_draft(draft: &RequestDraft) -> Vec<FieldIssue> {
    let mut issues = validate_request_content(draft);
    if let Some(name) = &draft.name {
        if let Err(issue) = normalize_request_name(name) {
            issues.push(issue);
        }
    }
    match (&draft.id, &draft.base_revision) {
        (Some(id), _) => {
            if !is_safe_local_id(id.as_str()) || !id.as_str().starts_with("req-") {
                issues.push(FieldIssue::new(
                    "id",
                    "Request id must be a stable req- identifier containing only ASCII letters, digits, '-' or '_'",
                ));
            }
            if draft.base_revision.as_deref().is_none_or(str::is_empty) {
                issues.push(FieldIssue::new(
                    "baseRevision",
                    "baseRevision is required when saving an existing request",
                ));
            }
        }
        (None, Some(_)) => issues.push(FieldIssue::new(
            "baseRevision",
            "baseRevision must be absent when creating a new request",
        )),
        (None, None) => {}
    }
    issues
}

pub fn validate_environment_content(
    name: &str,
    variables: &[EnvironmentVariable],
) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_valid_environment_name(name) {
        issues.push(FieldIssue::new(
            "name",
            "Environment name must be 1-128 bytes without leading/trailing whitespace or control characters",
        ));
    }
    for (index, variable) in variables.iter().enumerate() {
        if variable.enabled && !is_valid_variable_name(&variable.key) {
            issues.push(FieldIssue::new(
                format!("variables[{index}].key"),
                "Variable names must start with an ASCII letter or '_' and contain only ASCII letters, digits and '_'",
            ));
        }
        match variable.value_kind {
            EnvironmentVariableKind::Plain => {
                if variable.value.is_none() {
                    issues.push(FieldIssue::new(
                        format!("variables[{index}].value"),
                        "Plain variables require a value",
                    ));
                }
                if variable.secret_ref.is_some() {
                    issues.push(FieldIssue::new(
                        format!("variables[{index}].secretRef"),
                        "Plain variables must not define a secret reference",
                    ));
                }
            }
            EnvironmentVariableKind::Secret => {
                if variable.value.is_some() {
                    issues.push(FieldIssue::new(
                        format!("variables[{index}].value"),
                        "Secret variables must not contain a plaintext value",
                    ));
                }
                if variable.secret_ref.is_none() {
                    issues.push(FieldIssue::new(
                        format!("variables[{index}].secretRef"),
                        "Secret variables require a secret reference",
                    ));
                }
            }
        }
    }
    issues
}

/// Validates that every secret variable carries the canonical SecretRef derived from its
/// environment id and key (rejects foreign, swapped or tampered references).
pub fn validate_environment_variable_refs(
    env_id: &EnvironmentId,
    variables: &[EnvironmentVariable],
) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    for (index, variable) in variables.iter().enumerate() {
        if variable.value_kind != EnvironmentVariableKind::Secret {
            continue;
        }
        let Some(secret_ref) = variable.secret_ref.as_ref() else {
            continue;
        };
        match build_secret_ref(env_id, &variable.key) {
            Ok(expected) if *secret_ref == expected => {}
            _ => issues.push(FieldIssue::new(
                format!("variables[{index}].secretRef"),
                "secretRef does not match this environment variable",
            )),
        }
    }
    issues
}

/// Validates caller-supplied environment variables and derives canonical SecretRefs server-side.
/// Secret variables must not carry caller-provided `secretRef` or plaintext `value`; plain
/// variables must not carry `secretRef`.
pub fn prepare_environment_variables(
    env_id: &EnvironmentId,
    variables: &[EnvironmentVariable],
) -> Result<Vec<EnvironmentVariable>, Vec<FieldIssue>> {
    if !is_safe_environment_id(env_id.as_str()) {
        return Err(vec![FieldIssue::new(
            "environmentId",
            "Environment id must be a stable env- identifier containing only ASCII letters, digits, '-' or '_'",
        )]);
    }
    let mut issues = Vec::new();
    let mut prepared = Vec::with_capacity(variables.len());
    for (index, variable) in variables.iter().enumerate() {
        match variable.value_kind {
            EnvironmentVariableKind::Plain => {
                if variable.secret_ref.is_some() {
                    issues.push(FieldIssue::new(
                        format!("variables[{index}].secretRef"),
                        "Plain variables must not define a secret reference",
                    ));
                }
                prepared.push(variable.clone());
            }
            EnvironmentVariableKind::Secret => {
                if variable.value.is_some() {
                    issues.push(FieldIssue::new(
                        format!("variables[{index}].value"),
                        "Secret variables must not include a plaintext value",
                    ));
                }
                if variable.secret_ref.is_some() {
                    issues.push(FieldIssue::new(
                        format!("variables[{index}].secretRef"),
                        "Secret reference must not be supplied by the caller",
                    ));
                }
                if variable.key.is_empty() {
                    issues.push(FieldIssue::new(
                        format!("variables[{index}].key"),
                        "Secret variable names must not be empty",
                    ));
                    continue;
                }
                match build_secret_ref(env_id, &variable.key) {
                    Ok(secret_ref) => prepared.push(EnvironmentVariable {
                        key: variable.key.clone(),
                        enabled: variable.enabled,
                        value_kind: EnvironmentVariableKind::Secret,
                        value: None,
                        secret_ref: Some(secret_ref),
                    }),
                    Err(_) => issues.push(FieldIssue::new(
                        format!("variables[{index}].key"),
                        "Secret variable name cannot be mapped to a keychain account",
                    )),
                }
            }
        }
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    Ok(prepared)
}

pub fn validate_new_environment(name: &str) -> Vec<FieldIssue> {
    validate_environment_content(name, &[])
}

pub fn validate_environment_draft(draft: &EnvironmentDraft) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_safe_environment_id(draft.id.as_str()) {
        issues.push(FieldIssue::new(
            "environmentId",
            "Environment id must be a stable env- identifier containing only ASCII letters, digits, '-' or '_'",
        ));
    }
    if draft.base_revision.as_deref().is_none_or(str::is_empty) {
        issues.push(FieldIssue::new(
            "baseRevision",
            "baseRevision is required when updating an environment",
        ));
    }
    issues.extend(validate_environment_content(&draft.name, &draft.variables));
    issues.extend(validate_environment_variable_refs(
        &draft.id,
        &draft.variables,
    ));
    issues
}

pub fn is_valid_auth_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= limits::MAX_AUTH_NAME_BYTES
        && name.trim() == name
        && !name.chars().any(char::is_control)
}

pub fn is_valid_auth_username(username: &str) -> bool {
    !username.is_empty()
        && username.len() <= limits::MAX_AUTH_USERNAME_BYTES
        && !username.chars().any(char::is_control)
        && !username.contains(':')
}

pub fn is_valid_api_key_name(name: &str, location: ApiKeyLocation) -> bool {
    if name.is_empty() || name.len() > limits::MAX_API_KEY_NAME_BYTES || name.trim() != name {
        return false;
    }
    match location {
        ApiKeyLocation::Header => is_valid_header_name(name),
        ApiKeyLocation::Query => !name.chars().any(|ch| ch.is_control() || ch.is_whitespace()),
    }
}

/// Secret values are non-empty, bounded, and cannot inject header line breaks/NUL.
pub fn is_valid_secret_value(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= limits::MAX_SECRET_VALUE_BYTES
        && !value
            .bytes()
            .any(|byte| byte == 0 || byte == b'\r' || byte == b'\n')
}

pub fn validate_auth_config_spec(spec: &AuthConfigSpec) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    match spec.auth_type {
        AuthType::Bearer => {
            if spec.username.is_some() {
                issues.push(FieldIssue::new(
                    "username",
                    "Field is not allowed for bearer authentication",
                ));
            }
            if spec.api_key_name.is_some() {
                issues.push(FieldIssue::new(
                    "apiKeyName",
                    "Field is not allowed for bearer authentication",
                ));
            }
            if spec.api_key_location.is_some() {
                issues.push(FieldIssue::new(
                    "apiKeyLocation",
                    "Field is not allowed for bearer authentication",
                ));
            }
        }
        AuthType::Basic => {
            match spec.username.as_deref() {
                None => issues.push(FieldIssue::new(
                    "username",
                    "username is required for basic authentication",
                )),
                Some(username) if !is_valid_auth_username(username) => {
                    issues.push(FieldIssue::new(
                        "username",
                        "username must be 1-256 bytes without ':' or control characters",
                    ))
                }
                Some(_) => {}
            }
            if spec.api_key_name.is_some() {
                issues.push(FieldIssue::new(
                    "apiKeyName",
                    "Field is not allowed for basic authentication",
                ));
            }
            if spec.api_key_location.is_some() {
                issues.push(FieldIssue::new(
                    "apiKeyLocation",
                    "Field is not allowed for basic authentication",
                ));
            }
        }
        AuthType::ApiKey => {
            if spec.username.is_some() {
                issues.push(FieldIssue::new(
                    "username",
                    "Field is not allowed for apiKey authentication",
                ));
            }
            if spec.api_key_location.is_none() {
                issues.push(FieldIssue::new(
                    "apiKeyLocation",
                    "apiKeyLocation is required for apiKey authentication",
                ));
            }
            match (&spec.api_key_name, spec.api_key_location) {
                (None, _) => issues.push(FieldIssue::new(
                    "apiKeyName",
                    "apiKeyName is required for apiKey authentication",
                )),
                (Some(name), Some(location)) if !is_valid_api_key_name(name, location) => {
                    let message = match location {
                        ApiKeyLocation::Header => {
                            "apiKeyName must be 1-128 bytes using valid HTTP header token characters"
                        }
                        ApiKeyLocation::Query => {
                            "apiKeyName must be 1-128 bytes without whitespace or control characters"
                        }
                    };
                    issues.push(FieldIssue::new("apiKeyName", message));
                }
                _ => {}
            }
        }
    }
    issues
}

pub fn validate_auth_config_create(create: &AuthConfigCreate) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_valid_auth_name(&create.name) {
        issues.push(FieldIssue::new(
            "name",
            "Authentication name must be 1-128 bytes without leading/trailing whitespace or control characters",
        ));
    }
    issues.extend(validate_auth_config_spec(&create.spec));
    issues
}

pub fn validate_auth_config_draft(draft: &AuthConfigDraft) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_safe_auth_id(draft.id.as_str()) {
        issues.push(FieldIssue::new(
            "authId",
            "Authentication id must be auth- followed by 32 lowercase hex characters",
        ));
    }
    if draft.base_revision.as_deref().is_none_or(str::is_empty) {
        issues.push(FieldIssue::new(
            "baseRevision",
            "baseRevision is required when updating an authentication configuration",
        ));
    }
    issues.extend(validate_auth_config_create(&AuthConfigCreate {
        name: draft.name.clone(),
        spec: draft.spec.clone(),
    }));
    issues
}

/// Builds a normalized domain configuration and derives its canonical SecretRef from the id/type.
pub fn build_auth_config(
    id: AuthId,
    name: String,
    revision: String,
    spec: &AuthConfigSpec,
) -> Result<AuthConfig, Vec<FieldIssue>> {
    let mut issues = Vec::new();
    if !is_safe_auth_id(id.as_str()) {
        issues.push(FieldIssue::new(
            "authId",
            "Authentication id must be auth- followed by 32 lowercase hex characters",
        ));
    }
    issues.extend(validate_auth_config_create(&AuthConfigCreate {
        name: name.clone(),
        spec: spec.clone(),
    }));
    if revision.is_empty() {
        issues.push(FieldIssue::new("revision", "Revision must not be empty"));
    }
    if !issues.is_empty() {
        return Err(issues);
    }
    let params = match spec.auth_type {
        AuthType::Bearer => AuthParams::Bearer {
            token_secret_ref: auth_secret_ref(&id, AuthType::Bearer),
        },
        AuthType::Basic => AuthParams::Basic {
            username: spec.username.clone().unwrap_or_default(),
            password_secret_ref: auth_secret_ref(&id, AuthType::Basic),
        },
        AuthType::ApiKey => AuthParams::ApiKey {
            api_key_name: spec.api_key_name.clone().unwrap_or_default(),
            api_key_location: spec
                .api_key_location
                .expect("validated apiKey spec always carries a location"),
            api_key_value_secret_ref: auth_secret_ref(&id, AuthType::ApiKey),
        },
    };
    Ok(AuthConfig {
        id,
        name,
        revision,
        params,
    })
}

/// Validates stored/constructed auth configuration invariants, including SecretRef ownership.
pub fn validate_auth_config(config: &AuthConfig) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if !is_safe_auth_id(config.id.as_str()) {
        issues.push(FieldIssue::new(
            "authId",
            "Authentication id must be auth- followed by 32 lowercase hex characters",
        ));
    }
    if !is_valid_auth_name(&config.name) {
        issues.push(FieldIssue::new(
            "name",
            "Authentication name must be 1-128 bytes without leading/trailing whitespace or control characters",
        ));
    }
    if config.revision.is_empty() {
        issues.push(FieldIssue::new("revision", "Revision must not be empty"));
    }
    match &config.params {
        AuthParams::Bearer { token_secret_ref } => {
            if *token_secret_ref != auth_secret_ref(&config.id, AuthType::Bearer) {
                issues.push(FieldIssue::new(
                    "tokenSecretRef",
                    "tokenSecretRef does not match this authentication configuration",
                ));
            }
        }
        AuthParams::Basic {
            username,
            password_secret_ref,
        } => {
            if !is_valid_auth_username(username) {
                issues.push(FieldIssue::new(
                    "username",
                    "username must be 1-256 bytes without ':' or control characters",
                ));
            }
            if *password_secret_ref != auth_secret_ref(&config.id, AuthType::Basic) {
                issues.push(FieldIssue::new(
                    "passwordSecretRef",
                    "passwordSecretRef does not match this authentication configuration",
                ));
            }
        }
        AuthParams::ApiKey {
            api_key_name,
            api_key_location,
            api_key_value_secret_ref,
        } => {
            if !is_valid_api_key_name(api_key_name, *api_key_location) {
                issues.push(FieldIssue::new(
                    "apiKeyName",
                    "apiKeyName is invalid for the selected location",
                ));
            }
            if *api_key_value_secret_ref != auth_secret_ref(&config.id, AuthType::ApiKey) {
                issues.push(FieldIssue::new(
                    "apiKeyValueSecretRef",
                    "apiKeyValueSecretRef does not match this authentication configuration",
                ));
            }
        }
    }
    issues
}

/// Normalizes an optional `authRef`: absent or empty means "no authentication"; any other value
/// must be a valid `auth-<32hex>` identifier.
pub fn normalize_auth_ref(raw: Option<String>) -> Result<Option<AuthId>, FieldIssue> {
    match raw {
        None => Ok(None),
        Some(value) if value.is_empty() => Ok(None),
        Some(value) if is_safe_auth_id(&value) => Ok(Some(AuthId(value))),
        Some(_) => Err(FieldIssue::new(
            "authRef",
            "authRef must be a valid auth- identifier or empty",
        )),
    }
}

/// Returns one issue per enabled user header that collides (case-insensitively) with the header
/// the authentication configuration would inject. Disabled rows never conflict.
pub fn validate_auth_header_conflict(headers: &[KeyValue], config: &AuthConfig) -> Vec<FieldIssue> {
    let Some(injected) = config.params.injected_header_name() else {
        return Vec::new();
    };
    headers
        .iter()
        .enumerate()
        .filter(|(_, header)| header.enabled && header.key.eq_ignore_ascii_case(injected))
        .map(|(index, _)| {
            FieldIssue::new(
                format!("headers[{index}].value"),
                AUTH_HEADER_CONFLICT_MESSAGE,
            )
        })
        .collect()
}

pub fn keychain_error_to_app(error: KeychainError) -> AppError {
    match error {
        KeychainError::NotFound => AppError::secret_not_found(),
        KeychainError::Unavailable => AppError::keychain_unavailable(),
        KeychainError::Io => AppError::keychain_io(),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariableTextError {
    Undefined(String),
    InvalidName,
    EmptyName,
    Unclosed,
}

impl VariableTextError {
    pub fn field_message(&self) -> String {
        match self {
            Self::Undefined(name) => format!("Unresolved variable: {name}"),
            Self::InvalidName => {
                "Invalid variable name; use ASCII letters, digits and '_' (start with a letter or '_')".to_owned()
            }
            Self::EmptyName => "Variable name must not be empty".to_owned(),
            Self::Unclosed => "Unclosed variable reference".to_owned(),
        }
    }
}

/// First enabled row with the matching key wins; disabled rows are ignored. Duplicate keys are
/// preserved in storage but resolution is deterministic.
pub fn lookup_variable<'a>(variables: &'a [KeyValue], name: &str) -> Option<&'a str> {
    variables
        .iter()
        .find(|row| row.enabled && row.key == name)
        .map(|row| row.value.as_str())
}

enum LookupFailure {
    Text(VariableTextError),
    Keychain(AppError),
}

/// Single-pass variable interpolation shared by plain and secret resolution:
/// - `{{name}}` is replaced once (values are never re-scanned);
/// - `\{{` and `\}}` emit literal `{{` and `}}`; an unclosed `{{` is an error;
/// - empty or invalid names are errors; unmatched `}}` stays literal text.
fn interpolate_with<F>(text: &str, mut lookup: F) -> Result<String, LookupFailure>
where
    F: FnMut(&str) -> Result<String, LookupFailure>,
{
    let bytes = text.as_bytes();
    let mut output = String::with_capacity(text.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'\\' && bytes[index + 1..].starts_with(b"{{") {
            output.push_str("{{");
            index += 3;
        } else if bytes[index] == b'\\' && bytes[index + 1..].starts_with(b"}}") {
            output.push_str("}}");
            index += 3;
        } else if bytes[index..].starts_with(b"{{") {
            let name_start = index + 2;
            let Some(relative_end) = text[name_start..].find("}}") else {
                return Err(LookupFailure::Text(VariableTextError::Unclosed));
            };
            let name_end = name_start + relative_end;
            let name = &text[name_start..name_end];
            if name.is_empty() {
                return Err(LookupFailure::Text(VariableTextError::EmptyName));
            }
            if !is_valid_variable_name(name) {
                return Err(LookupFailure::Text(VariableTextError::InvalidName));
            }
            match lookup(name) {
                Ok(value) => output.push_str(&value),
                Err(error) => return Err(error),
            }
            index = name_end + 2;
        } else {
            let ch = text[index..]
                .chars()
                .next()
                .expect("index is always on a UTF-8 boundary");
            output.push(ch);
            index += ch.len_utf8();
        }
    }
    Ok(output)
}

/// Single-pass plaintext variable interpolation (V0.1-002 behavior, unchanged).
pub fn interpolate_variables(
    text: &str,
    variables: &[KeyValue],
) -> Result<String, VariableTextError> {
    interpolate_with(text, |name| match lookup_variable(variables, name) {
        Some(value) => Ok(value.to_owned()),
        None => Err(LookupFailure::Text(VariableTextError::Undefined(
            name.to_owned(),
        ))),
    })
    .map_err(|failure| match failure {
        LookupFailure::Text(error) => error,
        LookupFailure::Keychain(_) => {
            unreachable!("plain variable lookup never touches the keychain")
        }
    })
}

struct EnvironmentVariableLookup<'a> {
    variables: &'a [EnvironmentVariable],
    keychain: &'a dyn KeychainPort,
    cache: BTreeMap<String, String>,
    secret_values: Vec<String>,
}

impl EnvironmentVariableLookup<'_> {
    fn lookup(&mut self, name: &str) -> Result<String, LookupFailure> {
        let Some(variable) = self
            .variables
            .iter()
            .find(|row| row.enabled && row.key == name)
        else {
            return Err(LookupFailure::Text(VariableTextError::Undefined(
                name.to_owned(),
            )));
        };
        match variable.value_kind {
            EnvironmentVariableKind::Plain => Ok(variable.value.clone().unwrap_or_default()),
            EnvironmentVariableKind::Secret => {
                if let Some(value) = self.cache.get(name) {
                    return Ok(value.clone());
                }
                let Some(secret_ref) = variable.secret_ref.as_ref() else {
                    return Err(LookupFailure::Keychain(AppError::secret_not_found()));
                };
                let value = self
                    .keychain
                    .get_secret(secret_ref.account())
                    .map_err(|error| LookupFailure::Keychain(keychain_error_to_app(error)))?;
                self.cache.insert(name.to_owned(), value.clone());
                if !value.is_empty() && !self.secret_values.contains(&value) {
                    self.secret_values.push(value.clone());
                }
                Ok(value)
            }
        }
    }
}

fn resolve_field_text_lookup(
    field: &str,
    text: &str,
    lookup: &mut EnvironmentVariableLookup<'_>,
    issues: &mut Vec<FieldIssue>,
) -> Result<String, AppError> {
    match interpolate_with(text, |name| lookup.lookup(name)) {
        Ok(resolved) => Ok(resolved),
        Err(LookupFailure::Text(error)) => {
            issues.push(FieldIssue::new(field, error.field_message()));
            Ok(String::new())
        }
        Err(LookupFailure::Keychain(error)) => Err(error),
    }
}

fn resolve_key_values_lookup(
    prefix: &str,
    rows: &[KeyValue],
    lookup: &mut EnvironmentVariableLookup<'_>,
    issues: &mut Vec<FieldIssue>,
) -> Result<Vec<KeyValue>, AppError> {
    let mut resolved = Vec::with_capacity(rows.len());
    for (index, row) in rows.iter().enumerate() {
        let key =
            resolve_field_text_lookup(&format!("{prefix}[{index}].key"), &row.key, lookup, issues)?;
        let value = resolve_field_text_lookup(
            &format!("{prefix}[{index}].value"),
            &row.value,
            lookup,
            issues,
        )?;
        resolved.push(KeyValue {
            key,
            value,
            enabled: row.enabled,
        });
    }
    Ok(resolved)
}

/// Result of resolving a request draft: the interpolated draft plus every distinct plaintext
/// secret value read from the keychain during this resolution (in memory only, for redaction).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRequestDraft {
    pub draft: RequestDraft,
    pub secret_values: Vec<String>,
}

/// Resolves all request fields that participate in execution, in one non-recursive pass.
/// Plain variables keep V0.1-002 behavior; secret variables are read from the keychain only when
/// actually referenced (unreferenced secret rows never fail a request). Any unresolved reference
/// returns `VARIABLE_UNRESOLVED` with field paths and variable names only; keychain failures
/// return `SECRET_NOT_FOUND`/`KEYCHAIN_UNAVAILABLE`/`STORAGE_ERROR` without values or URLs.
pub fn resolve_request_draft_variables(
    draft: &RequestDraft,
    variables: &[EnvironmentVariable],
    keychain: &dyn KeychainPort,
) -> Result<ResolvedRequestDraft, AppError> {
    let mut issues = Vec::new();
    let mut lookup = EnvironmentVariableLookup {
        variables,
        keychain,
        cache: BTreeMap::new(),
        secret_values: Vec::new(),
    };
    let url = resolve_field_text_lookup("url", &draft.url, &mut lookup, &mut issues)?;
    let query = resolve_key_values_lookup("query", &draft.query, &mut lookup, &mut issues)?;
    let headers = resolve_key_values_lookup("headers", &draft.headers, &mut lookup, &mut issues)?;
    let path_params =
        resolve_key_values_lookup("pathParams", &draft.path_params, &mut lookup, &mut issues)?;
    let body = match draft.body_kind {
        BodyKind::Json | BodyKind::Raw | BodyKind::Xml | BodyKind::Graphql => {
            resolve_field_text_lookup("body", &draft.body, &mut lookup, &mut issues)?
        }
        BodyKind::None | BodyKind::FormUrlEncoded | BodyKind::Binary | BodyKind::FormData => {
            draft.body.clone()
        }
    };
    let form_fields = match draft.body_kind {
        BodyKind::FormUrlEncoded => {
            resolve_key_values_lookup("formFields", &draft.form_fields, &mut lookup, &mut issues)?
        }
        _ => draft.form_fields.clone(),
    };
    let mut multipart_fields = draft.multipart_fields.clone();
    if draft.body_kind == BodyKind::FormData {
        for (index, field) in multipart_fields.iter_mut().enumerate() {
            if field.enabled && field.kind == MultipartFieldKind::Text {
                field.value = resolve_field_text_lookup(
                    &format!("multipartFields[{index}].value"),
                    &field.value,
                    &mut lookup,
                    &mut issues,
                )?;
            }
        }
    }
    let graphql_variables = if draft.body_kind == BodyKind::Graphql {
        resolve_field_text_lookup(
            "graphqlVariables",
            &draft.graphql_variables,
            &mut lookup,
            &mut issues,
        )?
    } else {
        draft.graphql_variables.clone()
    };
    let graphql_operation_name = if draft.body_kind == BodyKind::Graphql {
        match draft.graphql_operation_name.as_deref() {
            Some(value) => Some(resolve_field_text_lookup(
                "graphqlOperationName",
                value,
                &mut lookup,
                &mut issues,
            )?),
            None => None,
        }
    } else {
        draft.graphql_operation_name.clone()
    };
    if !issues.is_empty() {
        return Err(AppError::variable_unresolved(issues));
    }
    Ok(ResolvedRequestDraft {
        draft: RequestDraft {
            id: draft.id.clone(),
            name: draft.name.clone(),
            method: draft.method.clone(),
            url,
            query,
            headers,
            body_kind: draft.body_kind,
            body,
            form_fields,
            path_params,
            multipart_fields,
            body_file_name: draft.body_file_name.clone(),
            graphql_variables,
            graphql_operation_name,
            hooks: draft.hooks.clone(),
            timeout_ms: draft.timeout_ms,
            base_revision: draft.base_revision.clone(),
            auth_ref: draft.auth_ref.clone(),
        },
        secret_values: lookup.secret_values,
    })
}

fn validate_url(raw: &str, issues: &mut Vec<FieldIssue>) {
    if raw.is_empty() {
        issues.push(FieldIssue::new("url", "URL is required"));
        return;
    }
    if raw.len() > limits::MAX_URL_BYTES {
        issues.push(FieldIssue::new(
            "url",
            format!("URL must be at most {} bytes", limits::MAX_URL_BYTES),
        ));
        return;
    }
    if raw.trim() != raw {
        issues.push(FieldIssue::new(
            "url",
            "URL must not contain leading or trailing whitespace",
        ));
        return;
    }
    match Url::parse(raw) {
        Ok(url)
            if matches!(url.scheme(), "http" | "https")
                && url.host_str().is_some_and(|h| !h.is_empty()) => {}
        _ => issues.push(FieldIssue::new(
            "url",
            "URL must be an absolute http:// or https:// URL with a host",
        )),
    }
}

pub fn is_valid_header_name(raw: &str) -> bool {
    !raw.is_empty()
        && raw.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(
                    byte,
                    b'!' | b'#'
                        | b'$'
                        | b'%'
                        | b'&'
                        | b'\''
                        | b'*'
                        | b'+'
                        | b'-'
                        | b'.'
                        | b'^'
                        | b'_'
                        | b'`'
                        | b'|'
                        | b'~'
                )
        })
}

pub fn is_valid_header_value(raw: &str) -> bool {
    raw.bytes()
        .all(|byte| byte == b'\t' || (0x20..=0x7e).contains(&byte) || byte >= 0x80)
}

/// Unique URL + independent query merge rule:
/// parsed URL query pairs first (order and duplicates kept), then enabled independent
/// query rows appended in order. Disabled query rows are ignored for execution.
pub fn resolve_url(raw_url: &str, query: &[KeyValue]) -> Option<String> {
    let mut url = Url::parse(raw_url).ok()?;
    let mut pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    let mut appended = false;
    for item in query.iter().filter(|item| item.enabled) {
        pairs.push((item.key.clone(), item.value.clone()));
        appended = true;
    }
    if appended {
        let mut serializer = url.query_pairs_mut();
        serializer.clear();
        serializer.extend_pairs(pairs);
    }
    Some(url.to_string())
}

const SENSITIVE_HEADER_KEYS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "api-key",
    "apikey",
    "token",
    "password",
    "secret",
];

fn is_sensitive_header_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    SENSITIVE_HEADER_KEYS
        .iter()
        .any(|needle| lower == *needle || lower.contains("token") || lower.contains("secret"))
}

const SENSITIVE_QUERY_NEEDLES: &[&str] = &[
    "token",
    "key",
    "secret",
    "password",
    "passwd",
    "auth",
    "signature",
    "sig",
    "credential",
];

fn is_sensitive_query_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    SENSITIVE_QUERY_NEEDLES
        .iter()
        .any(|needle| lower.contains(needle))
}

/// Replaces every occurrence of any non-empty sensitive value with `[REDACTED]`. Longest
/// values are replaced first so a shorter secret cannot partially mask a longer one.
pub fn redact_text_with_sensitive_values(text: &str, sensitive_values: &[String]) -> String {
    let mut secrets: Vec<&str> = sensitive_values
        .iter()
        .map(String::as_str)
        .filter(|value| !value.is_empty())
        .collect();
    secrets.sort_by_key(|value| std::cmp::Reverse(value.len()));
    let mut redacted = text.to_owned();
    for secret in secrets {
        if redacted.contains(secret) {
            redacted = redacted.replace(secret, "[REDACTED]");
        }
    }
    redacted
}

fn contains_sensitive_value(text: &str, sensitive_values: &[String]) -> bool {
    sensitive_values
        .iter()
        .any(|value| !value.is_empty() && text.contains(value.as_str()))
}

/// Minimal UTF-8 percent-decoder used only to detect percent-encoded secret values in URLs.
fn percent_decode_lossy(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' && index + 2 < bytes.len() {
            let high = (bytes[index + 1] as char).to_digit(16);
            let low = (bytes[index + 2] as char).to_digit(16);
            if let (Some(high), Some(low)) = (high, low) {
                decoded.push(((high << 4) | low) as u8);
                index += 3;
                continue;
            }
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

pub fn redact_header(header: &KeyValue) -> KeyValue {
    redact_header_with_forced(header, &[])
}

pub fn redact_header_with_forced(header: &KeyValue, forced_sensitive_names: &[String]) -> KeyValue {
    redact_header_with_forced_and_values(header, forced_sensitive_names, &[])
}

/// Redacts a header by forced/sensitive name (whole value) and by sensitive value set: any
/// header key or value containing a resolved secret is replaced, never position-dependent.
pub fn redact_header_with_forced_and_values(
    header: &KeyValue,
    forced_sensitive_names: &[String],
    sensitive_values: &[String],
) -> KeyValue {
    let forced = forced_sensitive_names
        .iter()
        .any(|name| name.eq_ignore_ascii_case(&header.key));
    let key_contains_secret = contains_sensitive_value(&header.key, sensitive_values);
    let redacted_key = redact_text_with_sensitive_values(&header.key, sensitive_values);
    if forced || is_sensitive_header_name(&header.key) || key_contains_secret {
        KeyValue {
            key: redacted_key,
            value: "[REDACTED]".to_owned(),
            enabled: header.enabled,
        }
    } else {
        KeyValue {
            key: redacted_key,
            value: redact_text_with_sensitive_values(&header.value, sensitive_values),
            enabled: header.enabled,
        }
    }
}

pub fn redact_url(raw: &str) -> String {
    redact_url_with_forced(raw, &[])
}

pub fn redact_url_with_forced(raw: &str, forced_sensitive_query_names: &[String]) -> String {
    redact_url_with_forced_and_values(raw, forced_sensitive_query_names, &[])
}

/// Redacts a URL: strips userinfo, redacts forced/sensitive query names, and replaces any query
/// key/value, path or fragment containing a resolved secret value (raw or percent-encoded).
pub fn redact_url_with_forced_and_values(
    raw: &str,
    forced_sensitive_query_names: &[String],
    sensitive_values: &[String],
) -> String {
    // Replace raw secret occurrences before parsing so a secret containing URL delimiters
    // (`&`, `#`, `?`, `/`) cannot be split across components and partially survive.
    let pre_redacted = redact_text_with_sensitive_values(raw, sensitive_values);
    let Ok(mut url) = Url::parse(&pre_redacted) else {
        return "[unparseable-url]".to_owned();
    };
    let _ = url.set_username("");
    let _ = url.set_password(None);
    if contains_sensitive_value(&percent_decode_lossy(url.path()), sensitive_values) {
        url.set_path("/[REDACTED]");
    }
    if let Some(fragment) = url.fragment() {
        if contains_sensitive_value(&percent_decode_lossy(fragment), sensitive_values) {
            url.set_fragment(Some("[REDACTED]"));
        }
    }
    if url.query().is_some() {
        let pairs: Vec<(String, String)> = url
            .query_pairs()
            .map(|(key, value)| {
                let owned_key = key.into_owned();
                let owned_value = value.into_owned();
                let key_contains_secret = contains_sensitive_value(&owned_key, sensitive_values);
                let forced = forced_sensitive_query_names
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(&owned_key));
                let final_key = if key_contains_secret {
                    "[REDACTED]".to_owned()
                } else {
                    owned_key.clone()
                };
                let final_value = if forced
                    || key_contains_secret
                    || is_sensitive_query_key(&owned_key)
                    || contains_sensitive_value(&owned_value, sensitive_values)
                {
                    "[REDACTED]".to_owned()
                } else {
                    owned_value
                };
                (final_key, final_value)
            })
            .collect();
        let mut serializer = url.query_pairs_mut();
        serializer.clear();
        serializer.extend_pairs(pairs);
    }
    redact_text_with_sensitive_values(url.as_str(), sensitive_values)
}

pub fn request_digest(method: &str, resolved_url: &str, headers: &[KeyValue]) -> RequestDigest {
    request_digest_with_redactions(method, resolved_url, headers, &[], &[], &[])
}

/// Builds the persisted redacted request digest. Forced names cover auth-injected headers/query
/// parameters whose names are user-defined and may not match the heuristic sensitive list.
/// `sensitive_values` carries resolved secret plaintexts to replace wherever they occur.
pub fn request_digest_with_redactions(
    method: &str,
    resolved_url: &str,
    headers: &[KeyValue],
    forced_header_names: &[String],
    forced_query_names: &[String],
    sensitive_values: &[String],
) -> RequestDigest {
    RequestDigest {
        method: method.to_owned(),
        url: redact_url_with_forced_and_values(resolved_url, forced_query_names, sensitive_values),
        headers: headers
            .iter()
            .map(|header| {
                redact_header_with_forced_and_values(header, forced_header_names, sensitive_values)
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoopKeychain;

    impl KeychainPort for NoopKeychain {
        fn set_secret(&self, _account: &str, _value: &str) -> Result<(), KeychainError> {
            Err(KeychainError::Unavailable)
        }

        fn get_secret(&self, _account: &str) -> Result<String, KeychainError> {
            Err(KeychainError::NotFound)
        }

        fn delete_secret(&self, _account: &str) -> Result<(), KeychainError> {
            Err(KeychainError::Unavailable)
        }

        fn list_accounts(&self) -> Result<Vec<String>, KeychainError> {
            Err(KeychainError::Unavailable)
        }
    }

    fn sample_draft() -> RequestDraft {
        RequestDraft {
            id: None,
            name: None,
            method: "POST".into(),
            url: "http://127.0.0.1:8787/echo".into(),
            query: vec![],
            headers: vec![KeyValue::enabled("Content-Type", "application/json")],
            body_kind: BodyKind::Json,
            body: "{\"a\":1}".into(),
            form_fields: vec![],
            hooks: RequestHooks::default(),
            timeout_ms: 30_000,
            base_revision: None,
            auth_ref: None,
            path_params: vec![],
            multipart_fields: vec![],
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
        }
    }

    #[test]
    fn timestamp_parses_offsets_to_utc_and_rejects_invalid() {
        let parsed = Timestamp::parse_rfc3339("2026-12-21T08:00:00+08:00").unwrap();
        assert_eq!(parsed.to_rfc3339(), "2026-12-21T00:00:00Z");
        assert!(Timestamp::parse_rfc3339("2026-12-21T00:00:00Z").is_ok());
        assert!(Timestamp::parse_rfc3339("2026-13-40T00:00:00Z").is_err());
        assert!(Timestamp::parse_rfc3339("2026-12-21 00:00:00").is_err());
        assert!(Timestamp::parse_rfc3339("not-a-time").is_err());
    }

    #[test]
    fn validation_accepts_minimal_post_and_rejects_bad_fields() {
        assert!(validate_request_content(&sample_draft()).is_empty());
        let mut bad = sample_draft();
        bad.method = "TRACE".into();
        bad.url = "file:///etc/passwd".into();
        bad.body = "{broken".into();
        bad.timeout_ms = 0;
        bad.headers.push(KeyValue::enabled("bad header", "x\r\ny"));
        let issues = validate_request_content(&bad);
        let fields: Vec<&str> = issues.iter().map(|issue| issue.field.as_str()).collect();
        assert!(fields.contains(&"method"));
        assert!(fields.contains(&"url"));
        assert!(fields.contains(&"body"));
        assert!(fields.contains(&"timeoutMs"));
        assert!(fields.contains(&"headers[1].key"));
        assert!(fields.contains(&"headers[1].value"));
    }

    #[test]
    fn method_whitelist_accepts_seven_methods_normalizes_case_and_rejects_invalid() {
        for method in ["GET", "POST", "PUT", "DELETE", "PATCH", "HEAD", "OPTIONS"] {
            let mut draft = sample_draft();
            draft.method = method.into();
            assert!(
                validate_request_content(&draft).is_empty(),
                "expected {method} to be valid"
            );
        }
        for lower in ["get", "post", "Put", "dElEtE", "patch", "head", "options"] {
            let mut draft = sample_draft();
            draft.method = lower.into();
            assert!(
                validate_request_content(&draft).is_empty(),
                "expected case-insensitive {lower} to be valid"
            );
        }
        assert_eq!(normalize_method("dElEtE"), "DELETE");
        assert_eq!(normalize_method("patch"), "PATCH");
        for bad in [
            "", "TRACE", "CONNECT", "GET POST", " get", "get ", "GET\n", "G3T", "读取",
        ] {
            let mut draft = sample_draft();
            draft.method = bad.into();
            let issues = validate_request_content(&draft);
            assert!(
                issues.iter().any(|issue| issue.field == "method"),
                "expected {bad:?} to be rejected"
            );
        }
    }

    #[test]
    fn form_fields_encode_w3c_urlencoded_skipping_disabled_and_keeping_duplicates() {
        let fields = vec![
            KeyValue::enabled("na me&=", "a b&c=d中文+%"),
            KeyValue {
                key: "off".into(),
                value: "must-not-appear".into(),
                enabled: false,
            },
            KeyValue::enabled("tag", "1"),
            KeyValue::enabled("tag", "2"),
            KeyValue::enabled("empty", ""),
        ];
        assert_eq!(
            encode_form_fields(&fields),
            "na+me%26%3D=a+b%26c%3Dd%E4%B8%AD%E6%96%87%2B%25&tag=1&tag=2&empty="
        );
        assert_eq!(encode_form_fields(&[]), "");
        assert_eq!(
            encode_form_fields(&[KeyValue {
                key: "off".into(),
                value: "x".into(),
                enabled: false,
            }]),
            ""
        );
    }

    #[test]
    fn form_urlencoded_rejects_conflicting_content_type_and_ignores_disabled_header() {
        let mut draft = sample_draft();
        draft.body_kind = BodyKind::FormUrlEncoded;
        draft.body = String::new();
        draft.form_fields = vec![KeyValue::enabled("a", "b")];
        draft.headers = vec![KeyValue::enabled("Content-Type", "application/json")];
        let issues = validate_request_content(&draft);
        assert!(issues.iter().any(|issue| issue.field == "headers[0].value"));

        draft.headers = vec![KeyValue::enabled(
            "content-type",
            "Application/X-WWW-Form-Urlencoded; charset=utf-8",
        )];
        assert!(validate_request_content(&draft).is_empty());

        draft.headers = vec![KeyValue {
            key: "Content-Type".into(),
            value: "text/plain".into(),
            enabled: false,
        }];
        assert!(validate_request_content(&draft).is_empty());
    }

    #[test]
    fn disabled_header_is_preserved_and_ignored_for_execution_validation() {
        let mut draft = sample_draft();
        draft.headers.push(KeyValue {
            key: "x disabled".into(),
            value: "a\r\nb".into(),
            enabled: false,
        });
        assert!(validate_request_content(&draft).is_empty());
    }

    #[test]
    fn save_requires_base_revision_for_existing_requests() {
        let mut draft = sample_draft();
        draft.id = Some(RequestId("req-abc".into()));
        let issues = validate_save_draft(&draft);
        assert!(issues.iter().any(|issue| issue.field == "baseRevision"));
        draft.base_revision = Some("rev-1".into());
        assert!(validate_save_draft(&draft).is_empty());

        let mut new_draft = sample_draft();
        new_draft.base_revision = Some("rev-1".into());
        assert!(validate_save_draft(&new_draft)
            .iter()
            .any(|issue| issue.field == "baseRevision"));
    }

    #[test]
    fn query_merge_rule_keeps_url_pairs_then_appends_enabled_rows() {
        let merged = resolve_url(
            "http://example.test/p?a=1&a=2",
            &[
                KeyValue::enabled("b", "3"),
                KeyValue {
                    key: "a".into(),
                    value: "4".into(),
                    enabled: false,
                },
                KeyValue::enabled("q", "a b"),
            ],
        )
        .unwrap();
        assert_eq!(merged, "http://example.test/p?a=1&a=2&b=3&q=a+b");
        let unchanged = resolve_url("http://example.test/p?a=1", &[]).unwrap();
        assert_eq!(unchanged, "http://example.test/p?a=1");
    }

    #[test]
    fn redaction_strips_credentials_and_secret_headers_but_keeps_structure() {
        let digest = request_digest(
            "POST",
            "http://alice:secret@example.test/api?token=abc&page=2",
            &[
                KeyValue::enabled("Authorization", "Bearer top-secret"),
                KeyValue::enabled("X-Custom", "visible"),
                KeyValue {
                    key: "Cookie".into(),
                    value: "sid=1".into(),
                    enabled: false,
                },
            ],
        );
        assert!(!digest.url.contains("alice"));
        assert!(!digest.url.contains("secret@"));
        assert!(digest.url.contains("page=2"));
        assert!(digest.url.contains("token=%5BREDACTED%5D"));
        assert_eq!(digest.headers[0].value, "[REDACTED]");
        assert_eq!(digest.headers[1].value, "visible");
        assert_eq!(digest.headers[2].value, "[REDACTED]");
        assert!(!digest.headers[2].enabled);
    }

    #[test]
    fn variable_names_allow_ascii_identifier_and_reject_empty_or_illegal_chars() {
        for valid in ["a", "A1", "_x", "base_url", "TOKEN_2"] {
            assert!(is_valid_variable_name(valid), "expected valid: {valid}");
        }
        for invalid in [
            "",
            "1abc",
            "a-b",
            "a b",
            "a.b",
            "a{{b",
            "变量",
            "a\nb",
            &"a".repeat(65),
        ] {
            assert!(
                !is_valid_variable_name(invalid),
                "expected invalid: {invalid:?}"
            );
        }
        assert!(is_safe_environment_id("env-default"));
        assert!(is_safe_environment_id(
            "env-0123456789abcdef0123456789abcdef"
        ));
        assert!(!is_safe_environment_id("env-"));
        assert!(!is_safe_environment_id("req-abc"));
        assert!(!is_safe_environment_id("env-../escape"));
        assert!(!is_safe_environment_id("env-a/b"));
    }

    #[test]
    fn interpolation_is_single_pass_handles_escapes_and_never_recurses() {
        let vars = vec![
            KeyValue::enabled("host", "example.test"),
            KeyValue::enabled("path", "api"),
            KeyValue::enabled("nested", "{{host}}/literal"),
            KeyValue::enabled("empty", ""),
            KeyValue::enabled("dup", "first"),
            KeyValue::enabled("dup", "second"),
            KeyValue {
                key: "off".into(),
                value: "disabled-value".into(),
                enabled: false,
            },
        ];
        assert_eq!(
            interpolate_variables("http://{{host}}/{{path}}?x={{empty}}", &vars).unwrap(),
            "http://example.test/api?x="
        );
        // Replacement values are not re-scanned: nested braces stay literal.
        assert_eq!(
            interpolate_variables("v={{nested}}", &vars).unwrap(),
            "v={{host}}/literal"
        );
        // Escaped braces become literal braces and are not expanded.
        assert_eq!(
            interpolate_variables(r"\{{host}} and \}} and {{host}}", &vars).unwrap(),
            "{{host}} and }} and example.test"
        );
        // Unmatched closing braces and lone backslashes stay literal.
        assert_eq!(
            interpolate_variables(r"a }} b \ c", &vars).unwrap(),
            r"a }} b \ c"
        );
        // First enabled row wins; disabled rows are ignored.
        assert_eq!(interpolate_variables("{{dup}}", &vars).unwrap(), "first");
        assert!(matches!(
            interpolate_variables("{{off}}", &vars),
            Err(VariableTextError::Undefined(name)) if name == "off"
        ));
    }

    #[test]
    fn interpolation_rejects_unclosed_empty_invalid_and_undefined_references() {
        let vars = vec![KeyValue::enabled("known", "value")];
        assert_eq!(
            interpolate_variables("http://x/{{known", &vars),
            Err(VariableTextError::Unclosed)
        );
        assert_eq!(
            interpolate_variables("{{}}", &vars),
            Err(VariableTextError::EmptyName)
        );
        assert_eq!(
            interpolate_variables("{{bad-name}}", &vars),
            Err(VariableTextError::InvalidName)
        );
        assert_eq!(
            interpolate_variables("prefix {{missing}} suffix", &vars),
            Err(VariableTextError::Undefined("missing".into()))
        );
        assert_eq!(
            interpolate_variables("{{bad-name}}", &vars)
                .unwrap_err()
                .field_message(),
            "Invalid variable name; use ASCII letters, digits and '_' (start with a letter or '_')"
        );
    }

    #[test]
    fn environment_validation_checks_name_ids_base_revision_and_enabled_keys() {
        assert!(validate_new_environment("Staging").is_empty());
        for bad in ["", " Staging", "Staging ", "a\nb", &"x".repeat(129)] {
            assert!(
                validate_new_environment(bad)
                    .iter()
                    .any(|issue| issue.field == "name"),
                "expected invalid name: {bad:?}"
            );
        }
        let draft = EnvironmentDraft {
            id: EnvironmentId("env-0123456789abcdef0123456789abcdef".into()),
            name: "Staging".into(),
            variables: vec![
                EnvironmentVariable::plain("region", "eu", true),
                EnvironmentVariable::plain("disabled blank", "ok", false),
            ],
            base_revision: Some("rev-1".into()),
        };
        assert!(validate_environment_draft(&draft).is_empty());

        let mut bad = draft.clone();
        bad.id = EnvironmentId("../escape".into());
        bad.name = "  ".into();
        bad.base_revision = None;
        bad.variables = vec![EnvironmentVariable::plain("bad-name", "x", true)];
        let issues = validate_environment_draft(&bad);
        let fields: Vec<&str> = issues.iter().map(|issue| issue.field.as_str()).collect();
        assert!(fields.contains(&"environmentId"));
        assert!(fields.contains(&"name"));
        assert!(fields.contains(&"baseRevision"));
        assert!(fields.contains(&"variables[0].key"));
    }

    #[test]
    fn resolve_request_draft_variables_rewrites_fields_and_reports_names_only() {
        let mut draft = sample_draft();
        draft.url = "http://{{host}}/v1/{{missing}}?token=visible-secret".into();
        draft.query = vec![KeyValue::enabled("q", "{{region}}")];
        draft.headers = vec![KeyValue::enabled("X-Env", "{{region}}")];
        draft.body = "{\"region\":\"{{region}}\"}".into();
        let vars = vec![
            EnvironmentVariable::plain("host", "example.test", true),
            EnvironmentVariable::plain("region", "eu-west", true),
        ];
        let error = resolve_request_draft_variables(&draft, &vars, &NoopKeychain).unwrap_err();
        assert_eq!(error.code, error_codes::VARIABLE_UNRESOLVED);
        assert!(!error.retryable);
        assert!(error.details.is_empty());
        assert_eq!(error.field_errors[0].field, "url");
        assert_eq!(
            error.field_errors[0].message,
            "Unresolved variable: missing"
        );
        let serialized = format!("{:?}", error);
        assert!(!serialized.contains("visible-secret"));
        assert!(!serialized.contains("eu-west"));

        draft.url = "http://{{host}}/v1/users?page=2".into();
        let resolved = resolve_request_draft_variables(&draft, &vars, &NoopKeychain).unwrap();
        assert_eq!(resolved.draft.url, "http://example.test/v1/users?page=2");
        assert_eq!(resolved.draft.query[0].value, "eu-west");
        assert_eq!(resolved.draft.headers[0].value, "eu-west");
        assert_eq!(resolved.draft.body, "{\"region\":\"eu-west\"}");
        assert!(resolved.secret_values.is_empty());

        let mut form = draft.clone();
        form.body_kind = BodyKind::FormUrlEncoded;
        form.body = "unused {{missing}}".into();
        form.form_fields = vec![KeyValue::enabled("field", "{{region}}")];
        let resolved_form = resolve_request_draft_variables(&form, &vars, &NoopKeychain).unwrap();
        assert_eq!(resolved_form.draft.form_fields[0].value, "eu-west");
        assert_eq!(resolved_form.draft.body, "unused {{missing}}");
    }

    fn sample_auth_id() -> AuthId {
        AuthId("auth-0123456789abcdef0123456789abcdef".into())
    }

    #[test]
    fn secret_ref_parses_and_serializes_only_canonical_keychain_uris() {
        let uri = "keychain://apix-rust/auth/auth-0123456789abcdef0123456789abcdef/token";
        let parsed = SecretRef::parse(uri).unwrap();
        assert_eq!(
            parsed.account(),
            "auth/auth-0123456789abcdef0123456789abcdef/token"
        );
        assert_eq!(parsed.to_uri(), uri);
        assert_eq!(parsed.to_string(), uri);
        assert_eq!(uri.parse::<SecretRef>().unwrap(), parsed);

        let from_account = SecretRef::from_account("auth/A_b-1/password").unwrap();
        assert_eq!(
            from_account.to_uri(),
            "keychain://apix-rust/auth/A_b-1/password"
        );
        assert_eq!(SecretRef::from_account("a/b").unwrap().account(), "a/b");

        for bad in [
            "",
            "keychain://apix-rust/",
            "keychain://other/auth/auth-0123456789abcdef0123456789abcdef/token",
            "keychain://apix-rust/auth//token",
            "keychain://apix-rust/auth/token/",
            "keychain://apix-rust//auth/token",
            "keychain://apix-rust/auth/../token",
            "keychain://apix-rust/../escape",
            "keychain://apix-rust/auth/./token",
            "keychain://apix-rust/auth\\token",
            "keychain://apix-rust/auth/token%2f..",
            "keychain://apix-rust/auth/token?x=1",
            "keychain://apix-rust/auth/token#frag",
            "keychain://apix-rust/auth/tok en",
            "keychain://apix-rust/auth/token\n",
            "keychain://apix_rust/auth/token",
            "keychain://apix-rust/auth/",
            "keychain://apix-rust/..",
            "KEYCHAIN://apix-rust/auth/token",
        ] {
            assert!(
                SecretRef::parse(bad).is_err(),
                "expected invalid SecretRef: {bad:?}"
            );
        }
        for bad_account in [
            "", "a//b", "/a", "a/", "a/../b", "a/./b", "a\\b", "a/b?c", "a/ b", "a/%2e%2e",
        ] {
            assert!(
                SecretRef::from_account(bad_account).is_err(),
                "expected unsafe account: {bad_account:?}"
            );
        }
        assert!(is_safe_secret_account(&format!("a/{}", "x".repeat(64))));
        assert!(!is_safe_secret_account(&format!("a/{}", "x".repeat(65))));
        assert!(!is_safe_secret_account(&("a/".repeat(8) + "x")));
        assert!(is_safe_secret_account(&("a/".repeat(7) + "ab")));
        assert!(!is_safe_secret_account(&format!(
            "{}/{}/{}",
            "a".repeat(60),
            "b".repeat(60),
            "c".repeat(60)
        )));
    }

    #[test]
    fn auth_ids_accounts_and_prefixes_are_deterministic_and_validated() {
        let id = sample_auth_id();
        assert_eq!(
            auth_secret_account(&id, AuthType::Bearer),
            "auth/auth-0123456789abcdef0123456789abcdef/token"
        );
        assert_eq!(
            auth_secret_account(&id, AuthType::Basic),
            "auth/auth-0123456789abcdef0123456789abcdef/password"
        );
        assert_eq!(
            auth_secret_account(&id, AuthType::ApiKey),
            "auth/auth-0123456789abcdef0123456789abcdef/apiKey"
        );
        for auth_type in [AuthType::Bearer, AuthType::Basic, AuthType::ApiKey] {
            let reference = auth_secret_ref(&id, auth_type);
            assert!(reference.account().starts_with(&auth_account_prefix(&id)));
            assert!(is_safe_secret_account(reference.account()));
            assert_eq!(SecretRef::parse(&reference.to_uri()).unwrap(), reference);
        }
        assert_eq!(
            auth_account_prefix(&id),
            "auth/auth-0123456789abcdef0123456789abcdef/"
        );
        assert!(auth_account_prefix_is_valid(
            "auth/auth-0123456789abcdef0123456789abcdef/"
        ));
        for bad in [
            "auth/../",
            "auth/auth-0123/",
            "auth//",
            "auth/auth-0123456789ABCDEF0123456789ABCDEF/",
            "env/env-default/",
        ] {
            assert!(
                !auth_account_prefix_is_valid(bad),
                "expected invalid prefix: {bad}"
            );
        }
        assert!(!is_safe_auth_id("auth-"));
        assert!(!is_safe_auth_id("auth-0123456789ABCDEF0123456789ABCDEF"));
        assert!(!is_safe_auth_id("../auth-0123456789abcdef0123456789abcdef"));
        assert!(!is_safe_auth_id("env-0123456789abcdef0123456789abcdef"));
    }

    #[test]
    fn auth_config_spec_enforces_type_field_mutual_exclusion() {
        assert!(validate_auth_config_spec(&AuthConfigSpec::bearer()).is_empty());

        let bearer_with_extras = AuthConfigSpec {
            auth_type: AuthType::Bearer,
            username: Some("user".into()),
            api_key_name: Some("X-Key".into()),
            api_key_location: Some(ApiKeyLocation::Header),
        };
        let fields: Vec<String> = validate_auth_config_spec(&bearer_with_extras)
            .into_iter()
            .map(|issue| issue.field)
            .collect();
        assert_eq!(fields, vec!["username", "apiKeyName", "apiKeyLocation"]);

        let basic = AuthConfigSpec {
            auth_type: AuthType::Basic,
            username: Some("alice".into()),
            api_key_name: None,
            api_key_location: None,
        };
        assert!(validate_auth_config_spec(&basic).is_empty());

        let mut bad_basic = basic.clone();
        bad_basic.username = None;
        assert_eq!(validate_auth_config_spec(&bad_basic)[0].field, "username");
        bad_basic.username = Some("alice:secret".into());
        assert_eq!(validate_auth_config_spec(&bad_basic)[0].field, "username");
        bad_basic.username = Some("alice".into());
        bad_basic.api_key_name = Some("X-Key".into());
        assert_eq!(validate_auth_config_spec(&bad_basic)[0].field, "apiKeyName");

        let api_key_header = AuthConfigSpec {
            auth_type: AuthType::ApiKey,
            username: None,
            api_key_name: Some("X-Api-Key".into()),
            api_key_location: Some(ApiKeyLocation::Header),
        };
        assert!(validate_auth_config_spec(&api_key_header).is_empty());

        let mut missing_location = api_key_header.clone();
        missing_location.api_key_location = None;
        let fields: Vec<String> = validate_auth_config_spec(&missing_location)
            .into_iter()
            .map(|issue| issue.field)
            .collect();
        assert!(fields.contains(&"apiKeyLocation".to_owned()));

        let mut bad_header = api_key_header.clone();
        bad_header.api_key_name = Some("X Api Key".into());
        assert_eq!(
            validate_auth_config_spec(&bad_header)[0].field,
            "apiKeyName"
        );

        let api_key_query = AuthConfigSpec {
            auth_type: AuthType::ApiKey,
            username: None,
            api_key_name: Some("api_key".into()),
            api_key_location: Some(ApiKeyLocation::Query),
        };
        assert!(validate_auth_config_spec(&api_key_query).is_empty());

        let mut bad_query = api_key_query;
        bad_query.api_key_name = Some("api key".into());
        assert_eq!(validate_auth_config_spec(&bad_query)[0].field, "apiKeyName");

        let mut bad_extra = api_key_header;
        bad_extra.username = Some("user".into());
        assert!(validate_auth_config_spec(&bad_extra)
            .iter()
            .any(|issue| issue.field == "username"));
    }

    #[test]
    fn build_auth_config_derives_canonical_secret_refs_and_rejects_invalid_input() {
        let id = sample_auth_id();
        let specs = [
            (
                AuthConfigSpec::bearer(),
                auth_secret_ref(&id, AuthType::Bearer),
            ),
            (
                AuthConfigSpec {
                    auth_type: AuthType::Basic,
                    username: Some("alice".into()),
                    api_key_name: None,
                    api_key_location: None,
                },
                auth_secret_ref(&id, AuthType::Basic),
            ),
            (
                AuthConfigSpec {
                    auth_type: AuthType::ApiKey,
                    username: None,
                    api_key_name: Some("X-Key".into()),
                    api_key_location: Some(ApiKeyLocation::Header),
                },
                auth_secret_ref(&id, AuthType::ApiKey),
            ),
        ];
        for (spec, expected_ref) in specs {
            let config =
                build_auth_config(id.clone(), "Name".into(), "rev-1".into(), &spec).unwrap();
            assert_eq!(config.secret_ref(), &expected_ref);
            assert!(validate_auth_config(&config).is_empty());
        }
        assert!(build_auth_config(
            AuthId("../escape".into()),
            "Name".into(),
            "rev-1".into(),
            &AuthConfigSpec::bearer()
        )
        .is_err());
        assert!(build_auth_config(
            id.clone(),
            " Name ".into(),
            "rev-1".into(),
            &AuthConfigSpec::bearer()
        )
        .is_err());
        assert!(build_auth_config(
            id.clone(),
            "Name".into(),
            String::new(),
            &AuthConfigSpec::bearer()
        )
        .is_err());

        let mut config =
            build_auth_config(id, "Name".into(), "rev-1".into(), &AuthConfigSpec::bearer())
                .unwrap();
        if let AuthParams::Bearer { token_secret_ref } = &mut config.params {
            *token_secret_ref =
                SecretRef::from_account("auth/auth-ffffffffffffffffffffffffffffffff/token")
                    .unwrap();
        }
        let issues = validate_auth_config(&config);
        assert!(issues.iter().any(|issue| issue.field == "tokenSecretRef"));

        let invalid_create = AuthConfigCreate {
            name: " ".into(),
            spec: AuthConfigSpec {
                auth_type: AuthType::Basic,
                username: None,
                api_key_name: None,
                api_key_location: None,
            },
        };
        let fields: Vec<String> = validate_auth_config_create(&invalid_create)
            .into_iter()
            .map(|issue| issue.field)
            .collect();
        assert_eq!(fields, vec!["name", "username"]);
    }

    #[test]
    fn auth_header_conflict_is_case_insensitive_and_ignores_disabled_rows() {
        let id = sample_auth_id();
        let bearer = build_auth_config(
            id.clone(),
            "Bearer".into(),
            "rev-1".into(),
            &AuthConfigSpec::bearer(),
        )
        .unwrap();
        let headers = vec![
            KeyValue::enabled("Accept", "application/json"),
            KeyValue::enabled("authorization", "Bearer user-supplied"),
            KeyValue {
                key: "Authorization".into(),
                value: "disabled".into(),
                enabled: false,
            },
        ];
        let issues = validate_auth_header_conflict(&headers, &bearer);
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].field, "headers[1].value");
        assert_eq!(issues[0].message, AUTH_HEADER_CONFLICT_MESSAGE);

        let disabled_only = vec![KeyValue {
            key: "Authorization".into(),
            value: "x".into(),
            enabled: false,
        }];
        assert!(validate_auth_header_conflict(&disabled_only, &bearer).is_empty());

        let api_key_header = build_auth_config(
            id.clone(),
            "Key".into(),
            "rev-1".into(),
            &AuthConfigSpec {
                auth_type: AuthType::ApiKey,
                username: None,
                api_key_name: Some("X-Api-Key".into()),
                api_key_location: Some(ApiKeyLocation::Header),
            },
        )
        .unwrap();
        let with_conflict = vec![KeyValue::enabled("x-api-key", "manual")];
        assert_eq!(
            validate_auth_header_conflict(&with_conflict, &api_key_header)[0].field,
            "headers[0].value"
        );

        let api_key_query = build_auth_config(
            id,
            "Key".into(),
            "rev-1".into(),
            &AuthConfigSpec {
                auth_type: AuthType::ApiKey,
                username: None,
                api_key_name: Some("api_key".into()),
                api_key_location: Some(ApiKeyLocation::Query),
            },
        )
        .unwrap();
        assert!(validate_auth_header_conflict(&with_conflict, &api_key_query).is_empty());
        assert!(validate_auth_header_conflict(
            &[KeyValue::enabled("api_key", "manual")],
            &api_key_query
        )
        .is_empty());
    }

    #[test]
    fn auth_ref_normalization_and_keychain_error_mapping() {
        assert_eq!(normalize_auth_ref(None).unwrap(), None);
        assert_eq!(normalize_auth_ref(Some(String::new())).unwrap(), None);
        assert_eq!(
            normalize_auth_ref(Some("auth-0123456789abcdef0123456789abcdef".into())).unwrap(),
            Some(sample_auth_id())
        );
        let error = normalize_auth_ref(Some("../auth-0123456789abcdef0123456789abcdef".into()))
            .unwrap_err();
        assert_eq!(error.field, "authRef");

        let not_found = keychain_error_to_app(KeychainError::NotFound);
        assert_eq!(not_found.code, error_codes::SECRET_NOT_FOUND);
        assert!(!not_found.retryable);
        assert_eq!(not_found.message, "Secret was not found");
        let unavailable = keychain_error_to_app(KeychainError::Unavailable);
        assert_eq!(unavailable.code, error_codes::KEYCHAIN_UNAVAILABLE);
        assert!(!unavailable.retryable);
        let io = keychain_error_to_app(KeychainError::Io);
        assert_eq!(io.code, error_codes::STORAGE_ERROR);
        assert!(!io.retryable);
        assert!(!io.message.contains("secret"));

        for bad in [
            "",
            "line\nbreak",
            "nul\0byte",
            &"x".repeat(limits::MAX_SECRET_VALUE_BYTES + 1),
        ] {
            assert!(!is_valid_secret_value(bad));
        }
        assert!(is_valid_secret_value(
            &"x".repeat(limits::MAX_SECRET_VALUE_BYTES)
        ));
    }

    #[test]
    fn request_digest_with_forced_redactions_hides_custom_auth_names() {
        let headers = vec![
            KeyValue::enabled("X-Custom-Auth", "value-that-must-be-hidden"),
            KeyValue::enabled("X-Visible", "ok"),
        ];
        let digest = request_digest_with_redactions(
            "GET",
            "http://127.0.0.1:8787/echo?mode=fast&custom_key=value-that-must-be-hidden",
            &headers,
            &["X-Custom-Auth".to_owned()],
            &["custom_key".to_owned()],
            &[],
        );
        let custom = digest
            .headers
            .iter()
            .find(|header| header.key == "X-Custom-Auth")
            .unwrap();
        assert_eq!(custom.value, "[REDACTED]");
        let visible = digest
            .headers
            .iter()
            .find(|header| header.key == "X-Visible")
            .unwrap();
        assert_eq!(visible.value, "ok");
        assert!(digest.url.contains("mode=fast"));
        assert!(!digest.url.contains("value-that-must-be-hidden"));
        assert!(digest.url.contains("REDACTED"));
    }

    struct MapKeychain {
        entries: std::sync::Mutex<BTreeMap<String, String>>,
        failure: Option<KeychainError>,
    }

    impl MapKeychain {
        fn with(entries: &[(&str, &str)]) -> Self {
            Self {
                entries: std::sync::Mutex::new(
                    entries
                        .iter()
                        .map(|(account, value)| ((*account).to_owned(), (*value).to_owned()))
                        .collect(),
                ),
                failure: None,
            }
        }

        fn failing(error: KeychainError) -> Self {
            Self {
                entries: std::sync::Mutex::new(BTreeMap::new()),
                failure: Some(error),
            }
        }
    }

    impl KeychainPort for MapKeychain {
        fn set_secret(&self, account: &str, value: &str) -> Result<(), KeychainError> {
            if let Some(error) = self.failure {
                return Err(error);
            }
            self.entries
                .lock()
                .unwrap()
                .insert(account.to_owned(), value.to_owned());
            Ok(())
        }

        fn get_secret(&self, account: &str) -> Result<String, KeychainError> {
            if let Some(error) = self.failure {
                return Err(error);
            }
            self.entries
                .lock()
                .unwrap()
                .get(account)
                .cloned()
                .ok_or(KeychainError::NotFound)
        }

        fn delete_secret(&self, account: &str) -> Result<(), KeychainError> {
            if let Some(error) = self.failure {
                return Err(error);
            }
            match self.entries.lock().unwrap().remove(account) {
                Some(_) => Ok(()),
                None => Err(KeychainError::NotFound),
            }
        }

        fn list_accounts(&self) -> Result<Vec<String>, KeychainError> {
            if let Some(error) = self.failure {
                return Err(error);
            }
            Ok(self.entries.lock().unwrap().keys().cloned().collect())
        }
    }

    #[test]
    fn sha256_and_environment_secret_ref_derivation_are_deterministic() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let env_id = EnvironmentId("env-0123456789abcdef0123456789abcdef".into());
        assert_eq!(
            env_secret_account(&env_id, "api_token").unwrap(),
            format!("env/{}/api_token", env_id.0)
        );
        assert_eq!(
            env_secret_account(&env_id, "api-token").unwrap(),
            format!("env/{}/api-token", env_id.0)
        );
        let unicode_ref = build_secret_ref(&env_id, "中文密钥").unwrap();
        assert_eq!(
            unicode_ref.account(),
            "env/env-0123456789abcdef0123456789abcdef/sha256-faa2e293b33b28a363eee4ae856dd1af"
        );
        assert_eq!(
            unicode_ref.to_uri(),
            "keychain://apix-rust/env/env-0123456789abcdef0123456789abcdef/sha256-faa2e293b33b28a363eee4ae856dd1af"
        );
        // Stable across repeated derivations.
        assert_eq!(build_secret_ref(&env_id, "中文密钥").unwrap(), unicode_ref);
        assert_eq!(
            build_secret_ref(&env_id, "令牌").unwrap().account(),
            "env/env-0123456789abcdef0123456789abcdef/sha256-f1bc00c830ab22ee72af0b6b12f9eefe"
        );
        // Reserved prefix keeps direct and hashed namespaces disjoint.
        assert_eq!(
            build_secret_ref(&env_id, "sha256-abc").unwrap().account(),
            "env/env-0123456789abcdef0123456789abcdef/sha256-9724df822ed995e604ba30218e206bb4"
        );
        assert_eq!(
            build_secret_ref(&env_id, "api token").unwrap().account(),
            "env/env-0123456789abcdef0123456789abcdef/sha256-1bd92bd8d40a0975598d732ac2c6bae5"
        );
        let other_env = EnvironmentId("env-11111111111111111111111111111111".into());
        assert_ne!(
            build_secret_ref(&other_env, "中文密钥").unwrap(),
            unicode_ref
        );
        assert!(is_safe_secret_account(unicode_ref.account()));
        assert!(build_secret_ref(&EnvironmentId("../bad".into()), "key").is_err());
        assert!(build_secret_ref(&env_id, "").is_err());

        assert_eq!(
            env_secret_account_prefix(&env_id),
            "env/env-0123456789abcdef0123456789abcdef/"
        );
        assert!(env_secret_account_prefix_is_valid(
            "env/env-0123456789abcdef0123456789abcdef/"
        ));
        assert!(!env_secret_account_prefix_is_valid("env/../"));
        assert!(!env_secret_account_prefix_is_valid(
            "auth/auth-0123456789abcdef0123456789abcdef/"
        ));
        assert!(secret_account_prefix_is_valid(
            "auth/auth-0123456789abcdef0123456789abcdef/"
        ));
        assert!(secret_account_prefix_is_valid(
            "env/env-0123456789abcdef0123456789abcdef/"
        ));
    }

    #[test]
    fn environment_variable_plain_secret_exclusion_and_server_derived_refs() {
        let env_id = EnvironmentId("env-0123456789abcdef0123456789abcdef".into());
        assert!(validate_environment_content(
            "Staging",
            &[EnvironmentVariable::plain("region", "", true)]
        )
        .is_empty());

        let plain_missing_value = EnvironmentVariable {
            key: "a".into(),
            enabled: true,
            value_kind: EnvironmentVariableKind::Plain,
            value: None,
            secret_ref: None,
        };
        let issues = validate_environment_content("S", &[plain_missing_value]);
        assert!(issues
            .iter()
            .any(|issue| issue.field == "variables[0].value"));

        let plain_with_ref = EnvironmentVariable {
            key: "a".into(),
            enabled: true,
            value_kind: EnvironmentVariableKind::Plain,
            value: Some("x".into()),
            secret_ref: Some(build_secret_ref(&env_id, "a").unwrap()),
        };
        let issues = validate_environment_content("S", &[plain_with_ref]);
        assert!(issues
            .iter()
            .any(|issue| issue.field == "variables[0].secretRef"));

        let secret_with_value = EnvironmentVariable {
            key: "api_token".into(),
            enabled: true,
            value_kind: EnvironmentVariableKind::Secret,
            value: Some("plaintext-not-allowed".into()),
            secret_ref: Some(build_secret_ref(&env_id, "api_token").unwrap()),
        };
        let issues = validate_environment_content("S", &[secret_with_value]);
        assert!(issues
            .iter()
            .any(|issue| issue.field == "variables[0].value"));

        let secret_without_ref = EnvironmentVariable {
            key: "api_token".into(),
            enabled: true,
            value_kind: EnvironmentVariableKind::Secret,
            value: None,
            secret_ref: None,
        };
        let issues = validate_environment_content("S", &[secret_without_ref]);
        assert!(issues
            .iter()
            .any(|issue| issue.field == "variables[0].secretRef"));

        // Callers cannot supply secretRef or plaintext for a secret variable; server derives it.
        let caller_secret_with_value = EnvironmentVariable {
            key: "api_token".into(),
            enabled: true,
            value_kind: EnvironmentVariableKind::Secret,
            value: Some("caller-plaintext".into()),
            secret_ref: None,
        };
        let caller_secret_with_ref = EnvironmentVariable {
            key: "other_token".into(),
            enabled: true,
            value_kind: EnvironmentVariableKind::Secret,
            value: None,
            secret_ref: Some(build_secret_ref(&env_id, "other_token").unwrap()),
        };
        let issues = prepare_environment_variables(
            &env_id,
            &[caller_secret_with_value, caller_secret_with_ref],
        )
        .unwrap_err();
        let fields: Vec<&str> = issues.iter().map(|issue| issue.field.as_str()).collect();
        assert!(fields.contains(&"variables[0].value"));
        assert!(fields.contains(&"variables[1].secretRef"));

        let caller = EnvironmentVariable {
            key: "api_token".into(),
            enabled: true,
            value_kind: EnvironmentVariableKind::Secret,
            value: None,
            secret_ref: None,
        };
        let prepared = prepare_environment_variables(&env_id, &[caller]).unwrap();
        assert_eq!(
            prepared[0].secret_ref,
            Some(build_secret_ref(&env_id, "api_token").unwrap())
        );
        assert_eq!(prepared[0].value, None);
        assert!(validate_environment_draft(&EnvironmentDraft {
            id: env_id.clone(),
            name: "S".into(),
            variables: prepared.clone(),
            base_revision: Some("rev-1".into()),
        })
        .is_empty());

        let mut wrong_ref = prepared;
        wrong_ref[0].secret_ref = Some(build_secret_ref(&env_id, "different").unwrap());
        let issues = validate_environment_variable_refs(&env_id, &wrong_ref);
        assert!(issues
            .iter()
            .any(|issue| issue.field == "variables[0].secretRef"));
    }

    #[test]
    fn secret_variables_resolve_on_reference_and_fail_closed_without_leaking() {
        let env_id = EnvironmentId("env-0123456789abcdef0123456789abcdef".into());
        let secret = "synthetic-env-secret-value-42";
        let token_ref = build_secret_ref(&env_id, "api_token").unwrap();
        let unused_ref = build_secret_ref(&env_id, "unused_token").unwrap();
        let vars = vec![
            EnvironmentVariable::plain("host", "example.test", true),
            EnvironmentVariable::secret("api_token", token_ref.clone(), true),
            // Enabled but unreferenced secret with no keychain entry must not fail resolution.
            EnvironmentVariable::secret("unused_token", unused_ref.clone(), true),
            EnvironmentVariable {
                key: "disabled_secret".into(),
                enabled: false,
                value_kind: EnvironmentVariableKind::Secret,
                value: None,
                secret_ref: Some(build_secret_ref(&env_id, "disabled_secret").unwrap()),
            },
        ];
        let keychain = MapKeychain::with(&[(token_ref.account(), secret)]);

        let mut input = sample_draft();
        input.method = "POST".into();
        input.url = "http://{{host}}/echo?token={{api_token}}".into();
        input.query = vec![KeyValue::enabled("q", "{{api_token}}")];
        input.headers = vec![KeyValue::enabled("X-Token", "Bearer {{api_token}}")];
        input.body_kind = BodyKind::Raw;
        input.body = "token={{api_token}}".into();
        let resolved = resolve_request_draft_variables(&input, &vars, &keychain).unwrap();
        assert_eq!(
            resolved.draft.url,
            format!("http://example.test/echo?token={secret}")
        );
        assert_eq!(resolved.draft.query[0].value, secret);
        assert_eq!(resolved.draft.headers[0].value, format!("Bearer {secret}"));
        assert_eq!(resolved.draft.body, format!("token={secret}"));
        assert_eq!(resolved.secret_values, vec![secret.to_owned()]);

        let mut form = input.clone();
        form.body_kind = BodyKind::FormUrlEncoded;
        form.body = String::new();
        form.form_fields = vec![KeyValue::enabled("field", "{{api_token}}")];
        let resolved_form = resolve_request_draft_variables(&form, &vars, &keychain).unwrap();
        assert_eq!(resolved_form.draft.form_fields[0].value, secret);

        // Missing, unavailable and IO keychain errors abort with fixed messages and no leak.
        let mut missing = sample_draft();
        missing.url = "http://example.test/echo?token={{api_token}}".into();
        let empty = MapKeychain::with(&[]);
        let error = resolve_request_draft_variables(&missing, &vars, &empty).unwrap_err();
        assert_eq!(error.code, error_codes::SECRET_NOT_FOUND);
        assert!(!error.retryable);
        assert_eq!(error.message, "Secret was not found");
        assert!(!format!("{error:?}").contains(secret));
        assert!(!error.message.contains("example.test"));

        let unavailable = MapKeychain::failing(KeychainError::Unavailable);
        let error = resolve_request_draft_variables(&missing, &vars, &unavailable).unwrap_err();
        assert_eq!(error.code, error_codes::KEYCHAIN_UNAVAILABLE);
        assert!(!error.retryable);

        let io = MapKeychain::failing(KeychainError::Io);
        let error = resolve_request_draft_variables(&missing, &vars, &io).unwrap_err();
        assert_eq!(error.code, error_codes::STORAGE_ERROR);

        // Disabled rows never participate; plain behavior unchanged.
        let mut disabled_ref = sample_draft();
        disabled_ref.url = "http://example.test/{{disabled_secret}}".into();
        let error = resolve_request_draft_variables(&disabled_ref, &vars, &keychain).unwrap_err();
        assert_eq!(error.code, error_codes::VARIABLE_UNRESOLVED);
        assert_eq!(error.field_errors[0].field, "url");
    }

    #[test]
    fn sensitive_value_redaction_covers_url_query_headers_path_and_body_text() {
        let secret = "s3cr3t value&more";
        let safe_url = resolve_url(
            "http://127.0.0.1:8787/echo?mode=fast",
            &[KeyValue::enabled("custom", secret)],
        )
        .unwrap();
        assert!(!safe_url.contains(secret));
        let headers = vec![
            KeyValue::enabled("X-Trace", format!("Bearer {secret}")),
            KeyValue::enabled("X-Safe", "visible"),
        ];
        let digest = request_digest_with_redactions(
            "GET",
            &safe_url,
            &headers,
            &[],
            &[],
            &[secret.to_owned()],
        );
        assert!(!digest.url.contains("s3cr3t"));
        assert!(!digest.url.contains("value%26more"));
        assert!(digest.url.contains("mode=fast"));
        assert!(digest.url.contains("REDACTED"));
        assert_eq!(digest.headers[0].value, "Bearer [REDACTED]");
        assert_eq!(digest.headers[1].value, "visible");

        let path_url = format!("http://127.0.0.1:8787/path/{secret}");
        let path_digest =
            request_digest_with_redactions("GET", &path_url, &[], &[], &[], &[secret.to_owned()]);
        assert!(!path_digest.url.contains("s3cr3t"));
        assert!(path_digest.url.contains("REDACTED"));

        let key_url = resolve_url(
            "http://127.0.0.1:8787/echo",
            &[KeyValue::enabled(secret, "1")],
        )
        .unwrap();
        let key_digest =
            request_digest_with_redactions("GET", &key_url, &[], &[], &[], &[secret.to_owned()]);
        assert!(!key_digest.url.contains("s3cr3t"));
        assert!(key_digest.url.contains("REDACTED"));

        let body = format!("{{\"token\":\"{secret}\",\"ok\":true}}");
        let redacted = redact_text_with_sensitive_values(&body, &[secret.to_owned()]);
        assert_eq!(redacted, "{\"token\":\"[REDACTED]\",\"ok\":true}");

        // Forced auth names still redact even when no sensitive value matches.
        let forced = request_digest_with_redactions(
            "GET",
            "http://127.0.0.1:8787/echo?custom_key=plain",
            &[KeyValue::enabled("X-Custom-Auth", "plain")],
            &["X-Custom-Auth".to_owned()],
            &["custom_key".to_owned()],
            &[],
        );
        assert_eq!(forced.headers[0].value, "[REDACTED]");
        assert!(forced.url.contains("REDACTED"));
    }

    fn folder(id: &str, name: &str, children: Vec<CollectionNode>) -> CollectionNode {
        CollectionNode::Folder {
            id: id.to_owned(),
            name: name.to_owned(),
            children,
        }
    }

    fn request_node(id: &str) -> CollectionNode {
        CollectionNode::Request {
            request_id: id.to_owned(),
        }
    }

    #[test]
    fn collection_and_folder_id_grammar_and_name_normalization() {
        assert!(is_safe_collection_id(
            "col-0123456789abcdef0123456789abcdef"
        ));
        assert!(is_safe_collection_id("col-default"));
        assert!(!is_safe_collection_id(
            "col-0123456789ABCDEF0123456789abcdef"
        ));
        assert!(!is_safe_collection_id("col-abc"));
        assert!(!is_safe_collection_id(
            "col-0123456789abcdef0123456789abcdef/x"
        ));
        assert!(is_safe_folder_id("fld-0123456789abcdef0123456789abcdef"));
        assert!(!is_safe_folder_id("fld-default"));
        assert!(is_safe_revision("rev-0123456789abcdef0123456789abcdef"));
        assert!(!is_safe_revision("rev-1"));

        assert_eq!(normalize_collection_name("  Auth  ").unwrap(), "Auth");
        assert_eq!(normalize_folder_name("  文件夹  ").unwrap(), "文件夹");
        assert_eq!(normalize_request_name(" Login ").unwrap(), "Login");
        assert!(normalize_collection_name("   ").is_err());
        assert!(normalize_folder_name("a\nb").is_err());
        assert!(normalize_request_name("a\tb").is_err());
        assert!(normalize_collection_name(&"a".repeat(128)).is_ok());
        assert!(normalize_collection_name(&"a".repeat(129)).is_err());
    }

    #[test]
    fn collection_tree_traversal_derives_dfs_request_ids_and_counts_nodes() {
        let nodes = vec![
            folder(
                "fld-11111111111111111111111111111111",
                "Auth",
                vec![
                    request_node("req-11111111111111111111111111111111"),
                    folder(
                        "fld-22222222222222222222222222222222",
                        "Login",
                        vec![request_node("req-22222222222222222222222222222222")],
                    ),
                ],
            ),
            request_node("req-33333333333333333333333333333333"),
        ];
        assert_eq!(
            collection_request_ids(&nodes),
            vec![
                "req-11111111111111111111111111111111",
                "req-22222222222222222222222222222222",
                "req-33333333333333333333333333333333",
            ]
        );
        assert_eq!(count_collection_nodes(&nodes), 5);
        assert!(validate_collection_tree(&nodes).is_empty());
        assert!(tree_contains_request(
            &nodes,
            "req-22222222222222222222222222222222"
        ));
        assert!(!tree_contains_request(&nodes, "req-missing"));
        assert!(find_folder(&nodes, "fld-22222222222222222222222222222222").is_some());
        assert_eq!(
            parent_folder_depth(&nodes, "fld-22222222222222222222222222222222"),
            Some(1)
        );
        assert_eq!(subtree_folder_height(&nodes[0]), 2);
        assert_eq!(subtree_folder_height(&nodes[1]), 0);
    }

    #[test]
    fn collection_tree_validation_rejects_duplicates_bad_ids_depth_and_node_limit() {
        let duplicate_folder = vec![
            folder("fld-11111111111111111111111111111111", "A", vec![]),
            folder("fld-11111111111111111111111111111111", "B", vec![]),
        ];
        assert!(!validate_collection_tree(&duplicate_folder).is_empty());

        let duplicate_request = vec![
            request_node("req-11111111111111111111111111111111"),
            request_node("req-11111111111111111111111111111111"),
        ];
        assert!(!validate_collection_tree(&duplicate_request).is_empty());

        let bad_request = vec![request_node("req-bad/id")];
        assert!(!validate_collection_tree(&bad_request).is_empty());

        let mut eight = request_node("req-11111111111111111111111111111111");
        for index in 0..8 {
            let id = format!("fld-{:032x}", index + 1);
            eight = folder(&id, "F", vec![eight]);
        }
        assert!(validate_collection_tree(&[eight.clone()]).is_empty());

        let nine = folder("fld-22222222222222222222222222222222", "F", vec![eight]);
        assert!(!validate_collection_tree(&[nine]).is_empty());

        let many: Vec<CollectionNode> = (0..=limits::MAX_COLLECTION_NODES)
            .map(|index| request_node(&format!("req-{:032x}", index + 1)))
            .collect();
        let issues = validate_collection_tree(&many);
        assert!(issues.iter().any(|issue| issue.field == "nodes"));
    }

    #[test]
    fn saved_example_ids_names_validation_and_response_redaction() {
        assert!(is_safe_example_id("ex-0123456789abcdef0123456789abcdef"));
        assert!(!is_safe_example_id("ex-0123"));
        assert!(!is_safe_example_id("req-0123456789abcdef0123456789abcdef"));
        assert!(!is_safe_example_id("ex-0123456789ABCDEF0123456789abcdef"));
        assert!(!is_safe_example_id("ex-0123456789abcdef0123456789abcde/"));
        assert!(!is_safe_example_id("col-default"));

        assert_eq!(normalize_example_name("  Login  ").unwrap(), "Login");
        assert!(normalize_example_name("   ").is_err());
        assert!(normalize_example_name("bad\nname").is_err());
        assert!(normalize_example_name(&"a".repeat(128)).is_ok());
        assert!(normalize_example_name(&"a".repeat(129)).is_err());

        let source = RequestDraft {
            id: Some(RequestId("req-0123456789abcdef0123456789abcdef".into())),
            name: Some("Login".into()),
            method: "post".into(),
            url: "http://127.0.0.1:8787/login".into(),
            query: vec![KeyValue::enabled("q", "1")],
            headers: vec![KeyValue::enabled("Accept", "application/json")],
            body_kind: BodyKind::Json,
            body: "{\"user\":\"demo\"}".into(),
            form_fields: vec![],
            hooks: RequestHooks {
                pre_request: None,
                post_response: Some("hook".into()),
            },
            timeout_ms: 5000,
            base_revision: Some("rev-1".into()),
            auth_ref: Some("auth-0123456789abcdef0123456789abcdef".into()),
            path_params: vec![],
            multipart_fields: vec![],
            body_file_name: None,
            graphql_variables: String::new(),
            graphql_operation_name: None,
        };
        let snapshot = SavedExampleRequest::from_request_draft(&source);
        assert_eq!(snapshot.method, "POST");
        assert_eq!(snapshot.timeout_ms, 5000);
        assert_eq!(snapshot.post_response_script.as_deref(), Some("hook"));
        assert_eq!(
            snapshot.auth_ref.as_deref(),
            Some("auth-0123456789abcdef0123456789abcdef")
        );
        let draft = snapshot.to_request_draft();
        assert_eq!(draft.id, None);
        assert_eq!(draft.name, None);
        assert_eq!(draft.base_revision, None);
        assert_eq!(draft.url, source.url);
        assert_eq!(draft.hooks.post_response.as_deref(), Some("hook"));
        assert!(validate_saved_example_request_storage(&snapshot).is_empty());

        // Unresolved variable templates are structurally valid on disk.
        let mut templated = snapshot.clone();
        templated.method = "POST".into();
        templated.url = "{{base}}/ok".into();
        templated.headers = vec![KeyValue::enabled("{{header_name}}", "{{header_value}}")];
        templated.body = "{{payload}}".into();
        templated.auth_ref = Some("auth-0123456789abcdef0123456789abcdef".into());
        assert!(validate_saved_example_request_storage(&templated).is_empty());

        let mut invalid = snapshot.clone();
        invalid.method = "TRACE".into();
        invalid.url = "".into();
        invalid.headers = vec![KeyValue::enabled("bad\r\nname", "bad\r\nvalue")];
        invalid.timeout_ms = 0;
        invalid.auth_ref = Some("bad-auth".into());
        let issues = validate_saved_example_request_storage(&invalid);
        for field in [
            "method",
            "url",
            "headers[0].key",
            "headers[0].value",
            "timeoutMs",
            "authRef",
        ] {
            assert!(
                issues.iter().any(|issue| issue.field == field),
                "missing issue for {field}: {issues:?}"
            );
        }
        let mut too_long_url = snapshot.clone();
        too_long_url.url = format!(
            "http://127.0.0.1:8787/{}",
            "a".repeat(limits::MAX_URL_BYTES)
        );
        assert!(validate_saved_example_request_storage(&too_long_url)
            .iter()
            .any(|issue| issue.field == "url"));
        let mut too_many_headers = snapshot.clone();
        too_many_headers.headers =
            vec![KeyValue::enabled("X-Test", "value"); limits::MAX_HEADERS + 1];
        assert!(validate_saved_example_request_storage(&too_many_headers)
            .iter()
            .any(|issue| issue.field == "headers"));

        let header = |key: &str, value: &str| SavedResponseHeader {
            key: key.into(),
            value: value.into(),
        };
        let mut response = SavedExampleResponse {
            status: 200,
            headers: vec![
                header("Set-Cookie", "session=secret"),
                header("X-Trace", "keep"),
                header("authorization", "Bearer abc"),
                header("Proxy-Authorization", "Basic abc"),
                header("X-Api-Key", "key"),
                header("x-auth-token", "tok"),
                header("X-Access-Token", "acc"),
                header("COOKIE", "a=b"),
                header("Set-Cookie", "second=secret"),
            ],
            body: "{\"ok\":true}".into(),
            body_truncated: false,
            body_invalid_utf8: false,
            body_bytes: 42,
            duration_ms: Some(8),
        };
        assert!(validate_saved_example_response(&response).is_empty());
        redact_saved_response_headers(&mut response);
        let pairs: Vec<(&str, &str)> = response
            .headers
            .iter()
            .map(|header| (header.key.as_str(), header.value.as_str()))
            .collect();
        assert_eq!(
            pairs,
            vec![
                ("Set-Cookie", "[REDACTED]"),
                ("X-Trace", "keep"),
                ("authorization", "[REDACTED]"),
                ("Proxy-Authorization", "[REDACTED]"),
                ("X-Api-Key", "[REDACTED]"),
                ("x-auth-token", "[REDACTED]"),
                ("X-Access-Token", "[REDACTED]"),
                ("COOKIE", "[REDACTED]"),
                ("Set-Cookie", "[REDACTED]"),
            ]
        );
        assert_eq!(response.body, "{\"ok\":true}");

        let mut bad_status = response.clone();
        bad_status.status = 99;
        assert!(validate_saved_example_response(&bad_status)
            .iter()
            .any(|issue| issue.field == "response.status"));
        bad_status.status = 600;
        assert!(validate_saved_example_response(&bad_status)
            .iter()
            .any(|issue| issue.field == "response.status"));
        let mut max_body = response.clone();
        max_body.body = "a".repeat(limits::MAX_EXAMPLE_RESPONSE_BODY_BYTES);
        assert!(validate_saved_example_response(&max_body).is_empty());
        max_body.body.push('a');
        let issues = validate_saved_example_response(&max_body);
        assert!(issues.iter().any(|issue| issue.field == "response.body"));

        let mut bad_headers = response.clone();
        bad_headers.headers = vec![
            SavedResponseHeader {
                key: "Bad Header".into(),
                value: "ok".into(),
            },
            SavedResponseHeader {
                key: "X-Injected".into(),
                value: "a\r\nb".into(),
            },
            SavedResponseHeader {
                key: "X-Nul".into(),
                value: "a\0b".into(),
            },
        ];
        let issues = validate_saved_example_response(&bad_headers);
        assert!(issues
            .iter()
            .any(|issue| issue.field == "response.headers[0].key"));
        assert!(issues
            .iter()
            .any(|issue| issue.field == "response.headers[1].value"));
        assert!(issues
            .iter()
            .any(|issue| issue.field == "response.headers[2].value"));

        let mut too_many_response_headers = response.clone();
        too_many_response_headers.headers = vec![
            SavedResponseHeader {
                key: "X-Test".into(),
                value: "ok".into(),
            };
            limits::MAX_HEADERS + 1
        ];
        let issues = validate_saved_example_response(&too_many_response_headers);
        assert!(issues.iter().any(|issue| issue.field == "response.headers"));

        let mut huge_response_headers = response.clone();
        huge_response_headers.headers = vec![SavedResponseHeader {
            key: "X-Big".into(),
            value: "a".repeat(limits::MAX_RESPONSE_HEADER_BYTES),
        }];
        let issues = validate_saved_example_response(&huge_response_headers);
        assert!(issues.iter().any(|issue| issue.field == "response.headers"));

        let conflict = AppError::example_conflict(Some("rev-current"));
        assert_eq!(conflict.code, error_codes::SAVE_CONFLICT);
        assert_eq!(
            conflict.details.get("currentRevision").map(String::as_str),
            Some("rev-current")
        );
        assert_eq!(
            AppError::example_conflict(None)
                .details
                .get("currentRevision")
                .map(String::as_str),
            Some("null")
        );
        let missing = AppError::example_not_found();
        assert_eq!(missing.code, error_codes::EXAMPLE_NOT_FOUND);
        assert_eq!(missing.message, "Saved example was not found");
        assert!(!missing.retryable);
    }
    #[test]
    fn path_placeholders_scan_replace_encode_and_validate() {
        assert_eq!(
            extract_path_placeholders(
                "http://127.0.0.1:8787/users/:id/items/{slug}?q=:notpath#:frag"
            ),
            vec!["id", "slug"]
        );
        assert_eq!(
            extract_path_placeholders("http://host:8787/api/{{envVar}}/:id/{user_id}"),
            vec!["id", "user_id"]
        );
        assert_eq!(
            extract_path_placeholders("http://{hostVar}:8787/api/:id"),
            vec!["id"]
        );
        assert!(extract_path_placeholders("http://127.0.0.1:8787/foo:bar/baz").is_empty());

        assert_eq!(encode_path_segment("a/b?c#d% e"), "a%2Fb%3Fc%23d%25%20e");
        assert_eq!(encode_path_segment("中文"), "%E4%B8%AD%E6%96%87");
        let params = vec![
            KeyValue::enabled("id", "a/b?c#d%"),
            KeyValue {
                key: "slug".into(),
                value: "中文".into(),
                enabled: true,
            },
            KeyValue {
                key: "unused".into(),
                value: "ignored".into(),
                enabled: true,
            },
        ];
        assert!(validate_path_params(&params).is_empty());
        assert!(validate_path_placeholders(
            "http://127.0.0.1:8787/users/:id/files/{slug}?q=1",
            &params
        )
        .is_empty());
        let replaced =
            replace_path_placeholders("http://127.0.0.1:8787/users/:id/files/{slug}?q=1", &params)
                .unwrap();
        assert_eq!(
            replaced,
            "http://127.0.0.1:8787/users/a%2Fb%3Fc%23d%25/files/%E4%B8%AD%E6%96%87?q=1"
        );

        let missing = validate_path_placeholders(
            "http://127.0.0.1:8787/users/:id/{slug}",
            &[KeyValue::enabled("id", "1")],
        );
        assert_eq!(missing.len(), 1);
        assert_eq!(missing[0].field, "pathParams.slug");
        let disabled_missing = validate_path_placeholders(
            "http://127.0.0.1:8787/users/:id",
            &[KeyValue {
                key: "id".into(),
                value: "1".into(),
                enabled: false,
            }],
        );
        assert_eq!(disabled_missing[0].field, "pathParams.id");
        assert!(replace_path_placeholders(
            "http://127.0.0.1:8787/users/:id",
            &[KeyValue {
                key: "id".into(),
                value: "1".into(),
                enabled: false,
            }]
        )
        .is_err());

        let invalid = vec![
            KeyValue::enabled("1bad", "x"),
            KeyValue::enabled("dup", "x"),
            KeyValue::enabled("dup", "y"),
            KeyValue::enabled("big", "a".repeat(limits::MAX_PATH_PARAM_VALUE_BYTES + 1)),
        ];
        let issues = validate_path_params(&invalid);
        assert!(issues
            .iter()
            .any(|issue| issue.field == "pathParams[0].key"));
        assert!(issues
            .iter()
            .any(|issue| issue.field == "pathParams[2].key"));
        assert!(issues
            .iter()
            .any(|issue| issue.field == "pathParams[3].value"));
        let too_many = vec![KeyValue::enabled("k", "v"); limits::MAX_PATH_PARAMS + 1];
        assert!(validate_path_params(&too_many)
            .iter()
            .any(|issue| issue.field == "pathParams"));
    }

    #[test]
    fn body_kind_extensions_validate_binary_graphql_and_multipart() {
        use base64::Engine as _;

        assert!(is_valid_single_file_name("file.txt"));
        assert!(is_valid_single_file_name("  file.txt  "));
        assert!(!is_valid_single_file_name("../evil.txt"));
        assert!(!is_valid_single_file_name("a/b.txt"));
        assert!(!is_valid_single_file_name("a\\b.txt"));
        assert!(!is_valid_single_file_name("bad\nname.txt"));
        for reserved in ["CON", "con.txt", "PRN", "AUX", "NUL", "COM1", "LPT9"] {
            assert!(!is_valid_single_file_name(reserved), "{reserved}");
        }
        assert!(!is_valid_single_file_name("bad?.txt"));
        assert!(!is_valid_single_file_name(
            &"a".repeat(limits::MAX_FILE_NAME_BYTES + 1)
        ));
        assert!(is_valid_media_type("application/json"));
        assert!(is_valid_media_type("text/plain; charset=utf-8"));
        assert!(!is_valid_media_type("not-a-type"));
        assert!(!is_valid_media_type("text/plain\r\n"));
        assert!(!is_valid_media_type("text/plain; charset"));

        let engine = base64::engine::general_purpose::STANDARD;
        assert_eq!(decode_base64_strict("aGVsbG8=").unwrap(), b"hello".to_vec());
        assert!(decode_base64_strict("not base64!").is_none());
        assert!(decode_base64_strict("aGVsbG8").is_none());
        assert!(decode_base64_strict("aGVsbG8===").is_none());
        assert!(decode_base64_strict("aGVs bG8=").is_none());

        let mut draft = RequestDraft {
            id: None,
            name: None,
            method: "POST".into(),
            url: "http://127.0.0.1:8787/upload".into(),
            query: vec![],
            headers: vec![],
            body_kind: BodyKind::Binary,
            body: engine.encode(b"\x00\x01\xffbinary"),
            form_fields: vec![],
            path_params: vec![],
            multipart_fields: vec![],
            body_file_name: Some("data.bin".into()),
            graphql_variables: String::new(),
            graphql_operation_name: None,
            hooks: RequestHooks::default(),
            timeout_ms: 5_000,
            base_revision: None,
            auth_ref: None,
        };
        assert!(validate_request_content(&draft).is_empty());
        draft.body = "not-base64!!".into();
        assert!(validate_request_content(&draft)
            .iter()
            .any(|issue| issue.field == "body"));
        let mut huge = vec![0u8; limits::MAX_BINARY_BODY_BYTES + 1];
        huge[0] = 1;
        draft.body = engine.encode(&huge);
        assert!(validate_request_content(&draft)
            .iter()
            .any(|issue| issue.field == "body"));
        draft.body = engine.encode(b"ok");
        draft.body_file_name = Some("../evil.bin".into());
        assert!(validate_request_content(&draft)
            .iter()
            .any(|issue| issue.field == "bodyFileName"));

        let mut graphql = draft.clone();
        graphql.body_kind = BodyKind::Graphql;
        graphql.body = "query Q($id: ID!) { user(id: $id) { id } }".into();
        graphql.graphql_variables = "{\"id\":\"1\"}".into();
        graphql.graphql_operation_name = Some("Q".into());
        graphql.body_file_name = None;
        assert!(validate_request_content(&graphql).is_empty());
        let envelope = build_graphql_body(
            &graphql.body,
            &graphql.graphql_variables,
            graphql.graphql_operation_name.as_deref(),
        )
        .unwrap();
        let parsed: serde_json::Value = serde_json::from_slice(&envelope).unwrap();
        assert_eq!(parsed["query"], graphql.body.as_str());
        assert_eq!(parsed["variables"]["id"], "1");
        assert_eq!(parsed["operationName"], "Q");
        let no_op = build_graphql_body("query { ok }", "", None).unwrap();
        let no_op_json: serde_json::Value = serde_json::from_slice(&no_op).unwrap();
        assert!(no_op_json.get("operationName").is_none());
        assert_eq!(no_op_json["variables"], serde_json::json!({}));

        let mut empty_query = graphql.clone();
        empty_query.body = "   ".into();
        assert!(validate_request_content(&empty_query)
            .iter()
            .any(|issue| issue.field == "body"));
        let mut bad_json = graphql.clone();
        bad_json.graphql_variables = "{bad".into();
        assert!(validate_request_content(&bad_json)
            .iter()
            .any(|issue| issue.field == "graphqlVariables"));
        let mut array_vars = graphql.clone();
        array_vars.graphql_variables = "[]".into();
        assert!(validate_request_content(&array_vars)
            .iter()
            .any(|issue| issue.field == "graphqlVariables"));
        let mut bad_op = graphql.clone();
        bad_op.graphql_operation_name = Some("bad\nname".into());
        assert!(validate_request_content(&bad_op)
            .iter()
            .any(|issue| issue.field == "graphqlOperationName"));
        let mut huge_vars = graphql.clone();
        huge_vars.graphql_variables = format!(
            "{{\"a\":\"{}\"}}",
            "x".repeat(limits::MAX_GRAPHQL_VARIABLES_BYTES)
        );
        assert!(validate_request_content(&huge_vars)
            .iter()
            .any(|issue| issue.field == "graphqlVariables"));

        let file_bytes = b"file-content\x00\xff";
        let file_field = MultipartField {
            key: "file".into(),
            kind: MultipartFieldKind::File,
            value: engine.encode(file_bytes),
            file_name: Some("hello.txt".into()),
            content_type: Some("text/plain".into()),
            enabled: true,
        };
        let text_field = MultipartField {
            key: "name".into(),
            kind: MultipartFieldKind::Text,
            value: "apix".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        };
        let disabled = MultipartField {
            key: "skipped".into(),
            kind: MultipartFieldKind::Text,
            value: "ignored".into(),
            file_name: None,
            content_type: None,
            enabled: false,
        };
        let fields = vec![text_field.clone(), disabled, file_field.clone()];
        assert!(validate_multipart_fields(&fields).is_empty());
        let body = encode_multipart_body(&fields, "BOUND").unwrap();
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("--BOUND\r\n"));
        assert!(text.contains("Content-Disposition: form-data; name=\"name\""));
        assert!(text.contains("Content-Type: text/plain; charset=utf-8\r\n\r\napix\r\n"));
        assert!(text.contains("name=\"file\"; filename=\"hello.txt\""));
        assert!(text.contains("Content-Type: text/plain\r\n\r\n"));
        assert!(!text.contains("ignored"));
        assert!(body.ends_with(b"--BOUND--\r\n"));
        assert!(body
            .windows(file_bytes.len())
            .any(|window| window == file_bytes));

        let escaped_quote_body = encode_multipart_body(
            &[MultipartField {
                key: "file\"name".into(),
                kind: MultipartFieldKind::File,
                value: engine.encode(b"x"),
                file_name: Some("a\"b.txt".into()),
                content_type: None,
                enabled: true,
            }],
            "Q",
        )
        .unwrap();
        let escaped_text = String::from_utf8_lossy(&escaped_quote_body);
        assert!(escaped_text.contains("name=\"file\\\"name\""));
        assert!(escaped_text.contains("filename=\"a\\\"b.txt\""));
        assert!(escaped_text.contains("Content-Type: application/octet-stream\r\n\r\n"));

        let conflict_fields = vec![MultipartField {
            key: "a".into(),
            kind: MultipartFieldKind::Text,
            value: "has BOUND inside".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        }];
        assert!(encode_multipart_body(&conflict_fields, "BOUND").is_err());
        let (unique_body, content_type) =
            build_multipart_payload(&conflict_fields, "seed").unwrap();
        assert!(content_type.starts_with("multipart/form-data; boundary=----apix-"));
        assert!(!String::from_utf8_lossy(&unique_body).contains("has BOUND inside--"));
        assert!(String::from_utf8_lossy(&unique_body).contains("has BOUND inside"));

        let mut invalid_fields = vec![
            MultipartField {
                key: "".into(),
                kind: MultipartFieldKind::Text,
                value: "x".into(),
                file_name: None,
                content_type: None,
                enabled: true,
            },
            MultipartField {
                key: "badfile".into(),
                kind: MultipartFieldKind::File,
                value: "not base64!".into(),
                file_name: Some("ok.txt".into()),
                content_type: Some("not a media type".into()),
                enabled: true,
            },
        ];
        let issues = validate_multipart_fields(&invalid_fields);
        for field in [
            "multipartFields[0].key",
            "multipartFields[1].value",
            "multipartFields[1].contentType",
        ] {
            assert!(
                issues.iter().any(|issue| issue.field == field),
                "missing {field}: {issues:?}"
            );
        }
        invalid_fields.push(MultipartField {
            key: "nofile".into(),
            kind: MultipartFieldKind::File,
            value: String::new(),
            file_name: None,
            content_type: None,
            enabled: true,
        });
        assert!(validate_multipart_fields(&invalid_fields)
            .iter()
            .any(|issue| issue.field == "multipartFields[2].fileName"));
        let too_many = vec![text_field.clone(); limits::MAX_MULTIPART_FIELDS + 1];
        assert!(validate_multipart_fields(&too_many)
            .iter()
            .any(|issue| issue.field == "multipartFields"));
        let big_file = vec![MultipartField {
            key: "f".into(),
            kind: MultipartFieldKind::File,
            value: engine.encode(vec![0u8; limits::MAX_MULTIPART_FILE_BYTES + 1]),
            file_name: Some("big.bin".into()),
            content_type: None,
            enabled: true,
        }];
        assert!(validate_multipart_fields(&big_file)
            .iter()
            .any(|issue| issue.field == "multipartFields[0].value"));
        let total_too_big = vec![
            MultipartField {
                key: "a".into(),
                kind: MultipartFieldKind::File,
                value: engine.encode(vec![1u8; limits::MAX_MULTIPART_FILE_BYTES]),
                file_name: Some("a.bin".into()),
                content_type: None,
                enabled: true,
            },
            MultipartField {
                key: "b".into(),
                kind: MultipartFieldKind::File,
                value: engine.encode(vec![2u8; limits::MAX_MULTIPART_FILE_BYTES]),
                file_name: Some("b.bin".into()),
                content_type: None,
                enabled: true,
            },
            MultipartField {
                key: "c".into(),
                kind: MultipartFieldKind::File,
                value: engine.encode(b"x"),
                file_name: Some("c.bin".into()),
                content_type: None,
                enabled: true,
            },
        ];
        assert!(validate_multipart_fields(&total_too_big)
            .iter()
            .any(|issue| issue.field == "multipartFields"));
        let big_text = vec![MultipartField {
            key: "t".into(),
            kind: MultipartFieldKind::Text,
            value: "a".repeat(limits::MAX_MULTIPART_TEXT_BYTES + 1),
            file_name: None,
            content_type: None,
            enabled: true,
        }];
        assert!(validate_multipart_fields(&big_text)
            .iter()
            .any(|issue| issue.field == "multipartFields[0].value"));

        let mut form = draft.clone();
        form.body_kind = BodyKind::FormData;
        form.body = String::new();
        form.body_file_name = None;
        form.multipart_fields = vec![text_field];
        assert!(validate_request_content(&form).is_empty());
        form.headers = vec![KeyValue::enabled("Content-Type", "application/json")];
        let issues = validate_request_content(&form);
        assert!(issues.iter().any(|issue| issue.field == "headers[0].value"));
        form.headers = vec![KeyValue::enabled(
            "Content-Type",
            "multipart/form-data; boundary=user",
        )];
        assert!(validate_request_content(&form).is_empty());
        form.headers = vec![KeyValue {
            key: "Content-Type".into(),
            value: "application/json".into(),
            enabled: false,
        }];
        assert!(validate_request_content(&form).is_empty());
        let mut xml = draft.clone();
        xml.body_kind = BodyKind::Xml;
        xml.body = "<root><id>1</id></root>".into();
        xml.body_file_name = None;
        assert!(validate_request_content(&xml).is_empty());
        let mut path_draft = xml.clone();
        path_draft.url = "http://127.0.0.1:8787/users/:id".into();
        assert!(validate_request_content(&path_draft)
            .iter()
            .any(|issue| issue.field == "pathParams.id"));
        path_draft.path_params = vec![KeyValue::enabled("id", "1")];
        assert!(validate_request_content(&path_draft).is_empty());
    }

    #[test]
    fn extension_validation_is_scoped_to_active_body_mode_and_ignores_disabled_rows() {
        let mut json = sample_draft();
        json.multipart_fields = vec![
            MultipartField {
                key: String::new(),
                kind: MultipartFieldKind::Text,
                value: String::new(),
                file_name: None,
                content_type: None,
                enabled: true,
            },
            MultipartField {
                key: "file".into(),
                kind: MultipartFieldKind::File,
                value: "not base64!".into(),
                file_name: Some("../evil".into()),
                content_type: Some("not a media type".into()),
                enabled: false,
            },
        ];
        json.body_file_name = Some("../evil.bin".into());
        json.graphql_variables = "not json".into();
        json.graphql_operation_name = Some("bad\nname".into());
        assert!(validate_request_content(&json).is_empty());

        let mut hidden_over_limit = json.clone();
        hidden_over_limit.multipart_fields = vec![
            MultipartField {
                key: "x".into(),
                kind: MultipartFieldKind::Text,
                value: "v".into(),
                file_name: None,
                content_type: None,
                enabled: true,
            };
            limits::MAX_MULTIPART_FIELDS + 1
        ];
        assert!(validate_request_content(&hidden_over_limit)
            .iter()
            .any(|issue| issue.field == "multipartFields"));

        let mut form = sample_draft();
        form.body_kind = BodyKind::FormData;
        form.body = String::new();
        form.headers.clear();
        form.multipart_fields = vec![
            MultipartField {
                key: "name".into(),
                kind: MultipartFieldKind::Text,
                value: "apix".into(),
                file_name: None,
                content_type: None,
                enabled: true,
            },
            MultipartField {
                key: String::new(),
                kind: MultipartFieldKind::File,
                value: "not base64!".into(),
                file_name: None,
                content_type: Some("not a media type".into()),
                enabled: false,
            },
        ];
        assert!(validate_request_content(&form).is_empty());
        let mut enabled_incomplete = form.clone();
        enabled_incomplete.multipart_fields[1].enabled = true;
        let issues = validate_request_content(&enabled_incomplete);
        for field in [
            "multipartFields[1].key",
            "multipartFields[1].fileName",
            "multipartFields[1].contentType",
            "multipartFields[1].value",
        ] {
            assert!(
                issues.iter().any(|issue| issue.field == field),
                "missing {field}: {issues:?}"
            );
        }

        let mut binary = sample_draft();
        binary.body_kind = BodyKind::Binary;
        binary.body = "AAEC".into();
        binary.body_file_name = Some("../evil.bin".into());
        assert!(validate_request_content(&binary)
            .iter()
            .any(|issue| issue.field == "bodyFileName"));
        binary.body_file_name = None;
        assert!(validate_request_content(&binary).is_empty());

        let mut graphql = sample_draft();
        graphql.body_kind = BodyKind::Graphql;
        graphql.body = "query { ok }".into();
        graphql.graphql_variables = format!(
            "{{\"a\":\"{}\"}}",
            "x".repeat(limits::MAX_GRAPHQL_VARIABLES_BYTES)
        );
        graphql.graphql_operation_name = Some("bad\nname".into());
        let issues = validate_request_content(&graphql);
        assert!(issues.iter().any(|issue| issue.field == "graphqlVariables"));
        assert!(issues
            .iter()
            .any(|issue| issue.field == "graphqlOperationName"));

        // Storage structural validation uses the same active-mode split.
        let hidden_storage = SavedExampleRequest::from_request_draft(&json);
        assert!(validate_saved_example_request_storage(&hidden_storage).is_empty());
        let form_storage = SavedExampleRequest::from_request_draft(&form);
        assert!(validate_saved_example_request_storage(&form_storage).is_empty());
    }

    #[test]
    fn multipart_boundary_collision_checks_decoded_file_bytes_and_retries() {
        use base64::Engine as _;
        let engine = base64::engine::general_purpose::STANDARD;
        let seed = "exec-file-boundary";
        let first = candidate_multipart_boundary(seed, 0);
        let second = candidate_multipart_boundary(seed, 1);
        let file_bytes = format!("prefix-{first}-suffix").into_bytes();
        let fields = vec![MultipartField {
            key: "file".into(),
            kind: MultipartFieldKind::File,
            value: engine.encode(&file_bytes),
            file_name: Some("payload.bin".into()),
            content_type: Some("application/octet-stream".into()),
            enabled: true,
        }];
        assert!(encode_multipart_body(&fields, &first).is_err());
        let (body, content_type) = build_multipart_payload(&fields, seed).unwrap();
        assert_eq!(
            content_type,
            format!("multipart/form-data; boundary={second}")
        );
        let text = String::from_utf8_lossy(&body);
        assert!(text.starts_with(&format!("--{second}\r\n")));
        assert!(text.ends_with(&format!("\r\n--{second}--\r\n")));
        assert_eq!(text.matches(&format!("--{second}")).count(), 2);
        assert!(!text.contains(&format!("--{first}\r\n")));
        assert!(!text.contains(&format!("--{first}--")));
        assert!(body
            .windows(file_bytes.len())
            .any(|window| window == file_bytes.as_slice()));

        let text_conflict = vec![MultipartField {
            key: "a".into(),
            kind: MultipartFieldKind::Text,
            value: "has BOUND".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        }];
        assert!(encode_multipart_body(&text_conflict, "BOUND").is_err());
        let key_conflict = vec![MultipartField {
            key: "BOUND-key".into(),
            kind: MultipartFieldKind::Text,
            value: "ok".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        }];
        assert!(encode_multipart_body(&key_conflict, "BOUND").is_err());
        let file_meta_conflict = vec![MultipartField {
            key: "file".into(),
            kind: MultipartFieldKind::File,
            value: engine.encode(b"ok"),
            file_name: Some("BOUND.bin".into()),
            content_type: Some("text/BOUND".into()),
            enabled: true,
        }];
        assert!(encode_multipart_body(&file_meta_conflict, "BOUND").is_err());
    }
}
