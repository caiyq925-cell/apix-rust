//! Regression tests for V0.1-008 variable scopes and dynamic tokens.

use super::*;

#[test]
fn plain_variable_validation_checks_enabled_keys_and_keeps_disabled_rows() {
    let rows = vec![
        KeyValue::enabled("ok_1", "value"),
        KeyValue::enabled("$guid", "reserved"),
        KeyValue::enabled("bad-name", "value"),
        KeyValue {
            key: "disabled bad-name".into(),
            value: String::new(),
            enabled: false,
        },
    ];
    let issues = validate_plain_variable_rows(&rows, "variables");
    let fields: Vec<&str> = issues.iter().map(|issue| issue.field.as_str()).collect();
    assert_eq!(fields, vec!["variables[1].key", "variables[2].key"]);
}

#[test]
fn variable_scopes_follow_frozen_precedence_and_first_enabled_within_scope() {
    let mut draft = sample_draft();
    draft.url = "http://{{k}}/{{dup}}/{{only_col}}/{{only_global}}/{{only_env}}".into();
    draft.variables = vec![
        KeyValue {
            key: "k".into(),
            value: "disabled-request".into(),
            enabled: false,
        },
        KeyValue::enabled("k", "request"),
        KeyValue::enabled("dup", "request-first"),
        KeyValue::enabled("dup", "request-second"),
    ];
    let environment = vec![
        EnvironmentVariable::plain("k", "env", true),
        EnvironmentVariable::plain("only_env", "env-only", true),
    ];
    let collection = vec![
        KeyValue::enabled("k", "collection"),
        KeyValue::enabled("only_col", "collection-only"),
        KeyValue::enabled("dup", "collection-duplicate"),
    ];
    let global = vec![
        KeyValue::enabled("k", "global"),
        KeyValue::enabled("only_global", "global-only"),
    ];
    let temporary = vec![KeyValue::enabled("k", "temporary")];

    let resolved = resolve_request_draft_variables_with_scopes(
        &draft,
        VariableScopes {
            temporary: &temporary,
            environment: &environment,
            collection: &collection,
            global: &global,
        },
        &NoopKeychain,
        &DeterministicDynamicValues,
    )
    .unwrap();
    assert_eq!(
        resolved.draft.url,
        "http://temporary/request-first/collection-only/global-only/env-only"
    );
    assert!(resolved.secret_values.contains(&"temporary".to_owned()));

    // Disabled Temporary row does not participate and falls back to Environment.
    let disabled_temp = vec![KeyValue {
        key: "k".into(),
        value: "off".into(),
        enabled: false,
    }];
    let resolved = resolve_request_draft_variables_with_scopes(
        &draft,
        VariableScopes {
            temporary: &disabled_temp,
            environment: &environment,
            collection: &collection,
            global: &global,
        },
        &NoopKeychain,
        &DeterministicDynamicValues,
    )
    .unwrap();
    assert_eq!(
        resolved.draft.url,
        "http://env/request-first/collection-only/global-only/env-only"
    );

    // Without a matching Environment key, Request shadows Collection and Global; a disabled
    // Request row is skipped in favor of the next enabled row, and duplicate enabled rows
    // pick the first.
    let environment_without_k = vec![EnvironmentVariable::plain("only_env", "env-only", true)];
    let resolved = resolve_request_draft_variables_with_scopes(
        &draft,
        VariableScopes {
            temporary: &[],
            environment: &environment_without_k,
            collection: &collection,
            global: &global,
        },
        &NoopKeychain,
        &DeterministicDynamicValues,
    )
    .unwrap();
    assert_eq!(
        resolved.draft.url,
        "http://request/request-first/collection-only/global-only/env-only"
    );
}

#[test]
fn environment_secret_is_read_only_when_it_wins_and_is_actually_referenced() {
    let env_id = EnvironmentId("env-0123456789abcdef0123456789abcdef".into());
    let secret_ref = build_secret_ref(&env_id, "api_token").unwrap();
    let environment = vec![EnvironmentVariable::secret(
        "api_token",
        secret_ref.clone(),
        true,
    )];
    let mut draft = sample_draft();
    draft.url = "http://example.test/{{api_token}}".into();
    // A shadowing Temporary row means the keychain must never be consulted.
    let temporary = vec![KeyValue::enabled("api_token", "temporary-token")];
    let unavailable = MapKeychain::failing(KeychainError::Unavailable);
    let resolved = resolve_request_draft_variables_with_scopes(
        &draft,
        VariableScopes {
            temporary: &temporary,
            environment: &environment,
            ..VariableScopes::default()
        },
        &unavailable,
        &DeterministicDynamicValues,
    )
    .unwrap();
    assert_eq!(resolved.draft.url, "http://example.test/temporary-token");
    assert_eq!(resolved.secret_values, vec!["temporary-token".to_owned()]);

    // When Environment wins (even over Request), the secret is read and marked for redaction.
    let secret = "synthetic-secret-value";
    let keychain = MapKeychain::with(&[(secret_ref.account(), secret)]);
    draft.variables = vec![KeyValue::enabled("api_token", "request-shadowed")];
    let resolved = resolve_request_draft_variables_with_scopes(
        &draft,
        VariableScopes {
            environment: &environment,
            ..VariableScopes::default()
        },
        &keychain,
        &DeterministicDynamicValues,
    )
    .unwrap();
    assert_eq!(resolved.draft.url, format!("http://example.test/{secret}"));
    assert_eq!(resolved.secret_values, vec![secret.to_owned()]);
}

#[test]
fn dynamic_variables_are_whitelisted_cached_per_call_and_deterministic_for_validation() {
    let deterministic = DeterministicDynamicValues;
    let mut draft = sample_draft();
    draft.body_kind = BodyKind::Raw;
    draft.url = "http://example.test/{{$guid}}/{{$timestamp}}/{{$isoTimestamp}}/{{$randomInt}}/{{$randomAlphaNumeric}}/{{$guid}}".into();
    draft.query = vec![KeyValue::enabled("v", "{{$guid}}")];
    draft.headers = vec![KeyValue::enabled("X-Dyn", "{{$guid}}-{{$randomInt}}")];
    draft.body = "guid={{$guid}}".into();
    let resolved = resolve_request_draft_variables_with_scopes(
        &draft,
        VariableScopes::default(),
        &NoopKeychain,
        &deterministic,
    )
    .unwrap();
    assert_eq!(
            resolved.draft.url,
            "http://example.test/00000000-0000-4000-8000-000000000000/0/1970-01-01T00:00:00Z/0/A/00000000-0000-4000-8000-000000000000"
        );
    assert_eq!(
        resolved.draft.query[0].value,
        "00000000-0000-4000-8000-000000000000"
    );
    assert_eq!(
        resolved.draft.headers[0].value,
        "00000000-0000-4000-8000-000000000000-0"
    );
    assert_eq!(
        resolved.draft.body,
        "guid=00000000-0000-4000-8000-000000000000"
    );

    struct CountingDynamic {
        guid_calls: std::sync::atomic::AtomicUsize,
    }
    impl DynamicValueProvider for CountingDynamic {
        fn guid(&self) -> String {
            let n = self
                .guid_calls
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
                + 1;
            format!("00000000-0000-4000-8000-{n:012x}")
        }
        fn timestamp_seconds(&self) -> String {
            "1700000000".into()
        }
        fn iso_timestamp(&self) -> String {
            "2023-11-14T22:13:20Z".into()
        }
        fn random_int(&self) -> u32 {
            1000
        }
        fn random_alpha_numeric(&self) -> char {
            'Z'
        }
    }
    let live = CountingDynamic {
        guid_calls: std::sync::atomic::AtomicUsize::new(0),
    };
    let first = resolve_request_draft_variables_with_scopes(
        &draft,
        VariableScopes::default(),
        &NoopKeychain,
        &live,
    )
    .unwrap();
    assert_eq!(
        live.guid_calls.load(std::sync::atomic::Ordering::SeqCst),
        1,
        "the same dynamic token must be generated once per resolution call"
    );
    assert_eq!(first.draft.query[0].value, first.draft.query[0].value);
    assert_eq!(
        first.draft.query[0].value,
        "00000000-0000-4000-8000-000000000001"
    );
    assert_eq!(
        first.draft.headers[0].value,
        "00000000-0000-4000-8000-000000000001-1000"
    );
    assert_eq!(
        first.draft.body,
        "guid=00000000-0000-4000-8000-000000000001"
    );
    let second = resolve_request_draft_variables_with_scopes(
        &draft,
        VariableScopes::default(),
        &NoopKeychain,
        &live,
    )
    .unwrap();
    assert_eq!(
        second.draft.query[0].value,
        "00000000-0000-4000-8000-000000000002"
    );

    // Known dynamic values exercise the deterministic provider's format contract.
    let uuid = deterministic.guid();
    assert_eq!(uuid.len(), 36);
    assert!(uuid
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
    assert_eq!(uuid.as_bytes()[14], b'4');
    assert!(matches!(uuid.as_bytes()[19], b'8' | b'9' | b'a' | b'b'));
    assert!(deterministic
        .timestamp_seconds()
        .bytes()
        .all(|b| b.is_ascii_digit()));
    assert!(deterministic.iso_timestamp().ends_with('Z'));
    assert!(deterministic.random_int() <= 1000);
    assert!(deterministic.random_alpha_numeric().is_ascii_alphanumeric());
}

#[test]
fn unknown_dynamic_tokens_and_unresolved_fields_report_names_and_paths_only() {
    let mut draft = sample_draft();
    draft.body_kind = BodyKind::Raw;
    draft.url = "http://example.test/{{$foo}}".into();
    let error = resolve_request_draft_variables_with_scopes(
        &draft,
        VariableScopes::default(),
        &NoopKeychain,
        &DeterministicDynamicValues,
    )
    .unwrap_err();
    assert_eq!(error.code, error_codes::VARIABLE_UNRESOLVED);
    assert_eq!(error.field_errors.len(), 1);
    assert_eq!(error.field_errors[0].field, "url");
    assert_eq!(error.field_errors[0].message, "Unresolved variable: $foo");
    assert!(!format!("{error:?}").contains("example.test"));

    let mut fields = sample_draft();
    fields.body_kind = BodyKind::Raw;
    fields.url = "http://example.test/{{missing_url}}?q=visible-query".into();
    fields.query = vec![KeyValue::enabled("q", "{{missing_query}}")];
    fields.path_params = vec![KeyValue::enabled("id", "{{missing_path}}")];
    fields.headers = vec![
        KeyValue::enabled("X-Ok", "1"),
        KeyValue::enabled("{{missing_header}}", "header-value"),
    ];
    fields.body = "body={{missing_body}}".into();
    let error = resolve_request_draft_variables_with_scopes(
        &fields,
        VariableScopes::default(),
        &NoopKeychain,
        &DeterministicDynamicValues,
    )
    .unwrap_err();
    let paths: Vec<&str> = error
        .field_errors
        .iter()
        .map(|issue| issue.field.as_str())
        .collect();
    assert_eq!(
        paths,
        vec![
            "url",
            "query[0].value",
            "headers[1].key",
            "pathParams[0].value",
            "body"
        ]
    );
    let serialized = format!("{error:?}");
    for leaked in ["visible-query", "header-value"] {
        assert!(
            !serialized.contains(leaked),
            "leaked {leaked}: {serialized}"
        );
    }
    assert!(serialized.contains("missing_query"));
    for issue in &error.field_errors {
        assert!(issue.message.starts_with("Unresolved variable: "));
    }

    let mut form = sample_draft();
    form.body_kind = BodyKind::FormUrlEncoded;
    form.form_fields = vec![KeyValue::enabled("field", "{{missing_form}}")];
    let error = resolve_request_draft_variables_with_scopes(
        &form,
        VariableScopes::default(),
        &NoopKeychain,
        &DeterministicDynamicValues,
    )
    .unwrap_err();
    assert_eq!(error.field_errors[0].field, "formFields[0].value");

    let mut multipart = sample_draft();
    multipart.body_kind = BodyKind::FormData;
    multipart.multipart_fields = vec![
        MultipartField {
            key: "a".into(),
            kind: MultipartFieldKind::Text,
            value: "ok".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        },
        MultipartField {
            key: "b".into(),
            kind: MultipartFieldKind::Text,
            value: "{{missing_multipart}}".into(),
            file_name: None,
            content_type: None,
            enabled: true,
        },
    ];
    let error = resolve_request_draft_variables_with_scopes(
        &multipart,
        VariableScopes::default(),
        &NoopKeychain,
        &DeterministicDynamicValues,
    )
    .unwrap_err();
    assert_eq!(error.field_errors[0].field, "multipartFields[1].value");

    let mut graphql = sample_draft();
    graphql.body_kind = BodyKind::Graphql;
    graphql.body = "query Q { ok }".into();
    graphql.graphql_variables = "{\"v\":\"{{missing_gql}}\"}".into();
    graphql.graphql_operation_name = Some("{{missing_op}}".into());
    let error = resolve_request_draft_variables_with_scopes(
        &graphql,
        VariableScopes::default(),
        &NoopKeychain,
        &DeterministicDynamicValues,
    )
    .unwrap_err();
    let paths: Vec<&str> = error
        .field_errors
        .iter()
        .map(|issue| issue.field.as_str())
        .collect();
    assert_eq!(paths, vec!["graphqlVariables", "graphqlOperationName"]);
}
