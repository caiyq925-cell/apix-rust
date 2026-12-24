//! V0.1-009 network settings and request override persistence tests.

use std::sync::Arc;

use apix_adapters::compose_with_report_and_keychain;
use apix_adapters::keychain::MemoryKeychain;
use apix_core::application::Application;
use apix_core::domain::{
    error_codes, BodyKind, CookieJarSettings, NetworkSettings, ProxyMode, ProxySettings,
    RequestDraft, RequestHooks, RequestNetwork, RequestProxyMode, RetrySettings,
};
use tempfile::TempDir;

fn draft(method: &str, url: &str) -> RequestDraft {
    RequestDraft {
        id: None,
        name: None,
        method: method.to_owned(),
        url: url.to_owned(),
        query: vec![],
        headers: vec![],
        body_kind: BodyKind::None,
        body: String::new(),
        form_fields: vec![],
        hooks: RequestHooks::default(),
        timeout_ms: 5_000,
        base_revision: None,
        auth_mode: None,

        auth_ref: None,
        path_params: vec![],
        multipart_fields: vec![],
        body_file_name: None,
        graphql_variables: String::new(),
        graphql_operation_name: None,
        variables: vec![],
        network: None,
    }
}

fn example_request(
    definition: &apix_core::domain::RequestDefinition,
) -> apix_core::domain::SavedExampleRequest {
    apix_core::domain::SavedExampleRequest {
        method: definition.method.clone(),
        url: definition.url.clone(),
        query: definition.query.clone(),
        headers: definition.headers.clone(),
        body_kind: definition.body_kind,
        body: definition.body.clone(),
        form_fields: definition.form_fields.clone(),
        path_params: definition.path_params.clone(),
        multipart_fields: definition.multipart_fields.clone(),
        body_file_name: definition.body_file_name.clone(),
        graphql_variables: definition.graphql_variables.clone(),
        graphql_operation_name: definition.graphql_operation_name.clone(),
        variables: definition.variables.clone(),
        pre_request_script: definition.hooks.pre_request.clone(),
        post_response_script: definition.hooks.post_response.clone(),
        timeout_ms: definition.timeout_ms,
        auth_mode: None,

        auth_ref: definition.auth_ref.clone(),
        network: definition.network.clone(),
    }
}

fn app_at(temp: &TempDir) -> (Application, std::path::PathBuf) {
    let root = temp.path().join("workspace");
    let app = compose_with_report_and_keychain(root.clone(), Arc::new(MemoryKeychain::new()))
        .unwrap()
        .application;
    (app, root)
}

#[tokio::test]
async fn network_yaml_is_lazy_strict_optimistic_and_prepares_workspace() {
    let temp = TempDir::new().unwrap();
    let (app, root) = app_at(&temp);
    let loaded = app.network_load().await.unwrap();
    assert_eq!(loaded.revision, None);
    assert_eq!(loaded.settings, NetworkSettings::default());
    assert!(!root.join("network.yaml").exists());

    // Uninitialized root: update calls prepare_workspace() before writing network.yaml.
    let custom = NetworkSettings {
        max_redirects: 3,
        retry: RetrySettings {
            backoff_ms: 100,
            ..RetrySettings::default()
        },
        proxy: ProxySettings {
            mode: ProxyMode::Custom,
            url: Some("http://127.0.0.1:18080".into()),
            no_proxy: vec!["localhost".into(), "*.internal.test".into()],
        },
        cookie_jar: CookieJarSettings {
            enabled: false,
            domains_allowlist: vec!["example.test".into()],
        },
        ..NetworkSettings::default()
    };
    let updated = app.network_update(custom.clone(), None).await.unwrap();
    let revision = updated.revision.clone().unwrap();
    assert!(revision.starts_with("rev-"));
    let raw = std::fs::read_to_string(root.join("network.yaml")).unwrap();
    assert!(raw.contains("formatVersion: 1"));
    assert!(raw.contains("maxRedirects: 3"));
    assert!(raw.contains("noProxy:"));
    assert!(!raw.contains("BEGIN CERTIFICATE"));
    assert!(root.join("apix.yaml").exists());

    let before = std::fs::read(root.join("apix.yaml")).unwrap();
    let conflict = app.network_update(custom.clone(), None).await.unwrap_err();
    assert_eq!(conflict.code, error_codes::SAVE_CONFLICT);
    assert_eq!(
        conflict.details.get("currentRevision").map(String::as_str),
        Some(revision.as_str())
    );
    assert_eq!(std::fs::read(root.join("apix.yaml")).unwrap(), before);

    let invalid = NetworkSettings {
        max_redirects: 21,
        retry: RetrySettings {
            max_attempts: 0,
            ..RetrySettings::default()
        },
        ..NetworkSettings::default()
    };
    let error = app
        .network_update(invalid, Some(revision.clone()))
        .await
        .unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    let fields: Vec<String> = error.field_errors.iter().map(|i| i.field.clone()).collect();
    assert!(fields.contains(&"settings.maxRedirects".to_owned()));
    assert!(fields.contains(&"settings.retry.maxAttempts".to_owned()));

    std::fs::write(
        root.join("network.yaml"),
        "formatVersion: 1\nrevision: rev-0123456789abcdef0123456789abcdef\nsettings:\n  unknown: true\n",
    )
    .unwrap();
    let corrupt = app.network_load().await.unwrap_err();
    assert_eq!(corrupt.code, error_codes::STORAGE_ERROR);
    // Corrupt file is never silently repaired by a read-only load.
    assert!(std::fs::read_to_string(root.join("network.yaml"))
        .unwrap()
        .contains("unknown: true"));
}

#[tokio::test]
async fn request_network_overrides_roundtrip_save_load_example_and_validate() {
    let temp = TempDir::new().unwrap();
    let (app, root) = app_at(&temp);
    app.workspace_open().await.unwrap();
    let mut request = draft("GET", "http://127.0.0.1:8787/ok");
    request.network = Some(RequestNetwork {
        follow_redirects: Some(false),
        max_redirects: Some(0),
        preserve_method_on_redirect: Some(true),
        preserve_authorization_on_cross_host: Some(true),
        remove_referer_on_redirect: Some(false),
        retry_max_attempts: Some(2),
        retry_allow_non_idempotent: Some(true),
        tls_insecure_skip_verify: Some(false),
        cookie_jar_disabled: Some(true),
        proxy_mode: Some(RequestProxyMode::Direct),
    });
    let saved = app.request_save(request).await.unwrap();
    assert_eq!(
        saved.network.as_ref().and_then(|n| n.max_redirects),
        Some(0)
    );
    let loaded = app.request_load(saved.id.as_str()).await.unwrap();
    assert_eq!(loaded.network, saved.network);
    let request_path = root
        .join("collections/col-default/requests")
        .join(format!("{}.yaml", saved.id.as_str()));
    let raw = std::fs::read_to_string(&request_path).unwrap();
    assert!(raw.contains("proxyMode: direct"));
    assert!(raw.contains("maxRedirects: 0"));
    assert!(raw.contains("followRedirects: false"));

    let example = app
        .example_save(apix_core::domain::SavedExampleDraft {
            id: None,
            request_id: saved.id.as_str().to_owned(),
            name: "Net Example".into(),
            request: example_request(&loaded),
            response: None,
            base_revision: None,
        })
        .await
        .unwrap();
    let example_loaded = app
        .example_load(saved.id.as_str(), &example.id)
        .await
        .unwrap();
    assert_eq!(example_loaded.request.network, loaded.network);
    let example_raw = std::fs::read_to_string(
        root.join("collections/col-default/requests")
            .join(saved.id.as_str())
            .join("examples")
            .join(format!("{}.yaml", example.id)),
    )
    .unwrap();
    assert!(example_raw.contains("network:"));
    assert!(example_raw.contains("cookieJarDisabled: true"));

    let mut empty = draft("GET", "http://127.0.0.1:8787/ok");
    empty.network = Some(RequestNetwork::default());
    let saved_empty = app.request_save(empty).await.unwrap();
    assert!(saved_empty.network.is_none());
    let empty_raw = std::fs::read_to_string(
        root.join("collections/col-default/requests")
            .join(format!("{}.yaml", saved_empty.id.as_str())),
    )
    .unwrap();
    assert!(!empty_raw.contains("network:"));

    let mut bad = draft("GET", "http://127.0.0.1:8787/ok");
    bad.network = Some(RequestNetwork {
        max_redirects: Some(21),
        retry_max_attempts: Some(0),
        ..RequestNetwork::default()
    });
    let error = app.request_save(bad).await.unwrap_err();
    assert_eq!(error.code, error_codes::INVALID_INPUT);
    let fields: Vec<String> = error.field_errors.iter().map(|i| i.field.clone()).collect();
    assert!(fields.contains(&"network.maxRedirects".to_owned()));
    assert!(fields.contains(&"network.retryMaxAttempts".to_owned()));
}
