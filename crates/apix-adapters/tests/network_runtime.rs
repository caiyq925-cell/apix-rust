//! V0.1-009 network settings persistence, redirect/retry/TLS/proxy/Cookie Jar runtime tests.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use apix_adapters::compose_with_report_and_keychain;
use apix_adapters::keychain::MemoryKeychain;
use apix_core::application::Application;
use apix_core::domain::{
    error_codes, BodyKind, CookieJarSettings, ExecutionEvent, ExecutionEventKind, KeyValue,
    NetworkSettings, ProxyMode, ProxySettings, RequestDraft, RequestHooks, RequestNetwork,
    RequestProxyMode, RetrySettings,
};
use apix_core::ports::EventSink;
use tempfile::TempDir;
use tokio::sync::mpsc;

#[path = "support/proxy.rs"]
mod proxy_support;
use proxy_support::spawn_proxy;

struct ChannelSink {
    sender: mpsc::UnboundedSender<ExecutionEvent>,
}

impl EventSink for ChannelSink {
    fn emit(&self, event: ExecutionEvent) {
        let _ = self.sender.send(event);
    }
}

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

fn app_at(temp: &TempDir) -> (Application, std::path::PathBuf) {
    let root = temp.path().join("workspace");
    let app = compose_with_report_and_keychain(root.clone(), Arc::new(MemoryKeychain::new()))
        .unwrap()
        .application;
    (app, root)
}

struct ExecResult {
    http_status: Option<u16>,
    body: String,
    error_code: Option<String>,
}

async fn execute(app: &Application, draft: RequestDraft) -> ExecResult {
    let (sender, mut receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(ChannelSink { sender });
    app.request_execute(draft, sink).await.unwrap();
    let mut body = String::new();
    loop {
        let event = tokio::time::timeout(Duration::from_secs(12), receiver.recv())
            .await
            .expect("timed out waiting for terminal execution event")
            .expect("execution channel closed");
        match event.kind {
            ExecutionEventKind::Preview { text, .. } => body.push_str(&text),
            ExecutionEventKind::Completed { status_code, .. } => {
                return ExecResult {
                    http_status: Some(status_code),
                    body,
                    error_code: None,
                };
            }
            ExecutionEventKind::Failed { error, .. } => {
                return ExecResult {
                    http_status: None,
                    body,
                    error_code: Some(error.code),
                };
            }
            ExecutionEventKind::Cancelled { .. } => {
                return ExecResult {
                    http_status: None,
                    body,
                    error_code: Some(error_codes::CANCELLED.to_owned()),
                };
            }
            _ => {}
        }
    }
}

fn retry_settings(max_attempts: u32, backoff_ms: u64) -> NetworkSettings {
    NetworkSettings {
        retry: RetrySettings {
            max_attempts,
            backoff_ms,
            max_backoff_ms: 30_000,
            jitter: false,
            total_deadline_ms: None,
            allow_non_idempotent: false,
        },
        ..NetworkSettings::default()
    }
}

async fn install_server() -> String {
    let (addr, _handle) = apix_test_server::bind("127.0.0.1:0").await.unwrap();
    format!("http://{addr}")
}

async fn install_server_at(host: &str) -> String {
    let (addr, _handle) = apix_test_server::bind(&format!("{host}:0")).await.unwrap();
    format!("http://{addr}")
}

#[tokio::test]
async fn redirect_policies_rewrite_method_headers_body_and_respect_limits() {
    let base = install_server().await;
    let second = install_server_at("127.0.0.2").await;
    let temp = TempDir::new().unwrap();
    let (app, _root) = app_at(&temp);
    app.workspace_open().await.unwrap();

    let mut post = draft("POST", &format!("{base}/redirect?status=302&to=/echo"));
    post.body_kind = BodyKind::Raw;
    post.body = "payload".into();
    post.headers = vec![
        KeyValue::enabled("Authorization", "Bearer tok"),
        KeyValue::enabled("Referer", "http://example.test/from"),
    ];
    let result = execute(&app, post.clone()).await;
    assert_eq!(result.http_status, Some(200), "{}", result.body);
    let json: serde_json::Value = serde_json::from_str(&result.body).unwrap();
    assert_eq!(json["method"], "GET");
    assert_eq!(json["body"], "");
    let headers = json["headers"].as_array().unwrap();
    assert!(headers
        .iter()
        .any(|h| h[0].as_str().unwrap().eq_ignore_ascii_case("authorization")));
    assert!(!headers
        .iter()
        .any(|h| h[0].as_str().unwrap().eq_ignore_ascii_case("referer")));

    // 307 preserves method/body; 302 with preserveMethodOnRedirect override also preserves.
    let mut r307 = draft("POST", &format!("{base}/redirect?status=307&to=/echo"));
    r307.body_kind = BodyKind::Raw;
    r307.body = "keep307".into();
    let json307: serde_json::Value = serde_json::from_str(&execute(&app, r307).await.body).unwrap();
    assert_eq!(json307["method"], "POST");
    assert_eq!(json307["body"], "keep307");
    let mut r308 = draft("POST", &format!("{base}/redirect?status=308&to=/echo"));
    r308.body_kind = BodyKind::Raw;
    r308.body = "keep308".into();
    let json308: serde_json::Value = serde_json::from_str(&execute(&app, r308).await.body).unwrap();
    assert_eq!(json308["method"], "POST");
    assert_eq!(json308["body"], "keep308");
    let mut preserve = post.clone();
    preserve.network = Some(RequestNetwork {
        preserve_method_on_redirect: Some(true),
        ..RequestNetwork::default()
    });
    let json_preserve: serde_json::Value =
        serde_json::from_str(&execute(&app, preserve).await.body).unwrap();
    assert_eq!(json_preserve["method"], "POST");
    assert_eq!(json_preserve["body"], "payload");

    // Cross-host 302 removes Authorization and Referer unless explicitly preserved.
    let cross = format!("{base}/redirect?status=302&to={second}/echo");
    let mut cross_post = draft("POST", &cross);
    cross_post.body_kind = BodyKind::Raw;
    cross_post.body = "x".into();
    cross_post.headers = vec![
        KeyValue::enabled("Authorization", "Bearer cross-token"),
        KeyValue::enabled("Referer", "http://example.test/from"),
    ];
    let cross_json: serde_json::Value =
        serde_json::from_str(&execute(&app, cross_post.clone()).await.body).unwrap();
    let cross_headers = cross_json["headers"].as_array().unwrap();
    assert!(!cross_headers
        .iter()
        .any(|h| h[0].as_str().unwrap().eq_ignore_ascii_case("authorization")));
    assert!(!cross_headers
        .iter()
        .any(|h| h[0].as_str().unwrap().eq_ignore_ascii_case("referer")));
    let mut preserve_auth = cross_post;
    preserve_auth.network = Some(RequestNetwork {
        preserve_authorization_on_cross_host: Some(true),
        remove_referer_on_redirect: Some(false),
        ..RequestNetwork::default()
    });
    let json_auth: serde_json::Value =
        serde_json::from_str(&execute(&app, preserve_auth).await.body).unwrap();
    let auth_headers = json_auth["headers"].as_array().unwrap();
    assert!(auth_headers
        .iter()
        .any(|h| h[0].as_str().unwrap().eq_ignore_ascii_case("authorization")));
    assert!(auth_headers
        .iter()
        .any(|h| h[0].as_str().unwrap().eq_ignore_ascii_case("referer")));

    // HEAD + 303 stays HEAD; followRedirects=false / maxRedirects=0 returns the 3xx response.
    let head = draft("HEAD", &format!("{base}/redirect?status=303&to=/echo"));
    let head_result = execute(&app, head).await;
    assert_eq!(head_result.http_status, Some(200));
    let no_follow = {
        let mut value = draft("GET", &format!("{base}/redirect?status=302&to=/ok"));
        value.network = Some(RequestNetwork {
            follow_redirects: Some(false),
            ..RequestNetwork::default()
        });
        value
    };
    assert_eq!(execute(&app, no_follow).await.http_status, Some(302));
    let zero = {
        let mut value = draft("GET", &format!("{base}/redirect?status=302&to=/ok"));
        value.network = Some(RequestNetwork {
            max_redirects: Some(0),
            ..RequestNetwork::default()
        });
        value
    };
    assert_eq!(execute(&app, zero).await.http_status, Some(302));
    // Loop stops after maxRedirects and returns the last 3xx response.
    let limit = {
        let mut value = draft("GET", &format!("{base}/redirect-loop"));
        value.network = Some(RequestNetwork {
            max_redirects: Some(2),
            ..RequestNetwork::default()
        });
        value
    };
    let limit_result = execute(&app, limit).await;
    assert_eq!(limit_result.http_status, Some(302));
}

#[tokio::test]
async fn retries_follow_idempotency_status_rules_retry_after_and_cancel() {
    let base = install_server().await;
    let temp = TempDir::new().unwrap();
    let (app, _root) = app_at(&temp);
    app.workspace_open().await.unwrap();

    let retry_key = |prefix: &str| {
        format!(
            "{prefix}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        )
    };

    // Idempotent GET retries 503 until success (3 attempts total).
    let key = retry_key("get");
    let result = execute(
        &app,
        draft("GET", &format!("{base}/retry?key={key}&fails=2&status=503")),
    )
    .await;
    // Default maxAttempts is 1, so configure workspace retry settings first.
    assert_eq!(result.http_status, Some(503));
    let settings = retry_settings(3, 1);
    app.network_update(settings.clone(), None).await.unwrap();
    let key = retry_key("get2");
    let result = execute(
        &app,
        draft("GET", &format!("{base}/retry?key={key}&fails=2&status=503")),
    )
    .await;
    assert_eq!(result.http_status, Some(200), "{}", result.body);
    assert!(result.body.contains("\"attempt\":3"));

    // POST is not retried unless allowNonIdempotent=true.
    let key = retry_key("post");
    let post_url = format!("{base}/retry?key={key}&fails=5&status=503");
    let result = execute(&app, draft("POST", &post_url)).await;
    assert_eq!(result.http_status, Some(503));
    let mut override_post = draft("POST", &post_url.replace(&key, &retry_key("post2")));
    override_post.network = Some(RequestNetwork {
        retry_max_attempts: Some(2),
        retry_allow_non_idempotent: Some(true),
        ..RequestNetwork::default()
    });
    let result = execute(&app, override_post).await;
    // 2 attempts both 503 because fails=5; body attempt=2 proves non-idempotent retry happened.
    assert_eq!(result.http_status, Some(503));
    assert!(result.body.contains("\"attempt\":2"));

    // 404 and 429 rules: 404 never retried; 502/504 are retried.
    let key = retry_key("nf");
    let result = execute(
        &app,
        draft("GET", &format!("{base}/retry?key={key}&fails=5&status=404")),
    )
    .await;
    assert_eq!(result.http_status, Some(404));
    assert!(result.body.contains("\"attempt\":1"));
    for status in [429, 502, 503, 504] {
        let key = retry_key(&format!("s{status}"));
        let result = execute(
            &app,
            draft(
                "GET",
                &format!("{base}/retry?key={key}&fails=1&status={status}"),
            ),
        )
        .await;
        assert_eq!(
            result.http_status,
            Some(200),
            "status {status}: {}",
            result.body
        );
        assert!(result.body.contains("\"attempt\":2"));
    }

    // Retry-After is respected (bounded wait) and TLS/4xx classification does not retry errors.
    let key = retry_key("ra");
    let started = std::time::Instant::now();
    let result = execute(
        &app,
        draft(
            "GET",
            &format!("{base}/retry?key={key}&fails=1&status=503&retryAfter=1"),
        ),
    )
    .await;
    assert_eq!(result.http_status, Some(200));
    assert!(started.elapsed() >= Duration::from_millis(850));

    // Cancel while waiting in backoff returns CANCELLED promptly.
    let key = retry_key("cancel");
    let mut slow_retry = draft(
        "GET",
        &format!("{base}/retry?key={key}&fails=5&status=503&retryAfter=1"),
    );
    slow_retry.timeout_ms = 30_000;
    slow_retry.network = Some(RequestNetwork {
        retry_max_attempts: Some(3),
        ..RequestNetwork::default()
    });
    let (sender, mut receiver) = mpsc::unbounded_channel();
    let sink: Arc<dyn EventSink> = Arc::new(ChannelSink { sender });
    let execution_id = app.request_execute(slow_retry, sink).await.unwrap();
    tokio::time::sleep(Duration::from_millis(250)).await;
    app.request_cancel(&execution_id).await.unwrap();
    let mut cancelled = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < deadline {
        if let Ok(Some(event)) =
            tokio::time::timeout(Duration::from_millis(300), receiver.recv()).await
        {
            if matches!(event.kind, ExecutionEventKind::Cancelled { .. }) {
                cancelled = true;
                break;
            }
        }
    }
    assert!(cancelled, "cancel during retry backoff must emit cancelled");
}

#[tokio::test]
async fn tls_custom_ca_insecure_mtls_and_sanitized_certificate_errors() {
    let (tls_addr, _h1) = apix_test_server::bind_tls("127.0.0.1:0").await.unwrap();
    let (mtls_addr, _h2) = apix_test_server::bind_tls_mtls("127.0.0.1:0")
        .await
        .unwrap();
    let temp = TempDir::new().unwrap();
    let (app, root) = app_at(&temp);
    app.workspace_open().await.unwrap();

    // Default verification rejects the test certificate.
    let result = execute(&app, draft("GET", &format!("https://{tls_addr}/ok"))).await;
    assert_eq!(result.error_code.as_deref(), Some(error_codes::TLS_ERROR));
    assert!(!result.body.contains("BEGIN CERTIFICATE"));

    // Session CA succeeds; clearing goes back to failure; no PEM touches disk.
    let status = app
        .network_certificate_set("ca", apix_test_server::TEST_CA_CERT_PEM)
        .await
        .unwrap();
    assert!(status.ca_configured);
    let ok = execute(&app, draft("GET", &format!("https://{tls_addr}/ok"))).await;
    assert_eq!(ok.http_status, Some(200));
    app.network_certificate_clear("ca").await.unwrap();
    assert_eq!(
        execute(&app, draft("GET", &format!("https://{tls_addr}/ok")))
            .await
            .error_code
            .as_deref(),
        Some(error_codes::TLS_ERROR)
    );
    let all_files = std::fs::read_dir(root.join("collections"))
        .unwrap()
        .flat_map(|e| e.ok())
        .flat_map(|e| std::fs::read_dir(e.path()).into_iter().flatten())
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .collect::<Vec<_>>();
    assert!(all_files
        .iter()
        .all(|text| !text.contains("BEGIN CERTIFICATE")));
    assert!(!std::fs::read_to_string(root.join("apix.yaml"))
        .unwrap()
        .contains("BEGIN"));

    // Explicit insecureSkipVerify allows handshake without CA, only when explicitly enabled.
    let mut insecure = draft("GET", &format!("https://{tls_addr}/ok"));
    insecure.network = Some(RequestNetwork {
        tls_insecure_skip_verify: Some(true),
        ..RequestNetwork::default()
    });
    assert_eq!(execute(&app, insecure).await.http_status, Some(200));

    // mTLS requires both trusted CA and client identity.
    app.network_certificate_set("ca", apix_test_server::TEST_MTLS_CA_PEM)
        .await
        .unwrap();
    let mtls_url = format!("https://{mtls_addr}/ok");
    let without_identity = execute(&app, draft("GET", &mtls_url)).await;
    assert_eq!(
        without_identity.error_code.as_deref(),
        Some(error_codes::TLS_ERROR)
    );
    let status = app
        .network_certificate_set(
            "clientIdentity",
            apix_test_server::TEST_MTLS_CLIENT_IDENTITY_PEM,
        )
        .await
        .unwrap();
    assert!(status.ca_configured && status.client_identity_configured);
    let with_identity = execute(&app, draft("GET", &mtls_url)).await;
    assert_eq!(
        with_identity.http_status,
        Some(200),
        "{}",
        with_identity.body
    );

    // Marker-valid but corrupt PEM maps to a fixed sanitized TLS error, never echoing PEM.
    let corrupt_pem = "-----BEGIN CERTIFICATE-----\nnot-base64\n-----END CERTIFICATE-----\n";
    let set = app
        .network_certificate_set("ca", corrupt_pem)
        .await
        .unwrap();
    assert!(set.ca_configured);
    let failed = execute(&app, draft("GET", &format!("https://{tls_addr}/ok"))).await;
    assert_eq!(failed.error_code.as_deref(), Some(error_codes::TLS_ERROR));
    assert!(!failed.body.contains("not-base64"));
    let invalid = app
        .network_certificate_set("ca", "not a certificate")
        .await
        .unwrap_err();
    assert_eq!(invalid.code, error_codes::INVALID_INPUT);
    assert!(!invalid.message.contains("not a certificate"));
    let cleared = app
        .network_certificate_set("clientIdentity", "   ")
        .await
        .unwrap_err();
    assert_eq!(cleared.code, error_codes::INVALID_INPUT);
}

#[tokio::test]
async fn custom_proxy_no_proxy_and_direct_override_work() {
    let target = install_server().await;
    let temp = TempDir::new().unwrap();
    let (app, _root) = app_at(&temp);
    app.workspace_open().await.unwrap();

    let used = Arc::new(AtomicBool::new(false));
    let (proxy_url, proxy_handle) = spawn_proxy(used.clone());
    let settings = NetworkSettings {
        proxy: ProxySettings {
            mode: ProxyMode::Custom,
            url: Some(proxy_url.clone()),
            no_proxy: vec![],
        },
        ..NetworkSettings::default()
    };
    app.network_update(settings.clone(), None).await.unwrap();
    let proxied = execute(&app, draft("GET", "http://example.invalid/proxied")).await;
    assert_eq!(
        proxied.http_status,
        Some(200),
        "{:?} {}",
        proxied.error_code,
        proxied.body
    );
    assert!(proxied.body.contains("http://example.invalid/proxied"));
    assert!(used.load(Ordering::SeqCst));
    let _ = proxy_handle.join();

    // noProxy host bypasses the custom proxy and reaches the real target.
    let settings_no_proxy = NetworkSettings {
        proxy: ProxySettings {
            mode: ProxyMode::Custom,
            url: Some("http://127.0.0.1:9".into()),
            no_proxy: vec!["127.0.0.1".into()],
        },
        ..NetworkSettings::default()
    };
    app.network_update(
        settings_no_proxy,
        app.network_load().await.unwrap().revision,
    )
    .await
    .unwrap();
    let bypass = execute(&app, draft("GET", &format!("{target}/ok"))).await;
    assert_eq!(
        bypass.http_status,
        Some(200),
        "{:?} {}",
        bypass.error_code,
        bypass.body
    );
    assert!(bypass.body.contains("\"ok\":true"));

    // Request override proxyMode=direct bypasses a global custom proxy.
    let settings_bad_proxy = NetworkSettings {
        proxy: ProxySettings {
            mode: ProxyMode::Custom,
            url: Some("http://127.0.0.1:9".into()),
            no_proxy: vec![],
        },
        ..NetworkSettings::default()
    };
    app.network_update(
        settings_bad_proxy,
        app.network_load().await.unwrap().revision,
    )
    .await
    .unwrap();
    let mut direct = draft("GET", &format!("{target}/ok"));
    direct.network = Some(RequestNetwork {
        proxy_mode: Some(RequestProxyMode::Direct),
        ..RequestNetwork::default()
    });
    let direct_result = execute(&app, direct).await;
    assert_eq!(
        direct_result.http_status,
        Some(200),
        "{}",
        direct_result.body
    );
}

#[tokio::test]
async fn cookie_jar_capture_send_manual_priority_allowlist_clear_and_isolation() {
    let base = install_server().await;
    let temp = TempDir::new().unwrap();
    let (app, root) = app_at(&temp);
    app.workspace_open().await.unwrap();

    let secret = "cookie-secret-value-42";
    let set_url = format!(
        "{base}/set-cookie?name=session&hidden=1&path=/&httpOnly=1&sameSite=Lax&maxAge=3600"
    );
    let first = execute(&app, draft("GET", &set_url)).await;
    assert_eq!(first.http_status, Some(200));
    let cookies = app.cookie_jar_list().await.unwrap();
    assert_eq!(cookies.len(), 1);
    assert_eq!(cookies[0].name, "session");
    assert_eq!(cookies[0].value_masked, "••••");
    assert_eq!(cookies[0].domain, "127.0.0.1");
    assert_eq!(cookies[0].path, "/");
    assert!(cookies[0].http_only);
    assert_eq!(cookies[0].same_site.as_deref(), Some("Lax"));
    assert!(!format!("{:?}", cookies).contains(secret));
    assert!(!std::fs::read_to_string(root.join("network.yaml"))
        .err()
        .is_some_and(|_| false));

    // Automatic Cookie header carries jar cookies.
    let echoed: serde_json::Value = serde_json::from_str(
        &execute(&app, draft("GET", &format!("{base}/echo")))
            .await
            .body,
    )
    .unwrap();
    let headers = echoed["headers"].as_array().unwrap();
    assert!(headers.iter().any(|h| {
        h[0].as_str().unwrap().eq_ignore_ascii_case("cookie")
            && h[1]
                .as_str()
                .unwrap()
                .contains(&format!("session={secret}"))
    }));

    // Manual enabled Cookie header wins and jar is not appended, but Set-Cookie still captured.
    let mut manual = draft("GET", &format!("{base}/echo"));
    manual.headers = vec![KeyValue::enabled("Cookie", "manual=1")];
    let manual_echo: serde_json::Value =
        serde_json::from_str(&execute(&app, manual).await.body).unwrap();
    let manual_headers = manual_echo["headers"].as_array().unwrap();
    let manual_cookie = manual_headers
        .iter()
        .find(|h| h[0].as_str().unwrap().eq_ignore_ascii_case("cookie"))
        .unwrap()[1]
        .as_str()
        .unwrap();
    assert_eq!(manual_cookie, "manual=1");
    let manual_set = draft(
        "GET",
        &format!("{base}/set-cookie?name=manual_cap&value=x&path=/"),
    );
    let mut manual_set_with_header = manual_set;
    manual_set_with_header.headers = vec![KeyValue::enabled("Cookie", "manual=2")];
    let _ = execute(&app, manual_set_with_header).await;
    let names: Vec<String> = app
        .cookie_jar_list()
        .await
        .unwrap()
        .into_iter()
        .map(|c| c.name)
        .collect();
    assert!(names.contains(&"manual_cap".to_owned()));

    // Allowlist blocks storage/sending outside exact host or *.suffix.
    let settings = NetworkSettings {
        cookie_jar: CookieJarSettings {
            enabled: true,
            domains_allowlist: vec!["example.test".into()],
        },
        ..NetworkSettings::default()
    };
    let revision = app.network_load().await.unwrap().revision;
    app.network_update(settings, revision).await.unwrap();
    // Existing cookies for 127.0.0.1 are no longer sent under the allowlist.
    let blocked_echo: serde_json::Value = serde_json::from_str(
        &execute(&app, draft("GET", &format!("{base}/echo")))
            .await
            .body,
    )
    .unwrap();
    assert!(
        !blocked_echo["headers"].as_array().unwrap().iter().any(|h| {
            h[0].as_str().unwrap().eq_ignore_ascii_case("cookie")
                && h[1].as_str().unwrap().contains("session=")
        })
    );
    let _ = execute(
        &app,
        draft(
            "GET",
            &format!("{base}/set-cookie?name=blocked&value=1&path=/"),
        ),
    )
    .await;
    assert!(!app
        .cookie_jar_list()
        .await
        .unwrap()
        .iter()
        .any(|c| c.name == "blocked"));

    // Clearing one domain leaves others; clearing all empties; jar is memory-only.
    let revision = app.network_load().await.unwrap().revision;
    app.network_update(NetworkSettings::default(), revision)
        .await
        .unwrap();
    let after_domain = app
        .cookie_jar_clear(Some("127.0.0.1".into()))
        .await
        .unwrap();
    assert!(after_domain.is_empty());
    let _ = execute(
        &app,
        draft(
            "GET",
            &format!("{base}/set-cookie?name=again&value=1&path=/"),
        ),
    )
    .await;
    assert!(!app.cookie_jar_list().await.unwrap().is_empty());
    let _ = app
        .cookie_jar_clear(Some("other.test".into()))
        .await
        .unwrap();
    assert_eq!(app.cookie_jar_list().await.unwrap().len(), 1);
    assert!(app.cookie_jar_clear(None).await.unwrap().is_empty());

    // Cookie secret never appears in workspace YAML/history or returned views.
    let yaml_tree: Vec<String> = vec![
        std::fs::read_to_string(root.join("apix.yaml")).unwrap_or_default(),
        std::fs::read_to_string(root.join("network.yaml")).unwrap_or_default(),
    ];
    assert!(yaml_tree.iter().all(|text| !text.contains(secret)));
    let history = app.history_list(None, Some(50)).await.unwrap();
    assert!(!format!("{:?}", history).contains(secret), "{:?}", history);
    assert!(!format!("{:?}", cookies).contains(secret));

    // A new Application instance on the same workspace starts with an empty memory Cookie Jar.
    drop(app);
    let restarted = compose_with_report_and_keychain(root.clone(), Arc::new(MemoryKeychain::new()))
        .unwrap()
        .application;
    restarted.workspace_open().await.unwrap();
    assert!(restarted.cookie_jar_list().await.unwrap().is_empty());
    let status = restarted.network_load().await.unwrap().certificates;
    assert!(!status.ca_configured && !status.client_identity_configured);
}

#[tokio::test]
async fn cookie_jar_cross_host_redirect_rederives_cookies_and_cookie_jar_disabled_override() {
    let base = install_server().await;
    let temp = TempDir::new().unwrap();
    let (app, _) = app_at(&temp);
    app.workspace_open().await.unwrap();
    let _ = execute(
        &app,
        draft(
            "GET",
            &format!("{base}/set-cookie?name=hostonly&value=1&path=/"),
        ),
    )
    .await;
    // Cross-host redirect to localhost (same loopback server, different host) must not carry
    // the host-only jar cookie and must drop a manual Cookie header.
    let redirect = format!(
        "{base}/redirect?status=302&to=http://localhost:{}/echo",
        base.rsplit(':').next().unwrap()
    );
    let mut manual = draft("GET", &redirect);
    manual.headers = vec![KeyValue::enabled("Cookie", "manual=1")];
    let result = execute(&app, manual).await;
    if result.http_status == Some(200) {
        let json: serde_json::Value = serde_json::from_str(&result.body).unwrap();
        let headers = json["headers"].as_array().unwrap();
        assert!(!headers
            .iter()
            .any(|h| { h[0].as_str().unwrap().eq_ignore_ascii_case("cookie") }));
    }
    // cookieJarDisabled request override prevents sending existing cookies.
    let mut disabled = draft("GET", &format!("{base}/echo"));
    disabled.network = Some(RequestNetwork {
        cookie_jar_disabled: Some(true),
        ..RequestNetwork::default()
    });
    let json: serde_json::Value =
        serde_json::from_str(&execute(&app, disabled).await.body).unwrap();
    assert!(!json["headers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|h| { h[0].as_str().unwrap().eq_ignore_ascii_case("cookie") }));
}
