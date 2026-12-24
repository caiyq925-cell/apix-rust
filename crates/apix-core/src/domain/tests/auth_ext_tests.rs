//! V0.1-010 auth extension domain tests.

use super::*;

fn oauth2_config() -> OAuth2Config {
    OAuth2Config {
        grant_type: OAuth2GrantType::AuthorizationCode,
        authorization_url: Some("https://idp.example.test/authorize".into()),
        token_url: "https://idp.example.test/token".into(),
        client_id: "apix-client".into(),
        scopes: vec!["read".into(), "write".into()],
        redirect_uri: Some("http://127.0.0.1:53682/callback".into()),
        token_endpoint_auth_method: TokenEndpointAuthMethod::ClientSecretBasic,
        pkce: true,
        audience: None,
        extra_params: BTreeMap::new(),
    }
}

fn jwt_config() -> JwtBearerConfig {
    JwtBearerConfig {
        algorithm: "HS256".into(),
        key_id: Some("kid-1".into()),
        issuer: Some("issuer-a".into()),
        subject: Some("subject-b".into()),
        audience: Some("apix-smoke".into()),
        ttl_seconds: 300,
        claims: BTreeMap::from([
            (
                "role".to_owned(),
                serde_json::Value::String("tester".into()),
            ),
            ("level".to_owned(), serde_json::Value::from(3)),
            ("nested".to_owned(), serde_json::json!({"ok": true})),
        ]),
    }
}

fn spec(auth_type: AuthType) -> AuthConfigSpec {
    AuthConfigSpec {
        auth_type,
        username: None,
        api_key_name: None,
        api_key_location: None,
        oauth2: None,
        jwt_bearer: None,
    }
}

#[test]
fn auth_type_extension_builds_canonical_secret_refs_and_mutually_exclusive_specs() {
    assert_eq!(AuthType::OAuth2.as_str(), "oauth2");
    assert_eq!(AuthType::JwtBearer.as_str(), "jwtBearer");
    let id = AuthId("auth-0123456789abcdef0123456789abcdef".into());

    let mut oauth_spec = spec(AuthType::OAuth2);
    oauth_spec.oauth2 = Some(oauth2_config());
    let confidential =
        build_auth_config(id.clone(), "OAuth".into(), "rev-1".into(), &oauth_spec).unwrap();
    assert_eq!(
        confidential.secret_ref().unwrap().account(),
        format!("auth/{}/client-secret", id.0)
    );
    match &confidential.params {
        AuthParams::OAuth2 { .. } => {}
        _ => panic!("expected oauth2 params"),
    }
    assert_eq!(
        confidential.params.injected_header_name(),
        Some("Authorization")
    );

    let mut public_spec = oauth_spec.clone();
    public_spec
        .oauth2
        .as_mut()
        .unwrap()
        .token_endpoint_auth_method = TokenEndpointAuthMethod::None;
    let public =
        build_auth_config(id.clone(), "Public".into(), "rev-1".into(), &public_spec).unwrap();
    assert!(public.secret_ref().is_none());
    assert!(!public.params.accepts_secret_write());

    let mut jwt_spec = spec(AuthType::JwtBearer);
    jwt_spec.jwt_bearer = Some(jwt_config());
    let jwt = build_auth_config(id.clone(), "JWT".into(), "rev-1".into(), &jwt_spec).unwrap();
    assert_eq!(
        jwt.secret_ref().unwrap().account(),
        format!("auth/{}/signing-key", id.0)
    );
    assert_eq!(jwt.params.injected_header_name(), Some("Authorization"));
    assert!(validate_auth_config(&jwt).is_empty());

    let mut mixed = spec(AuthType::OAuth2);
    mixed.oauth2 = Some(oauth2_config());
    mixed.jwt_bearer = Some(jwt_config());
    mixed.username = Some("alice".into());
    let fields: Vec<String> = validate_auth_config_spec(&mixed)
        .into_iter()
        .map(|issue| issue.field)
        .collect();
    assert!(fields.contains(&"type".to_owned()));
    assert!(fields.contains(&"jwtBearer".to_owned()));

    let missing = spec(AuthType::OAuth2);
    assert_eq!(validate_auth_config_spec(&missing)[0].field, "oauth2");
}

#[test]
fn oauth2_config_validation_enforces_grants_urls_scopes_and_reserved_params() {
    assert!(validate_oauth2_config(&oauth2_config()).is_empty());
    let mut config = oauth2_config();
    config.pkce = false;
    assert!(validate_oauth2_config(&config)
        .iter()
        .any(|issue| issue.field == "oauth2.pkce"));

    let mut config = oauth2_config();
    config.token_url = "ftp://idp.example.test/token".into();
    config.authorization_url = Some("https://user:pass@idp.example.test/authorize#frag".into());
    config.redirect_uri = Some("".into());
    config.client_id = " bad ".into();
    config.scopes = vec!["bad scope".into()];
    config.extra_params = BTreeMap::from([
        ("grant_type".to_owned(), "override".to_owned()),
        ("custom".to_owned(), "line\nbreak".to_owned()),
    ]);
    let fields: Vec<String> = validate_oauth2_config(&config)
        .into_iter()
        .map(|issue| issue.field)
        .collect();
    assert!(fields.contains(&"oauth2.tokenUrl".to_owned()));
    assert!(fields.contains(&"oauth2.authorizationUrl".to_owned()));
    assert!(fields.contains(&"oauth2.redirectUri".to_owned()));
    assert!(fields.contains(&"oauth2.clientId".to_owned()));
    assert!(fields.contains(&"oauth2.scopes[0]".to_owned()));
    assert!(fields.contains(&"oauth2.extraParams.grant_type".to_owned()));
    assert!(fields.contains(&"oauth2.extraParams.custom".to_owned()));

    let mut cc = oauth2_config();
    cc.grant_type = OAuth2GrantType::ClientCredentials;
    cc.authorization_url = None;
    cc.redirect_uri = None;
    assert!(validate_oauth2_config(&cc).is_empty());
}

#[test]
fn jwt_config_validation_enforces_hs256_ttl_claims_and_reserved_names() {
    assert!(validate_jwt_bearer_config(&jwt_config()).is_empty());
    let mut config = jwt_config();
    config.algorithm = "RS256".into();
    config.ttl_seconds = 0;
    config.key_id = Some(" k ".into());
    config
        .claims
        .insert("iat".into(), serde_json::Value::from(1));
    config
        .claims
        .insert("blob".into(), serde_json::Value::String("x".repeat(5000)));
    let fields: Vec<String> = validate_jwt_bearer_config(&config)
        .into_iter()
        .map(|issue| issue.field)
        .collect();
    assert!(fields.contains(&"jwtBearer.algorithm".to_owned()));
    assert!(fields.contains(&"jwtBearer.ttlSeconds".to_owned()));
    assert!(fields.contains(&"jwtBearer.keyId".to_owned()));
    assert!(fields.contains(&"jwtBearer.claims.iat".to_owned()));
    assert!(fields.contains(&"jwtBearer.claims".to_owned()));
    config.ttl_seconds = 86_401;
    assert!(validate_jwt_bearer_config(&config)
        .iter()
        .any(|issue| issue.field == "jwtBearer.ttlSeconds"));
}

#[test]
fn request_auth_fields_validate_modes_and_legacy_semantics() {
    let id = "auth-0123456789abcdef0123456789abcdef";
    assert_eq!(validate_request_auth_fields(None, &None, "").unwrap(), None);
    assert_eq!(
        validate_request_auth_fields(None, &Some(id.into()), "").unwrap(),
        Some(id.to_owned())
    );
    assert_eq!(
        validate_request_auth_fields(Some(AuthMode::Inherit), &None, "").unwrap(),
        None
    );
    assert_eq!(
        validate_request_auth_fields(Some(AuthMode::Config), &Some(id.into()), "").unwrap(),
        Some(id.to_owned())
    );
    assert_eq!(
        validate_request_auth_fields(Some(AuthMode::Config), &None, "")
            .unwrap_err()
            .field,
        "authRef"
    );
    assert_eq!(
        validate_request_auth_fields(Some(AuthMode::None), &Some(id.into()), "")
            .unwrap_err()
            .field,
        "authRef"
    );
    assert_eq!(
        validate_request_auth_fields(Some(AuthMode::Inherit), &Some(id.into()), "")
            .unwrap_err()
            .field,
        "authRef"
    );
    assert_eq!(
        validate_collection_auth_fields(AuthMode::Inherit, &None)
            .unwrap_err()
            .field,
        "authMode"
    );
    assert_eq!(
        validate_collection_auth_fields(AuthMode::None, &None).unwrap(),
        None
    );
    assert_eq!(
        validate_collection_auth_fields(AuthMode::Config, &Some(id.into())).unwrap(),
        Some(id.to_owned())
    );
}

#[test]
fn effective_auth_inheritance_matrix_covers_request_folders_collection_and_legacy() {
    let a = "auth-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    let b = "auth-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    let c = "auth-cccccccccccccccccccccccccccccccc";
    let folder_chain = vec![
        AuthSetting {
            mode: AuthMode::Config,
            auth_ref: Some(b.into()),
        },
        AuthSetting {
            mode: AuthMode::Config,
            auth_ref: Some(a.into()),
        },
    ];
    let collection = AuthSetting {
        mode: AuthMode::Config,
        auth_ref: Some(c.into()),
    };

    // Legacy request with no authMode never inherits.
    assert_eq!(
        resolve_effective_auth(None, None, &folder_chain, &collection).unwrap(),
        EffectiveAuth::none()
    );
    // Legacy authRef maps to request config.
    assert_eq!(
        resolve_effective_auth(None, Some(a), &folder_chain, &collection)
            .unwrap()
            .source,
        AuthSource::Request
    );
    // Explicit request config wins over folders.
    let resolved =
        resolve_effective_auth(Some(AuthMode::Config), Some(a), &folder_chain, &collection)
            .unwrap();
    assert_eq!(resolved.auth_id, Some(AuthId(a.into())));
    assert_eq!(resolved.source, AuthSource::Request);
    // Request none stops inheritance.
    assert_eq!(
        resolve_effective_auth(Some(AuthMode::None), None, &folder_chain, &collection).unwrap(),
        EffectiveAuth::none()
    );
    // Inherit uses nearest folder config.
    let resolved =
        resolve_effective_auth(Some(AuthMode::Inherit), None, &folder_chain, &collection).unwrap();
    assert_eq!(resolved.auth_id, Some(AuthId(b.into())));
    assert_eq!(resolved.source, AuthSource::Folder);
    // Folder inherit is skipped; folder none stops.
    let chain = vec![
        AuthSetting {
            mode: AuthMode::None,
            auth_ref: None,
        },
        AuthSetting {
            mode: AuthMode::Config,
            auth_ref: Some(a.into()),
        },
    ];
    assert_eq!(
        resolve_effective_auth(Some(AuthMode::Inherit), None, &chain, &collection).unwrap(),
        EffectiveAuth::none()
    );
    let chain = vec![AuthSetting {
        mode: AuthMode::Inherit,
        auth_ref: None,
    }];
    let resolved =
        resolve_effective_auth(Some(AuthMode::Inherit), None, &chain, &collection).unwrap();
    assert_eq!(resolved.auth_id, Some(AuthId(c.into())));
    assert_eq!(resolved.source, AuthSource::Collection);
    // Collection none yields no auth.
    let resolved = resolve_effective_auth(
        Some(AuthMode::Inherit),
        None,
        &[AuthSetting {
            mode: AuthMode::Inherit,
            auth_ref: None,
        }],
        &AuthSetting::none(),
    )
    .unwrap();
    assert_eq!(resolved, EffectiveAuth::none());
    // Invalid config mode refs are rejected.
    assert!(resolve_effective_auth(Some(AuthMode::Config), None, &[], &collection).is_err());
    assert!(resolve_effective_auth(Some(AuthMode::None), Some(a), &[], &collection).is_err());
}

#[test]
fn folder_chain_helpers_walk_nearest_first_for_request_and_folder() {
    let auth = AuthMode::Config;
    let nodes = vec![CollectionNode::Folder {
        id: "fld-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(),
        name: "Outer".into(),
        auth_mode: auth,
        auth_ref: Some("auth-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into()),
        children: vec![CollectionNode::Folder {
            id: "fld-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb".into(),
            name: "Inner".into(),
            auth_mode: AuthMode::Inherit,
            auth_ref: None,
            children: vec![CollectionNode::Request {
                request_id: "req-1".into(),
            }],
        }],
    }];
    let request_chain = folder_auth_chain_for_request(&nodes, "req-1").unwrap();
    assert_eq!(request_chain.len(), 2);
    assert_eq!(request_chain[0].mode, AuthMode::Inherit);
    assert_eq!(request_chain[1].mode, AuthMode::Config);
    let folder_chain =
        folder_auth_chain_for_folder(&nodes, "fld-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb").unwrap();
    assert_eq!(folder_chain[0].mode, AuthMode::Inherit);
    assert_eq!(
        folder_chain[1].auth_ref.as_deref(),
        Some("auth-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
    );
    assert!(folder_auth_chain_for_request(&nodes, "req-missing").is_none());
}

#[test]
fn pkce_challenge_matches_rfc7636_vector_and_authorization_url_is_well_formed() {
    assert_eq!(
        pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    let (verifier, challenge, state) = generate_pkce_and_state().unwrap();
    assert!((43..=128).contains(&verifier.len()));
    assert_eq!(pkce_challenge(&verifier), challenge);
    assert!(!state.is_empty());
    assert_ne!(verifier, generate_pkce_and_state().unwrap().0);

    let mut config = oauth2_config();
    config.audience = Some("api://default".into());
    config
        .extra_params
        .insert("prompt".into(), "consent".into());
    let url = build_authorization_url(&config, &state, &challenge).unwrap();
    let parsed = url::Url::parse(&url).unwrap();
    let pairs: BTreeMap<String, String> = parsed
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    assert_eq!(pairs.get("response_type").map(String::as_str), Some("code"));
    assert_eq!(
        pairs.get("client_id").map(String::as_str),
        Some("apix-client")
    );
    assert_eq!(pairs.get("scope").map(String::as_str), Some("read write"));
    assert_eq!(pairs.get("state").map(String::as_str), Some(state.as_str()));
    assert_eq!(
        pairs.get("code_challenge").map(String::as_str),
        Some(challenge.as_str())
    );
    assert_eq!(
        pairs.get("code_challenge_method").map(String::as_str),
        Some("S256")
    );
    assert_eq!(
        pairs.get("audience").map(String::as_str),
        Some("api://default")
    );
    assert_eq!(pairs.get("prompt").map(String::as_str), Some("consent"));
}

#[test]
fn oauth2_callback_parser_distinguishes_invalid_state_denial_and_code() {
    let state = "state-123";
    let ok = parse_oauth2_callback(
        &format!("http://127.0.0.1:53682/callback?code=code-1&state={state}"),
        state,
    )
    .unwrap();
    assert_eq!(ok, "code-1");
    let bad_state = parse_oauth2_callback(
        "http://127.0.0.1:53682/callback?code=code-1&state=wrong",
        state,
    )
    .unwrap_err();
    assert_eq!(bad_state.code, error_codes::INVALID_INPUT);
    assert_eq!(bad_state.field_errors[0].field, "callbackUrl");
    assert!(!bad_state.message.contains("code-1"));
    let denied = parse_oauth2_callback(
        &format!("http://127.0.0.1:53682/callback?error=access_denied&state={state}"),
        state,
    )
    .unwrap_err();
    assert_eq!(denied.code, error_codes::AUTH_REFRESH_FAILED);
    assert!(!denied.retryable);
    assert_eq!(denied.message, "OAuth2 token refresh failed");
    let missing = parse_oauth2_callback(
        &format!("http://127.0.0.1:53682/callback?state={state}"),
        state,
    )
    .unwrap_err();
    assert_eq!(missing.code, error_codes::INVALID_INPUT);
}

#[test]
fn oauth2_token_response_parser_enforces_fields_and_sanitizes_errors() {
    let parsed = parse_oauth2_token_response(
        br#"{"access_token":"at-1","token_type":"Bearer","expires_in":60,"refresh_token":"rt-1","scope":"read"}"#,
    )
    .unwrap();
    assert_eq!(parsed.access_token, "at-1");
    assert_eq!(parsed.expires_in, Some(60));
    let default_type = parse_oauth2_token_response(br#"{"access_token":"at-2"}"#).unwrap();
    assert_eq!(default_type.token_type, "Bearer");
    for body in [
        br#"{"token_type":"Bearer"}"#.as_slice(),
        br#"{"access_token":"at","token_type":"MAC"}"#.as_slice(),
        br#"{"access_token":"at","expires_in":0}"#.as_slice(),
        br#"{"access_token":"at","expires_in":2592001}"#.as_slice(),
        br#"{"access_token":"at","refresh_token":""}"#.as_slice(),
        br#"{"error":"invalid_grant","error_description":"secret-marker"}"#.as_slice(),
        b"not-json",
    ] {
        let error = parse_oauth2_token_response(body).unwrap_err();
        assert_eq!(error.code, error_codes::AUTH_REFRESH_FAILED);
        assert!(!error.retryable);
        assert_eq!(error.message, "OAuth2 token refresh failed");
        assert!(!format!("{error:?}").contains("secret-marker"));
    }
    let now = Timestamp::parse_rfc3339("2026-12-23T00:00:00Z").unwrap();
    let expires_at = oauth2_token_expires_at(now, Some(60)).unwrap();
    assert_eq!(expires_at.to_rfc3339(), "2026-12-23T00:01:00Z");
    let record = OAuth2TokenRecord {
        access_token: "at-1".into(),
        token_type: "Bearer".into(),
        expires_at: Some(expires_at),
        scope: Some("read".into()),
    };
    let json = record.to_json().unwrap();
    assert!(json.contains("accessToken"));
    let parsed = OAuth2TokenRecord::from_json(&json).unwrap();
    assert_eq!(parsed, record);
    assert!(record.is_usable_at(Timestamp::parse_rfc3339("2026-12-23T00:00:20Z").unwrap()));
    assert!(!record.is_usable_at(Timestamp::parse_rfc3339("2026-12-23T00:00:31Z").unwrap()));
    let bad_type = json.replace("Bearer", "MAC");
    assert!(OAuth2TokenRecord::from_json(&bad_type).is_none());
}

#[test]
fn hs256_jwt_matches_known_vector_and_rejects_reserved_or_short_keys() {
    let config = jwt_config();
    let key = "test-signing-key-0123456789abcdef0123456789";
    let now = Timestamp::parse_rfc3339("2026-12-23T00:00:00Z").unwrap();
    let jwt = build_hs256_jwt(&config, key, now).unwrap();
    assert_eq!(
        jwt,
        "eyJhbGciOiJIUzI1NiIsImtpZCI6ImtpZC0xIiwidHlwIjoiSldUIn0.eyJhdWQiOiJhcGl4LXNtb2tlIiwiZXhwIjoxNzk3OTg0MzAwLCJpYXQiOjE3OTc5ODQwMDAsImlzcyI6Imlzc3Vlci1hIiwibGV2ZWwiOjMsIm5lc3RlZCI6eyJvayI6dHJ1ZX0sInJvbGUiOiJ0ZXN0ZXIiLCJzdWIiOiJzdWJqZWN0LWIifQ.0rTCFWY9SGrVI08IGdUXE2a0kLlsU7C0Lnth51lTvQo"
    );
    assert!(build_hs256_jwt(&config, "short", now).is_err());
    let mut reserved = config.clone();
    reserved
        .claims
        .insert("exp".into(), serde_json::Value::from(1));
    assert!(!validate_jwt_bearer_config(&reserved).is_empty());
    assert!(is_valid_jwt_signing_key(key));
    assert!(!is_valid_jwt_signing_key(&"a".repeat(31)));
    assert!(!is_valid_jwt_signing_key(&format!("{key}\n")));
}
