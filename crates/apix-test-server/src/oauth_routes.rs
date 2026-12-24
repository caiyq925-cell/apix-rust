//! Loopback OAuth2 token/authorization test routes and HS256 JWT verification route.
//! Synthetic test-only credentials; never use in production.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use base64::Engine as _;
use serde_json::json;

use super::*;

pub const TEST_OAUTH_CLIENT_ID: &str = "apix-client";
pub const TEST_OAUTH_CLIENT_SECRET: &str = "test-client-secret";
pub const TEST_OAUTH_PUBLIC_CLIENT_ID: &str = "apix-public";
pub const TEST_JWT_SIGNING_KEY: &str = "test-signing-key-0123456789abcdef0123456789";
const TEST_JWT_AUDIENCE: &str = "apix-smoke";

#[derive(Default)]
struct OAuthState {
    next_code: u64,
    next_token: u64,
    codes: HashMap<String, CodeRecord>,
    refresh_tokens: HashMap<String, RefreshRecord>,
}

struct CodeRecord {
    client_id: String,
    redirect_uri: String,
    challenge: String,
    scope: String,
}

struct RefreshRecord {
    client_id: String,
    scope: String,
}

fn state() -> &'static Mutex<OAuthState> {
    static STATE: OnceLock<Mutex<OAuthState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(OAuthState::default()))
}

fn sha256_b64url(input: &[u8]) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, input);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest.as_ref())
}

fn header_value<'a>(request: &'a ParsedRequest, name: &str) -> Option<&'a str> {
    request
        .headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

fn decoded_query_param(request: &ParsedRequest, name: &str) -> Option<String> {
    request.query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        (decode_form_component(key) == name).then(|| decode_form_component(value))
    })
}

pub(super) async fn handle<S>(stream: &mut S, request: &ParsedRequest) -> Option<io::Result<()>>
where
    S: AsyncWrite + Unpin,
{
    match request.path.as_str() {
        "/oauth/authorize" => Some(handle_authorize(stream, request).await),
        "/oauth/token" => Some(handle_token(stream, request).await),
        "/oauth/resource" => Some(handle_resource(stream, request).await),
        "/jwt-verify" => Some(handle_jwt_verify(stream, request).await),
        _ => None,
    }
}

async fn handle_authorize<S>(stream: &mut S, request: &ParsedRequest) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    let response_type = decoded_query_param(request, "response_type").unwrap_or_default();
    let client_id = decoded_query_param(request, "client_id").unwrap_or_default();
    let redirect_uri = decoded_query_param(request, "redirect_uri").unwrap_or_default();
    let oauth_state = decoded_query_param(request, "state").unwrap_or_default();
    let challenge = decoded_query_param(request, "code_challenge").unwrap_or_default();
    let method = decoded_query_param(request, "code_challenge_method").unwrap_or_default();
    let scope = decoded_query_param(request, "scope").unwrap_or_default();
    let valid_client =
        client_id == TEST_OAUTH_CLIENT_ID || client_id == TEST_OAUTH_PUBLIC_CLIENT_ID;
    if request.method != "GET"
        || response_type != "code"
        || !valid_client
        || redirect_uri.is_empty()
        || oauth_state.is_empty()
        || challenge.is_empty()
        || method != "S256"
        || scope.contains("deny")
    {
        return write_simple(
            stream,
            "400 Bad Request",
            "application/json",
            b"{\"error\":\"invalid_request\"}",
        )
        .await;
    }
    let code = {
        let mut guard = state()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.next_code += 1;
        let code = format!("code-{}", guard.next_code);
        guard.codes.insert(
            code.clone(),
            CodeRecord {
                client_id,
                redirect_uri: redirect_uri.clone(),
                challenge,
                scope,
            },
        );
        code
    };
    let separator = if redirect_uri.contains('?') { '&' } else { '?' };
    let location = format!("{redirect_uri}{separator}code={code}&state={oauth_state}");
    write_redirect(stream, 302, &location).await
}

fn verify_client(request: &ParsedRequest, form: &[(String, String)]) -> Option<String> {
    let form_param = |name: &str| {
        form.iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };
    let basic = header_value(request, "authorization").and_then(|raw| {
        let encoded = raw.strip_prefix("Basic ")?;
        let decoded = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .ok()?;
        let text = String::from_utf8(decoded).ok()?;
        let (id, secret) = text.split_once(':')?;
        Some((id.to_owned(), secret.to_owned()))
    });
    let (client_id, secret) = match basic {
        Some((id, secret)) => (id, Some(secret)),
        None => (form_param("client_id")?, form_param("client_secret")),
    };
    match client_id.as_str() {
        TEST_OAUTH_CLIENT_ID => {
            if secret.as_deref() == Some(TEST_OAUTH_CLIENT_SECRET) {
                Some(client_id)
            } else {
                None
            }
        }
        TEST_OAUTH_PUBLIC_CLIENT_ID => {
            if secret.is_none() {
                Some(client_id)
            } else {
                None
            }
        }
        _ => None,
    }
}

async fn handle_token<S>(stream: &mut S, request: &ParsedRequest) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    if request.method != "POST" {
        return write_simple(
            stream,
            "405 Method Not Allowed",
            "application/json",
            b"{\"error\":\"invalid_request\"}",
        )
        .await;
    }
    let form = parse_form_body(&request.body);
    let form_param = |name: &str| {
        form.iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };
    let Some(client_id) = verify_client(request, &form) else {
        return write_simple(
            stream,
            "401 Unauthorized",
            "application/json",
            b"{\"error\":\"invalid_client\"}",
        )
        .await;
    };
    let grant_type = form_param("grant_type").unwrap_or_default();
    let (scope, include_refresh) = match grant_type.as_str() {
        "authorization_code" => {
            let code = form_param("code").unwrap_or_default();
            let verifier = form_param("code_verifier").unwrap_or_default();
            let redirect_uri = form_param("redirect_uri").unwrap_or_default();
            let record = {
                let mut guard = state()
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                guard.codes.remove(&code)
            };
            let Some(record) = record else {
                return token_error(stream).await;
            };
            if record.client_id != client_id
                || record.redirect_uri != redirect_uri
                || verifier.is_empty()
                || sha256_b64url(verifier.as_bytes()) != record.challenge
            {
                return token_error(stream).await;
            }
            let include_refresh = !record.scope.contains("norefresh");
            (record.scope, include_refresh)
        }
        "client_credentials" => {
            let scope = form_param("scope").unwrap_or_default();
            (scope.clone(), scope.contains("withrefresh"))
        }
        "refresh_token" => {
            let refresh = form_param("refresh_token").unwrap_or_default();
            let record = {
                let guard = state()
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner());
                guard
                    .refresh_tokens
                    .get(&refresh)
                    .map(|entry| (entry.client_id.clone(), entry.scope.clone()))
            };
            let Some((record_client, scope)) = record else {
                return token_error(stream).await;
            };
            if record_client != client_id {
                return token_error(stream).await;
            }
            return write_token_response(stream, &client_id, &scope, true).await;
        }
        _ => return token_error(stream).await,
    };
    if scope.contains("deny") {
        return token_error(stream).await;
    }
    write_token_response(stream, &client_id, &scope, include_refresh).await
}

async fn token_error<S>(stream: &mut S) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    write_simple(
        stream,
        "400 Bad Request",
        "application/json",
        b"{\"error\":\"invalid_grant\",\"error_description\":\"synthetic denial secret-marker\"}",
    )
    .await
}

async fn write_token_response<S>(
    stream: &mut S,
    client_id: &str,
    scope: &str,
    include_refresh: bool,
) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    if scope.contains("badjson") {
        return write_simple(stream, "200 OK", "application/json", b"{\"broken\":").await;
    }
    let (access, refresh) = {
        let mut guard = state()
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        guard.next_token += 1;
        let access = format!(
            "at-{}-{}",
            guard.next_token,
            if scope.contains("short") {
                "short"
            } else {
                "long"
            }
        );
        let refresh = if include_refresh {
            let token = format!("rt-{}", guard.next_token);
            guard.refresh_tokens.insert(
                token.clone(),
                RefreshRecord {
                    client_id: client_id.to_owned(),
                    scope: scope.to_owned(),
                },
            );
            Some(token)
        } else {
            None
        };
        (access, refresh)
    };
    let token_type = if scope.contains("nonbearer") {
        "MAC"
    } else {
        "Bearer"
    };
    let mut body = serde_json::Map::new();
    body.insert("access_token".into(), json!(access));
    body.insert("token_type".into(), json!(token_type));
    if !scope.contains("noexpiry") {
        let expires_in = if scope.contains("short") { 1 } else { 3600 };
        body.insert("expires_in".into(), json!(expires_in));
    }
    if let Some(refresh) = refresh {
        body.insert("refresh_token".into(), json!(refresh));
    }
    if !scope.is_empty() {
        body.insert("scope".into(), json!(scope));
    }
    let text = serde_json::Value::Object(body).to_string();
    write_simple(stream, "200 OK", "application/json", text.as_bytes()).await
}

async fn handle_resource<S>(stream: &mut S, request: &ParsedRequest) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    let authorization = header_value(request, "authorization").unwrap_or("");
    let valid = authorization.starts_with("Bearer at-");
    let body =
        json!({ "authorized": valid, "scheme": authorization.split(' ').next().unwrap_or("") })
            .to_string();
    if valid {
        write_simple(stream, "200 OK", "application/json", body.as_bytes()).await
    } else {
        write_simple(
            stream,
            "401 Unauthorized",
            "application/json",
            body.as_bytes(),
        )
        .await
    }
}

async fn handle_jwt_verify<S>(stream: &mut S, request: &ParsedRequest) -> io::Result<()>
where
    S: AsyncWrite + Unpin,
{
    let authorization = header_value(request, "authorization").unwrap_or("");
    let Some(token) = authorization.strip_prefix("Bearer ") else {
        return write_simple(
            stream,
            "200 OK",
            "application/json",
            b"{\"valid\":false,\"reason\":\"missing_bearer\"}",
        )
        .await;
    };
    let mut parts = token.split('.');
    let (Some(header_b64), Some(payload_b64), Some(signature_b64), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return write_simple(stream, "200 OK", "application/json", b"{\"valid\":false}").await;
    };
    let engine = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let decode_json = |raw: &str| -> Option<serde_json::Value> {
        let bytes = engine.decode(raw).ok()?;
        serde_json::from_slice(&bytes).ok()
    };
    let (Some(header), Some(payload), Ok(signature)) = (
        decode_json(header_b64),
        decode_json(payload_b64),
        engine.decode(signature_b64),
    ) else {
        return write_simple(stream, "200 OK", "application/json", b"{\"valid\":false}").await;
    };
    let signing_input = format!("{header_b64}.{payload_b64}");
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, TEST_JWT_SIGNING_KEY.as_bytes());
    let signature_valid = ring::hmac::verify(&key, signing_input.as_bytes(), &signature).is_ok();
    let alg_ok = header.get("alg").and_then(|value| value.as_str()) == Some("HS256");
    let typ_ok = header.get("typ").and_then(|value| value.as_str()) == Some("JWT");
    let aud_ok = payload
        .get("aud")
        .and_then(|value| value.as_str())
        .is_some_and(|aud| aud == TEST_JWT_AUDIENCE);
    let valid = signature_valid && alg_ok && typ_ok && aud_ok;
    let body = json!({
        "valid": valid,
        "signatureValid": signature_valid,
        "alg": header.get("alg"),
        "typ": header.get("typ"),
        "kid": header.get("kid"),
        "iss": payload.get("iss"),
        "sub": payload.get("sub"),
        "aud": payload.get("aud"),
        "iat": payload.get("iat"),
        "exp": payload.get("exp"),
        "claims": payload,
    })
    .to_string();
    write_simple(stream, "200 OK", "application/json", body.as_bytes()).await
}
