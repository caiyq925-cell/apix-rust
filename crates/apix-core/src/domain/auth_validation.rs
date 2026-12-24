//! Auth configuration validation and SecretRef ownership checks.

use super::*;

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

/// JWT signing keys are 32..=4096 bytes with no NUL/CR/LF.
pub fn is_valid_jwt_signing_key(value: &str) -> bool {
    value.len() >= MIN_JWT_SIGNING_KEY_BYTES
        && value.len() <= limits::MAX_SECRET_VALUE_BYTES
        && !value
            .bytes()
            .any(|byte| byte == 0 || byte == b'\r' || byte == b'\n')
}

pub fn is_valid_oauth2_extra_param_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b'=' && byte != b'&')
}

pub fn is_reserved_oauth2_param_key(key: &str) -> bool {
    matches!(
        key.to_ascii_lowercase().as_str(),
        "grant_type"
            | "client_id"
            | "client_secret"
            | "code"
            | "redirect_uri"
            | "code_verifier"
            | "refresh_token"
            | "scope"
            | "state"
    )
}

fn optional_bounded_text(
    value: &Option<String>,
    max: usize,
    field: &str,
    label: &str,
) -> Vec<FieldIssue> {
    match value {
        None => Vec::new(),
        Some(text)
            if text.is_empty()
                || text.len() > max
                || text.trim() != text
                || text.chars().any(char::is_control) =>
        {
            vec![FieldIssue::new(
                field,
                format!("{label} must be 1-{max} bytes without leading/trailing whitespace or control characters"),
            )]
        }
        Some(_) => Vec::new(),
    }
}

fn validate_oauth2_url(value: &str, field: &str, issues: &mut Vec<FieldIssue>) {
    if value.is_empty() || value.len() > MAX_OAUTH2_URL_BYTES {
        issues.push(FieldIssue::new(
            field,
            format!("URL must be 1-{MAX_OAUTH2_URL_BYTES} bytes"),
        ));
        return;
    }
    let Ok(parsed) = Url::parse(value) else {
        issues.push(FieldIssue::new(field, "URL is invalid"));
        return;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        issues.push(FieldIssue::new(field, "URL must use http or https"));
    }
    if parsed.host_str().is_none() {
        issues.push(FieldIssue::new(field, "URL is invalid"));
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        issues.push(FieldIssue::new(field, "URL must not contain userinfo"));
    }
    if parsed.fragment().is_some() {
        issues.push(FieldIssue::new(field, "URL must not contain a fragment"));
    }
}

pub fn validate_oauth2_config(config: &OAuth2Config) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if config.client_id.is_empty()
        || config.client_id.len() > MAX_OAUTH2_CLIENT_ID_BYTES
        || config.client_id.trim() != config.client_id
        || config.client_id.chars().any(char::is_control)
    {
        issues.push(FieldIssue::new(
            "oauth2.clientId",
            "clientId must be 1-256 bytes without leading/trailing whitespace or control characters",
        ));
    }
    validate_oauth2_url(&config.token_url, "oauth2.tokenUrl", &mut issues);
    match config.grant_type {
        OAuth2GrantType::AuthorizationCode => {
            match config.authorization_url.as_deref() {
                None | Some("") => issues.push(FieldIssue::new(
                    "oauth2.authorizationUrl",
                    "authorizationUrl is required for authorizationCode",
                )),
                Some(url) => validate_oauth2_url(url, "oauth2.authorizationUrl", &mut issues),
            }
            match config.redirect_uri.as_deref() {
                None | Some("") => issues.push(FieldIssue::new(
                    "oauth2.redirectUri",
                    "redirectUri is required for authorizationCode",
                )),
                Some(uri) => validate_oauth2_url(uri, "oauth2.redirectUri", &mut issues),
            }
            if !config.pkce {
                issues.push(FieldIssue::new(
                    "oauth2.pkce",
                    "PKCE must be enabled for authorizationCode",
                ));
            }
        }
        OAuth2GrantType::ClientCredentials => {
            if let Some(url) = config.authorization_url.as_deref() {
                validate_oauth2_url(url, "oauth2.authorizationUrl", &mut issues);
            }
            if let Some(uri) = config.redirect_uri.as_deref() {
                validate_oauth2_url(uri, "oauth2.redirectUri", &mut issues);
            }
        }
    }
    if config.scopes.len() > MAX_OAUTH2_SCOPES {
        issues.push(FieldIssue::new(
            "oauth2.scopes",
            format!("At most {MAX_OAUTH2_SCOPES} scopes are allowed"),
        ));
    }
    for (index, scope) in config.scopes.iter().enumerate() {
        if scope.is_empty()
            || scope.len() > MAX_OAUTH2_SCOPE_BYTES
            || scope
                .chars()
                .any(|ch| ch.is_control() || ch.is_whitespace())
        {
            issues.push(FieldIssue::new(
                format!("oauth2.scopes[{index}]"),
                "Scope must be 1-128 bytes without whitespace or control characters",
            ));
        }
    }
    issues.extend(optional_bounded_text(
        &config.audience,
        256,
        "oauth2.audience",
        "audience",
    ));
    if config.extra_params.len() > MAX_OAUTH2_EXTRA_PARAMS {
        issues.push(FieldIssue::new(
            "oauth2.extraParams",
            format!("At most {MAX_OAUTH2_EXTRA_PARAMS} extra parameters are allowed"),
        ));
    }
    for (key, value) in &config.extra_params {
        if !is_valid_oauth2_extra_param_key(key) {
            issues.push(FieldIssue::new(
                format!("oauth2.extraParams.{key}"),
                "Extra parameter names must be 1-64 visible ASCII characters",
            ));
        } else if is_reserved_oauth2_param_key(key) {
            issues.push(FieldIssue::new(
                format!("oauth2.extraParams.{key}"),
                "Extra parameter name is reserved",
            ));
        }
        if value.len() > MAX_OAUTH2_EXTRA_VALUE_BYTES
            || value
                .bytes()
                .any(|byte| byte == 0 || byte == b'\r' || byte == b'\n')
        {
            issues.push(FieldIssue::new(
                format!("oauth2.extraParams.{key}"),
                "Extra parameter values must be at most 1024 bytes without NUL, CR or LF",
            ));
        }
    }
    issues
}

pub fn validate_jwt_bearer_config(config: &JwtBearerConfig) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if config.algorithm != "HS256" {
        issues.push(FieldIssue::new(
            "jwtBearer.algorithm",
            "JWT algorithm must be HS256",
        ));
    }
    issues.extend(optional_bounded_text(
        &config.key_id,
        128,
        "jwtBearer.keyId",
        "keyId",
    ));
    issues.extend(optional_bounded_text(
        &config.issuer,
        256,
        "jwtBearer.issuer",
        "issuer",
    ));
    issues.extend(optional_bounded_text(
        &config.subject,
        256,
        "jwtBearer.subject",
        "subject",
    ));
    issues.extend(optional_bounded_text(
        &config.audience,
        256,
        "jwtBearer.audience",
        "audience",
    ));
    if config.ttl_seconds < 1 || config.ttl_seconds > MAX_JWT_TTL_SECONDS {
        issues.push(FieldIssue::new(
            "jwtBearer.ttlSeconds",
            format!("JWT ttlSeconds must be between 1 and {MAX_JWT_TTL_SECONDS}"),
        ));
    }
    for key in config.claims.keys() {
        if matches!(key.as_str(), "iat" | "exp" | "nbf" | "iss" | "sub" | "aud") {
            issues.push(FieldIssue::new(
                format!("jwtBearer.claims.{key}"),
                "JWT claim name is reserved",
            ));
        }
    }
    if let Ok(serialized) = serde_json::to_vec(&config.claims) {
        if serialized.len() > MAX_JWT_CLAIMS_BYTES {
            issues.push(FieldIssue::new(
                "jwtBearer.claims",
                format!("JWT claims must be at most {MAX_JWT_CLAIMS_BYTES} bytes"),
            ));
        }
    }
    issues
}

pub fn validate_auth_config_spec(spec: &AuthConfigSpec) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    let has_legacy_fields =
        spec.username.is_some() || spec.api_key_name.is_some() || spec.api_key_location.is_some();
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
            if spec.oauth2.is_some() {
                issues.push(FieldIssue::new(
                    "oauth2",
                    "Field is not allowed for bearer authentication",
                ));
            }
            if spec.jwt_bearer.is_some() {
                issues.push(FieldIssue::new(
                    "jwtBearer",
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
            if spec.oauth2.is_some() {
                issues.push(FieldIssue::new(
                    "oauth2",
                    "Field is not allowed for basic authentication",
                ));
            }
            if spec.jwt_bearer.is_some() {
                issues.push(FieldIssue::new(
                    "jwtBearer",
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
            if spec.oauth2.is_some() {
                issues.push(FieldIssue::new(
                    "oauth2",
                    "Field is not allowed for apiKey authentication",
                ));
            }
            if spec.jwt_bearer.is_some() {
                issues.push(FieldIssue::new(
                    "jwtBearer",
                    "Field is not allowed for apiKey authentication",
                ));
            }
        }
        AuthType::OAuth2 => {
            if has_legacy_fields {
                issues.push(FieldIssue::new(
                    "type",
                    "Authentication type and fields are mutually exclusive",
                ));
            }
            if spec.jwt_bearer.is_some() {
                issues.push(FieldIssue::new(
                    "jwtBearer",
                    "Field is not allowed for oauth2 authentication",
                ));
            }
            match &spec.oauth2 {
                None => issues.push(FieldIssue::new(
                    "oauth2",
                    "oauth2 configuration is required for oauth2 authentication",
                )),
                Some(config) => issues.extend(validate_oauth2_config(config)),
            }
        }
        AuthType::JwtBearer => {
            if has_legacy_fields {
                issues.push(FieldIssue::new(
                    "type",
                    "Authentication type and fields are mutually exclusive",
                ));
            }
            if spec.oauth2.is_some() {
                issues.push(FieldIssue::new(
                    "oauth2",
                    "Field is not allowed for jwtBearer authentication",
                ));
            }
            match &spec.jwt_bearer {
                None => issues.push(FieldIssue::new(
                    "jwtBearer",
                    "jwtBearer configuration is required for jwtBearer authentication",
                )),
                Some(config) => issues.extend(validate_jwt_bearer_config(config)),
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

/// Builds a normalized domain configuration and derives its canonical SecretRef(s) from id/type.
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
        AuthType::OAuth2 => {
            let config = spec
                .oauth2
                .clone()
                .expect("validated oauth2 spec always carries a config");
            let client_secret_ref =
                if config.token_endpoint_auth_method == TokenEndpointAuthMethod::None {
                    None
                } else {
                    Some(
                        SecretRef::from_account(&oauth2_client_secret_account(&id))
                            .expect("validated auth ids always yield a safe account"),
                    )
                };
            AuthParams::OAuth2 {
                config,
                client_secret_ref,
            }
        }
        AuthType::JwtBearer => AuthParams::JwtBearer {
            config: spec
                .jwt_bearer
                .clone()
                .expect("validated jwtBearer spec always carries a config"),
            signing_key_secret_ref: SecretRef::from_account(&jwt_signing_key_account(&id))
                .expect("validated auth ids always yield a safe account"),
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
        AuthParams::OAuth2 {
            config: oauth2,
            client_secret_ref,
        } => {
            issues.extend(validate_oauth2_config(oauth2));
            let expected = if oauth2.token_endpoint_auth_method == TokenEndpointAuthMethod::None {
                None
            } else {
                Some(
                    SecretRef::from_account(&oauth2_client_secret_account(&config.id))
                        .expect("validated auth ids always yield a safe account"),
                )
            };
            if *client_secret_ref != expected {
                issues.push(FieldIssue::new(
                    "clientSecretRef",
                    "clientSecretRef does not match this authentication configuration",
                ));
            }
        }
        AuthParams::JwtBearer {
            config: jwt,
            signing_key_secret_ref,
        } => {
            issues.extend(validate_jwt_bearer_config(jwt));
            let expected = SecretRef::from_account(&jwt_signing_key_account(&config.id))
                .expect("validated auth ids always yield a safe account");
            if *signing_key_secret_ref != expected {
                issues.push(FieldIssue::new(
                    "signingKeySecretRef",
                    "signingKeySecretRef does not match this authentication configuration",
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
