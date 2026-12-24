//! Five-layer variable-scope snapshot preparation.

use super::*;

/// V0.1-008 snapshot preparation using the unified five-layer variable scopes and dynamic
/// value provider. Save validation and execution both go through the same resolution logic.
pub fn prepare_snapshot_with_scopes(
    draft: &RequestDraft,
    execution_id: ExecutionId,
    created_at: Timestamp,
    scopes: VariableScopes<'_>,
    dynamic: &dyn DynamicValueProvider,
    auth: Option<ExecutionAuth<'_>>,
    keychain: &dyn KeychainPort,
) -> Result<ExecutionSnapshot, AppError> {
    prepare_snapshot_with_scopes_and_network(
        draft,
        execution_id,
        created_at,
        scopes,
        dynamic,
        auth,
        keychain,
        NetworkSettings::default(),
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn prepare_snapshot_with_scopes_and_network(
    draft: &RequestDraft,
    execution_id: ExecutionId,
    created_at: Timestamp,
    scopes: VariableScopes<'_>,
    dynamic: &dyn DynamicValueProvider,
    auth: Option<ExecutionAuth<'_>>,
    keychain: &dyn KeychainPort,
    network_defaults: NetworkSettings,
    ca_pem: Option<String>,
    client_identity_pem: Option<String>,
) -> Result<ExecutionSnapshot, AppError> {
    let resolved_request =
        domain::resolve_request_draft_variables_with_scopes(draft, scopes, keychain, dynamic)?;
    let mut sensitive_values = resolved_request.secret_values;
    let mut resolved = resolved_request.draft;
    resolved.method = domain::normalize_method(&resolved.method);
    let issues = domain::validate_request_content(&resolved);
    if !issues.is_empty() {
        return Err(AppError::validation("Request validation failed", issues));
    }
    let effective_network =
        domain::apply_request_network(&network_defaults, resolved.network.as_ref());
    let network_issues = domain::validate_network_settings(&effective_network);
    if !network_issues.is_empty() {
        return Err(AppError::validation(
            "Request validation failed",
            network_issues,
        ));
    }

    let mut sensitive_headers: Vec<String> = Vec::new();
    let mut sensitive_queries: Vec<String> = Vec::new();
    let mut injected_header: Option<KeyValue> = None;
    let mut injected_query: Option<KeyValue> = None;
    if let Some(auth) = auth {
        let conflicts = domain::validate_auth_header_conflict(&resolved.headers, auth.config);
        if !conflicts.is_empty() {
            return Err(AppError::validation("Request validation failed", conflicts));
        }
        let push_sensitive = |values: &mut Vec<String>, value: &str| {
            if !value.is_empty() && !values.iter().any(|item| item == value) {
                values.push(value.to_owned());
            }
        };
        match &auth.config.params {
            AuthParams::Bearer { .. } | AuthParams::Basic { .. } | AuthParams::ApiKey { .. } => {
                let secret_ref = auth
                    .config
                    .secret_ref()
                    .expect("legacy auth types carry a canonical secret ref");
                let secret = auth
                    .keychain
                    .get_secret(secret_ref.account())
                    .map_err(domain::keychain_error_to_app)?;
                push_sensitive(&mut sensitive_values, &secret);
                match &auth.config.params {
                    AuthParams::Bearer { .. } => {
                        let value = format!("Bearer {secret}");
                        if !domain::is_valid_header_value(&value) {
                            return Err(invalid_auth_secret());
                        }
                        sensitive_headers.push("Authorization".to_owned());
                        injected_header = Some(KeyValue::enabled("Authorization", value));
                    }
                    AuthParams::Basic { username, .. } => {
                        use base64::Engine as _;
                        let encoded = base64::engine::general_purpose::STANDARD
                            .encode(format!("{username}:{secret}").as_bytes());
                        sensitive_headers.push("Authorization".to_owned());
                        injected_header = Some(KeyValue::enabled(
                            "Authorization",
                            format!("Basic {encoded}"),
                        ));
                    }
                    AuthParams::ApiKey {
                        api_key_name,
                        api_key_location,
                        ..
                    } => match api_key_location {
                        ApiKeyLocation::Header => {
                            if !domain::is_valid_header_name(api_key_name)
                                || !domain::is_valid_header_value(&secret)
                            {
                                return Err(invalid_auth_secret());
                            }
                            sensitive_headers.push(api_key_name.clone());
                            injected_header = Some(KeyValue::enabled(api_key_name.clone(), secret));
                        }
                        ApiKeyLocation::Query => {
                            if !domain::is_valid_api_key_name(api_key_name, ApiKeyLocation::Query) {
                                return Err(invalid_auth_secret());
                            }
                            sensitive_queries.push(api_key_name.clone());
                            injected_query = Some(KeyValue::enabled(api_key_name.clone(), secret));
                        }
                    },
                    _ => unreachable!("matched legacy auth types"),
                }
            }
            AuthParams::OAuth2 { .. } => {
                let token = auth
                    .oauth2_access_token
                    .filter(|value| !value.is_empty())
                    .ok_or_else(AppError::secret_not_found)?;
                let value = format!("Bearer {token}");
                if !domain::is_valid_header_value(&value) {
                    return Err(invalid_auth_secret());
                }
                push_sensitive(&mut sensitive_values, token);
                sensitive_headers.push("Authorization".to_owned());
                injected_header = Some(KeyValue::enabled("Authorization", value));
            }
            AuthParams::JwtBearer {
                config,
                signing_key_secret_ref,
            } => {
                let signing_key = auth
                    .keychain
                    .get_secret(signing_key_secret_ref.account())
                    .map_err(domain::keychain_error_to_app)?;
                if !domain::is_valid_jwt_signing_key(&signing_key) {
                    return Err(AppError::secret_not_found());
                }
                let jwt = domain::build_hs256_jwt(config, &signing_key, created_at)?;
                let value = format!("Bearer {jwt}");
                if !domain::is_valid_header_value(&value) {
                    return Err(invalid_auth_secret());
                }
                push_sensitive(&mut sensitive_values, &signing_key);
                push_sensitive(&mut sensitive_values, &jwt);
                sensitive_headers.push("Authorization".to_owned());
                injected_header = Some(KeyValue::enabled("Authorization", value));
            }
        }
    }

    if let Some(query) = injected_query {
        resolved.query.push(query);
    }
    let path_resolved_url = domain::replace_path_placeholders(&resolved.url, &resolved.path_params)
        .map_err(|issues| AppError::validation("Request validation failed", issues))?;
    let url = domain::resolve_url(&path_resolved_url, &resolved.query).ok_or_else(|| {
        AppError::validation(
            "Request validation failed",
            vec![FieldIssue::new("url", "Invalid URL")],
        )
    })?;

    let mut generated_content_type: Option<String> = None;
    let body = match resolved.body_kind {
        BodyKind::None => None,
        BodyKind::Json | BodyKind::Raw | BodyKind::Xml => Some(resolved.body.as_bytes().to_vec()),
        BodyKind::FormUrlEncoded => {
            Some(domain::encode_form_fields(&resolved.form_fields).into_bytes())
        }
        BodyKind::Binary => {
            Some(domain::decode_base64_strict(&resolved.body).ok_or_else(|| {
                AppError::validation(
                    "Request validation failed",
                    vec![FieldIssue::new("body", "Binary body must be valid base64")],
                )
            })?)
        }
        BodyKind::Graphql => {
            let envelope = domain::build_graphql_body(
                &resolved.body,
                &resolved.graphql_variables,
                resolved.graphql_operation_name.as_deref(),
            )
            .map_err(|issue| AppError::validation("Request validation failed", vec![issue]))?;
            Some(envelope)
        }
        BodyKind::FormData => {
            let seed = format!("{}:{}", execution_id.as_str(), created_at.to_rfc3339());
            let (bytes, content_type) =
                domain::build_multipart_payload(&resolved.multipart_fields, &seed).map_err(
                    |issue| AppError::validation("Request validation failed", vec![issue]),
                )?;
            generated_content_type = Some(content_type);
            Some(bytes)
        }
    };

    let mut headers: Vec<KeyValue> = resolved
        .headers
        .iter()
        .filter(|header| header.enabled)
        .cloned()
        .collect();
    if let Some(header) = injected_header {
        headers.push(header);
    }
    let has_content_type = headers
        .iter()
        .any(|header| header.key.eq_ignore_ascii_case("content-type"));
    match resolved.body_kind {
        BodyKind::FormData => {
            headers.retain(|header| !header.key.eq_ignore_ascii_case("content-type"));
            if let Some(content_type) = generated_content_type {
                headers.push(KeyValue::enabled("Content-Type", content_type));
            }
        }
        BodyKind::Json | BodyKind::Graphql if !has_content_type => {
            headers.push(KeyValue::enabled("Content-Type", domain::JSON_MEDIA_TYPE));
        }
        BodyKind::FormUrlEncoded if !has_content_type => {
            headers.push(KeyValue::enabled(
                "Content-Type",
                domain::FORM_URLENCODED_MEDIA_TYPE,
            ));
        }
        BodyKind::Xml if !has_content_type => {
            headers.push(KeyValue::enabled("Content-Type", domain::XML_MEDIA_TYPE));
        }
        BodyKind::Binary if !has_content_type => {
            headers.push(KeyValue::enabled("Content-Type", domain::BINARY_MEDIA_TYPE));
        }
        _ => {}
    }

    let hooks: &RequestHooks = &draft.hooks;
    Ok(ExecutionSnapshot {
        execution_id,
        request_id: draft.id.clone(),
        method: resolved.method,
        url,
        headers,
        body,
        timeout: Duration::from_millis(resolved.timeout_ms),
        pre_hook: DisabledHook::new(HookStage::PreRequest, hooks.pre_request.clone()),
        post_hook: DisabledHook::new(HookStage::PostResponse, hooks.post_response.clone()),
        created_at,
        sensitive_headers,
        sensitive_queries,
        sensitive_values,
        network: effective_network,
        ca_pem,
        client_identity_pem,
    })
}
