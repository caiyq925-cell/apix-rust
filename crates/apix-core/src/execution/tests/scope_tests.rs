//! V0.1-008 scoped snapshot regression tests.

use super::*;

#[test]
fn scoped_snapshot_uses_five_layers_live_dynamic_cache_and_temp_redaction() {
    let env_id = crate::domain::EnvironmentId("env-0123456789abcdef0123456789abcdef".into());
    let secret_ref = domain::build_secret_ref(&env_id, "host").unwrap();
    let environment = vec![EnvironmentVariable::secret("host", secret_ref, true)];
    let temporary = vec![KeyValue::enabled("host", "temp-host.example.test")];
    let mut input = draft();
    input.method = "POST".into();
    input.query = vec![];
    input.url = "http://{{host}}/{{$guid}}?q={{$guid}}".into();
    input.headers = vec![KeyValue::enabled("X-Guid", "{{$guid}}")];
    input.body_kind = BodyKind::Raw;
    input.body = "guid={{$guid}}".into();
    // The environment secret is shadowed by Temporary and must not be read.
    let keychain = TestKeychain::failing(KeychainError::NotFound);
    let snapshot = prepare_snapshot_with_scopes(
        &input,
        ExecutionId("exec-scoped".into()),
        Timestamp::parse_rfc3339("2026-12-22T00:00:00Z").unwrap(),
        VariableScopes {
            temporary: &temporary,
            environment: &environment,
            ..VariableScopes::default()
        },
        &domain::DeterministicDynamicValues,
        None,
        &keychain,
    )
    .unwrap();
    let guid = "00000000-0000-4000-8000-000000000000";
    assert_eq!(
        snapshot.url(),
        format!("http://temp-host.example.test/{guid}?q={guid}")
    );
    assert_eq!(snapshot.headers()[0].value, guid);
    assert_eq!(snapshot.body(), Some(format!("guid={guid}").as_bytes()));
    assert_eq!(
        snapshot.sensitive_values(),
        ["temp-host.example.test".to_owned()]
    );

    let digest = domain::request_digest_with_redactions(
        snapshot.method(),
        snapshot.url(),
        snapshot.headers(),
        snapshot.sensitive_header_names(),
        snapshot.sensitive_query_names(),
        snapshot.sensitive_values(),
    );
    assert!(!digest.url.contains("temp-host.example.test"));
}
