//! OAuth2 token records/response parsing, PKCE helpers and HS256 JWT generation.

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use url::Url;

use super::*;

// ---------------------------------------------------------------------------
// OAuth2 token records, token response parsing and PKCE helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OAuth2TokenRecord {
    pub access_token: String,
    pub token_type: String,
    pub expires_at: Option<Timestamp>,
    pub scope: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct OAuth2TokenFile {
    access_token: String,
    token_type: String,
    expires_at: Option<String>,
    scope: Option<String>,
}

impl OAuth2TokenRecord {
    pub fn to_json(&self) -> Result<String, AppError> {
        let file = OAuth2TokenFile {
            access_token: self.access_token.clone(),
            token_type: self.token_type.clone(),
            expires_at: self.expires_at.as_ref().map(Timestamp::to_rfc3339),
            scope: self.scope.clone(),
        };
        serde_json::to_string(&file)
            .map_err(|_| AppError::storage("OAuth2 token record is invalid"))
    }

    pub fn from_json(raw: &str) -> Option<Self> {
        let file: OAuth2TokenFile = serde_json::from_str(raw).ok()?;
        if !is_valid_token_text(&file.access_token)
            || file.access_token.len() > MAX_OAUTH2_TOKEN_BYTES
        {
            return None;
        }
        if !file.token_type.eq_ignore_ascii_case("bearer") {
            return None;
        }
        let expires_at = match file.expires_at {
            Some(raw) => Some(Timestamp::parse_rfc3339(&raw).ok()?),
            None => None,
        };
        Some(Self {
            access_token: file.access_token,
            token_type: "Bearer".to_owned(),
            expires_at,
            scope: file.scope,
        })
    }

    /// True when the access token is usable at `now` (30 second expiry skew).
    pub fn is_usable_at(&self, now: Timestamp) -> bool {
        let Some(expires_at) = &self.expires_at else {
            return true;
        };
        let Ok(now_seconds) = now.unix_timestamp_seconds().parse::<i64>() else {
            return false;
        };
        let Ok(expires_seconds) = expires_at.unix_timestamp_seconds().parse::<i64>() else {
            return false;
        };
        expires_seconds > now_seconds + OAUTH2_EXPIRY_SKEW_SECONDS
    }
}

fn is_valid_token_text(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_OAUTH2_TOKEN_BYTES
        && !value
            .bytes()
            .any(|byte| byte == 0 || byte == b'\r' || byte == b'\n')
}

pub struct OAuth2BeginResult {
    pub auth_url: String,
    pub state: String,
    pub expires_at: Timestamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OAuth2TokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: Option<u64>,
    pub refresh_token: Option<String>,
    pub scope: Option<String>,
}

pub fn auth_refresh_failed() -> AppError {
    AppError::new(
        error_codes::AUTH_REFRESH_FAILED,
        "OAuth2 token refresh failed",
        false,
    )
}

/// Parses a bounded OAuth2 token endpoint success body. Every malformed or error response maps
/// to the fixed sanitized `AUTH_REFRESH_FAILED` error without echoing body content.
pub fn parse_oauth2_token_response(body: &[u8]) -> Result<OAuth2TokenResponse, AppError> {
    if body.len() > MAX_OAUTH2_TOKEN_RESPONSE_BYTES {
        return Err(auth_refresh_failed());
    }
    let value: serde_json::Value =
        serde_json::from_slice(body).map_err(|_| auth_refresh_failed())?;
    let object = value.as_object().ok_or_else(auth_refresh_failed)?;
    let access_token = object
        .get("access_token")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(auth_refresh_failed)?;
    if !is_valid_token_text(access_token) {
        return Err(auth_refresh_failed());
    }
    let token_type = match object.get("token_type") {
        None | Some(serde_json::Value::Null) => "Bearer".to_owned(),
        Some(value) => {
            let raw = value.as_str().ok_or_else(auth_refresh_failed)?;
            if !raw.eq_ignore_ascii_case("bearer") {
                return Err(auth_refresh_failed());
            }
            "Bearer".to_owned()
        }
    };
    let expires_in = match object.get("expires_in") {
        None | Some(serde_json::Value::Null) => None,
        Some(value) => {
            let seconds = value.as_u64().ok_or_else(auth_refresh_failed)?;
            if !(1..=MAX_OAUTH2_EXPIRES_IN_SECONDS).contains(&seconds) {
                return Err(auth_refresh_failed());
            }
            Some(seconds)
        }
    };
    let refresh_token = match object.get("refresh_token") {
        None | Some(serde_json::Value::Null) => None,
        Some(value) => {
            let raw = value.as_str().ok_or_else(auth_refresh_failed)?;
            if !is_valid_token_text(raw) {
                return Err(auth_refresh_failed());
            }
            Some(raw.to_owned())
        }
    };
    let scope = match object.get("scope") {
        None | Some(serde_json::Value::Null) => None,
        Some(value) => {
            let raw = value.as_str().ok_or_else(auth_refresh_failed)?;
            if raw.len() > MAX_OAUTH2_TOKEN_SCOPE_BYTES {
                return Err(auth_refresh_failed());
            }
            Some(raw.to_owned())
        }
    };
    Ok(OAuth2TokenResponse {
        access_token: access_token.to_owned(),
        token_type,
        expires_in,
        refresh_token,
        scope,
    })
}

pub fn oauth2_token_expires_at(now: Timestamp, expires_in: Option<u64>) -> Option<Timestamp> {
    let expires_in = expires_in?;
    let now_seconds = now.unix_timestamp_seconds().parse::<i64>().ok()?;
    let target = now_seconds.checked_add(expires_in as i64)?;
    let offset = time::OffsetDateTime::from_unix_timestamp(target).ok()?;
    Some(Timestamp::from_utc(offset))
}

/// Timestamp `seconds` after `now`.
pub fn timestamp_add_seconds(now: Timestamp, seconds: i64) -> Option<Timestamp> {
    let base = now.unix_timestamp_seconds().parse::<i64>().ok()?;
    let target = base.checked_add(seconds)?;
    let offset = time::OffsetDateTime::from_unix_timestamp(target).ok()?;
    Some(Timestamp::from_utc(offset))
}

/// True when `now` is strictly after `deadline`.
pub fn timestamp_after(now: Timestamp, deadline: Timestamp) -> bool {
    match (
        now.unix_timestamp_seconds().parse::<i64>(),
        deadline.unix_timestamp_seconds().parse::<i64>(),
    ) {
        (Ok(a), Ok(b)) => a > b,
        _ => true,
    }
}

pub fn pkce_challenge(verifier: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest.as_ref())
}

fn random_token(bytes: usize) -> Result<String, AppError> {
    let rng = ring::rand::SystemRandom::new();
    let mut buffer = vec![0_u8; bytes];
    ring::rand::SecureRandom::fill(&rng, &mut buffer)
        .map_err(|_| AppError::storage("Random source is unavailable"))?;
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buffer))
}

/// Generates a high-entropy PKCE verifier (43 chars), its S256 challenge and an OAuth2 state.
pub fn generate_pkce_and_state() -> Result<(String, String, String), AppError> {
    let verifier = random_token(32)?;
    let challenge = pkce_challenge(&verifier);
    let state = random_token(24)?;
    Ok((verifier, challenge, state))
}

/// Builds the authorization URL with response_type/code_challenge/state/audience/extraParams.
pub fn build_authorization_url(
    config: &OAuth2Config,
    state: &str,
    challenge: &str,
) -> Result<String, AppError> {
    let authorization_url = config
        .authorization_url
        .as_deref()
        .ok_or_else(auth_refresh_failed)?;
    let redirect_uri = config
        .redirect_uri
        .as_deref()
        .ok_or_else(auth_refresh_failed)?;
    let mut url = Url::parse(authorization_url).map_err(|_| auth_refresh_failed())?;
    {
        let mut pairs = url.query_pairs_mut();
        pairs.append_pair("response_type", "code");
        pairs.append_pair("client_id", &config.client_id);
        pairs.append_pair("redirect_uri", redirect_uri);
        if !config.scopes.is_empty() {
            pairs.append_pair("scope", &config.scopes.join(" "));
        }
        pairs.append_pair("state", state);
        pairs.append_pair("code_challenge", challenge);
        pairs.append_pair("code_challenge_method", "S256");
        if let Some(audience) = config.audience.as_deref() {
            pairs.append_pair("audience", audience);
        }
        for (key, value) in &config.extra_params {
            pairs.append_pair(key, value);
        }
    }
    Ok(url.to_string())
}

/// Parses a pasted callback URL. State mismatch/malformed callback => INVALID_INPUT;
/// authorization denial (`error=...`) => fixed AUTH_REFRESH_FAILED. Never echoes code/state.
pub fn parse_oauth2_callback(callback_url: &str, expected_state: &str) -> Result<String, AppError> {
    let invalid = |message: &str| {
        AppError::validation(
            "OAuth2 authorization callback is invalid",
            vec![FieldIssue::new("callbackUrl", message)],
        )
    };
    if callback_url.len() > MAX_OAUTH2_URL_BYTES {
        return Err(invalid("Callback URL is too long"));
    }
    let url = Url::parse(callback_url).map_err(|_| invalid("Callback URL is invalid"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(invalid("Callback URL must use http or https"));
    }
    if !url.username().is_empty() || url.password().is_some() || url.fragment().is_some() {
        return Err(invalid("Callback URL is invalid"));
    }
    let mut code: Option<String> = None;
    let mut state: Option<String> = None;
    let mut error: Option<String> = None;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "code" => code = Some(value.into_owned()),
            "state" => state = Some(value.into_owned()),
            "error" => error = Some(value.into_owned()),
            _ => {}
        }
    }
    match state.as_deref() {
        Some(state) if state == expected_state => {}
        _ => return Err(invalid("OAuth2 state does not match")),
    }
    if error.is_some() {
        return Err(auth_refresh_failed());
    }
    match code {
        Some(code) if !code.is_empty() && code.len() <= MAX_OAUTH2_TOKEN_BYTES => Ok(code),
        _ => Err(invalid("Authorization code is missing")),
    }
}

// ---------------------------------------------------------------------------
// HS256 JWT generation
// ---------------------------------------------------------------------------

pub fn build_hs256_jwt(
    config: &JwtBearerConfig,
    signing_key: &str,
    now: Timestamp,
) -> Result<String, AppError> {
    if config.algorithm != "HS256" || !is_valid_jwt_signing_key(signing_key) {
        return Err(AppError::secret_not_found());
    }
    let iat = now
        .unix_timestamp_seconds()
        .parse::<i64>()
        .map_err(|_| AppError::secret_not_found())?;
    let exp = iat
        .checked_add(i64::from(config.ttl_seconds))
        .ok_or_else(AppError::secret_not_found)?;
    let mut header = serde_json::Map::new();
    header.insert(
        "alg".to_owned(),
        serde_json::Value::String("HS256".to_owned()),
    );
    if let Some(kid) = config.key_id.as_deref() {
        header.insert("kid".to_owned(), serde_json::Value::String(kid.to_owned()));
    }
    header.insert(
        "typ".to_owned(),
        serde_json::Value::String("JWT".to_owned()),
    );
    let mut payload = serde_json::Map::new();
    payload.insert("iat".to_owned(), serde_json::Value::from(iat));
    payload.insert("exp".to_owned(), serde_json::Value::from(exp));
    if let Some(iss) = config.issuer.as_deref() {
        payload.insert("iss".to_owned(), serde_json::Value::String(iss.to_owned()));
    }
    if let Some(sub) = config.subject.as_deref() {
        payload.insert("sub".to_owned(), serde_json::Value::String(sub.to_owned()));
    }
    if let Some(aud) = config.audience.as_deref() {
        payload.insert("aud".to_owned(), serde_json::Value::String(aud.to_owned()));
    }
    for (key, value) in &config.claims {
        payload.insert(key.clone(), value.clone());
    }
    let header_json = serde_json::to_vec(&serde_json::Value::Object(header))
        .map_err(|_| AppError::secret_not_found())?;
    let payload_json = serde_json::to_vec(&serde_json::Value::Object(payload))
        .map_err(|_| AppError::secret_not_found())?;
    let engine = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let signing_input = format!(
        "{}.{}",
        engine.encode(header_json),
        engine.encode(payload_json)
    );
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, signing_key.as_bytes());
    let tag = ring::hmac::sign(&key, signing_input.as_bytes());
    Ok(format!("{signing_input}.{}", engine.encode(tag.as_ref())))
}
