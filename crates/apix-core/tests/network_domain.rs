//! V0.1-009 network settings, request overrides, retry helpers and Cookie Jar domain tests.

use apix_core::domain::*;

fn ts(raw: &str) -> Timestamp {
    Timestamp::parse_rfc3339(raw).unwrap()
}

#[test]
fn defaults_and_validation_boundaries_match_frozen_spec() {
    let defaults = NetworkSettings::default();
    assert!(defaults.follow_redirects);
    assert_eq!(defaults.max_redirects, 5);
    assert!(!defaults.preserve_method_on_redirect);
    assert!(!defaults.preserve_authorization_on_cross_host);
    assert!(defaults.remove_referer_on_redirect);
    assert_eq!(defaults.retry.max_attempts, 1);
    assert_eq!(defaults.retry.backoff_ms, 500);
    assert_eq!(defaults.retry.max_backoff_ms, 30_000);
    assert!(defaults.retry.jitter);
    assert_eq!(defaults.retry.total_deadline_ms, None);
    assert!(!defaults.retry.allow_non_idempotent);
    assert!(!defaults.tls.insecure_skip_verify);
    assert_eq!(defaults.proxy.mode, ProxyMode::None);
    assert!(defaults.cookie_jar.enabled);
    assert!(validate_network_settings(&defaults).is_empty());

    let mut settings = defaults.clone();
    settings.max_redirects = 21;
    settings.retry.max_attempts = 0;
    settings.retry.backoff_ms = 60_001;
    settings.retry.max_backoff_ms = 300_001;
    settings.retry.total_deadline_ms = Some(0);
    settings.proxy.mode = ProxyMode::Custom;
    settings.proxy.url = Some("http://user:pass@127.0.0.1:8080".into());
    settings.proxy.no_proxy = vec!["bad pattern".into()];
    settings.cookie_jar.domains_allowlist = vec!["ftp://example.test".into()];
    let fields: Vec<String> = validate_network_settings(&settings)
        .into_iter()
        .map(|issue| issue.field)
        .collect();
    assert!(fields.contains(&"settings.maxRedirects".to_owned()));
    assert!(fields.contains(&"settings.retry.maxAttempts".to_owned()));
    assert!(fields.contains(&"settings.retry.backoffMs".to_owned()));
    assert!(fields.contains(&"settings.retry.maxBackoffMs".to_owned()));
    assert!(fields.contains(&"settings.retry.totalDeadlineMs".to_owned()));
    assert!(fields.contains(&"settings.proxy.url".to_owned()));
    assert!(fields.contains(&"settings.proxy.noProxy[0]".to_owned()));
    assert!(fields.contains(&"settings.cookieJar.domainsAllowlist[0]".to_owned()));

    let mut valid = defaults.clone();
    valid.max_redirects = 0;
    valid.retry.max_attempts = 10;
    valid.retry.backoff_ms = 0;
    valid.retry.total_deadline_ms = Some(300_000);
    valid.proxy.mode = ProxyMode::Custom;
    valid.proxy.url = Some("http://127.0.0.1:8080".into());
    valid.proxy.no_proxy = vec!["localhost".into(), "*.internal.test".into()];
    valid.cookie_jar.domains_allowlist = vec!["example.test".into(), "*.example.test".into()];
    assert!(validate_network_settings(&valid).is_empty());

    assert!(validate_proxy_url("https://127.0.0.1:9443").is_ok());
    assert!(validate_proxy_url("socks5://127.0.0.1:1080").is_err());
    assert!(validate_proxy_url("http://u:p@127.0.0.1:8080").is_err());
    assert!(validate_proxy_url(&format!("http://127.0.0.1:8080/{}", "a".repeat(2049))).is_err());
}

#[test]
fn request_network_overrides_preserve_explicit_false_and_zero() {
    let defaults = NetworkSettings::default();
    let overrides = RequestNetwork {
        follow_redirects: Some(false),
        max_redirects: Some(0),
        preserve_method_on_redirect: Some(true),
        preserve_authorization_on_cross_host: Some(true),
        remove_referer_on_redirect: Some(false),
        retry_max_attempts: Some(2),
        retry_allow_non_idempotent: Some(true),
        tls_insecure_skip_verify: Some(true),
        cookie_jar_disabled: Some(true),
        proxy_mode: Some(RequestProxyMode::Direct),
    };
    assert!(validate_request_network(&overrides).is_empty());
    let effective = apply_request_network(&defaults, Some(&overrides));
    assert!(!effective.follow_redirects);
    assert_eq!(effective.max_redirects, 0);
    assert!(effective.preserve_method_on_redirect);
    assert!(effective.preserve_authorization_on_cross_host);
    assert!(!effective.remove_referer_on_redirect);
    assert_eq!(effective.retry.max_attempts, 2);
    assert!(effective.retry.allow_non_idempotent);
    assert!(effective.tls.insecure_skip_verify);
    assert!(!effective.cookie_jar.enabled);
    assert_eq!(effective.proxy.mode, ProxyMode::None);

    let mut custom = defaults.clone();
    custom.proxy.mode = ProxyMode::Custom;
    custom.proxy.url = Some("http://127.0.0.1:8080".into());
    let inherited = apply_request_network(&custom, Some(&RequestNetwork::default()));
    assert_eq!(inherited.proxy.mode, ProxyMode::Custom);
    assert_eq!(
        inherited.proxy.url.as_deref(),
        Some("http://127.0.0.1:8080")
    );
    let disabled = apply_request_network(
        &custom,
        Some(&RequestNetwork {
            cookie_jar_disabled: Some(false),
            ..RequestNetwork::default()
        }),
    );
    assert!(disabled.cookie_jar.enabled);
    assert!(RequestNetwork::default().normalized().is_none());
    assert!(RequestNetwork {
        max_redirects: Some(0),
        ..RequestNetwork::default()
    }
    .normalized()
    .is_some());
    assert_eq!(
        validate_request_network(&RequestNetwork {
            retry_max_attempts: Some(0),
            max_redirects: Some(21),
            ..RequestNetwork::default()
        })
        .len(),
        2
    );
}

#[test]
fn retry_delay_retry_after_and_http_dates_are_bounded_and_deterministic() {
    assert_eq!(compute_retry_delay_ms(1, 500, 30_000, false, 0), 500);
    assert_eq!(compute_retry_delay_ms(2, 500, 30_000, false, 0), 1000);
    assert_eq!(compute_retry_delay_ms(10, 500, 30_000, false, 0), 30_000);
    assert_eq!(compute_retry_delay_ms(1, 500, 30_000, true, 20), 600);
    assert_eq!(compute_retry_delay_ms(1, 500, 30_000, true, -20), 400);
    assert_eq!(compute_retry_delay_ms(1, 500, 30_000, true, 99), 600);
    assert_eq!(compute_retry_after_ms("2", 0, 30_000), Some(2000));
    assert_eq!(compute_retry_after_ms("60", 0, 30_000), Some(30_000));
    assert_eq!(compute_retry_after_ms("garbage", 0, 30_000), None);
    let now = parse_http_date_unix("Wed, 21 Oct 2015 07:28:00 GMT").unwrap();
    assert_eq!(
        compute_retry_after_ms("Wed, 21 Oct 2015 07:28:05 GMT", now, 30_000),
        Some(5000)
    );
    assert_eq!(
        compute_retry_after_ms("Wed, 21 Oct 2015 07:27:50 GMT", now, 30_000),
        Some(0)
    );
}

#[test]
fn pem_validation_requires_complete_markers_and_size_limit() {
    let ca = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
    assert!(validate_ca_pem(ca).is_ok());
    assert!(validate_client_identity_pem(ca).is_err());
    let identity = format!("{ca}-----BEGIN PRIVATE KEY-----\nBBBB\n-----END PRIVATE KEY-----\n");
    assert!(validate_client_identity_pem(&identity).is_ok());
    let huge = format!("{ca}{}", "x".repeat(70 * 1024));
    let error = validate_ca_pem(&huge).unwrap_err();
    assert_eq!(error.field, "caPem");
    assert!(!error.message.contains("BEGIN CERTIFICATE"));
}

#[test]
fn cookie_jar_parses_attributes_routes_and_masks_values() {
    let now = ts("2026-12-23T12:00:00Z");
    let mut jar = CookieJar::new();
    assert!(jar.process_set_cookie(
        "https://api.example.test/a/b",
        "sid=secret-value; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=3600",
        &[],
        now
    ));
    assert!(jar.process_set_cookie(
        "https://api.example.test/a/b/c",
        "scoped=one; Domain=.example.test; Path=/a",
        &[],
        now
    ));
    assert!(jar.process_set_cookie("http://other.test/", "host=two; Path=/", &[], now));
    assert!(!jar.process_set_cookie(
        "https://api.example.test/",
        "sid=gone; Path=/; Max-Age=0",
        &[],
        now
    ));
    assert!(jar.process_set_cookie(
        "https://api.example.test/a/b/c",
        "scoped=two; Domain=.example.test; Path=/a",
        &[],
        now
    ));
    let header = jar
        .cookie_header_for("https://api.example.test/a/b", &[], now)
        .unwrap();
    assert_eq!(header, "scoped=two");
    assert!(!jar
        .cookie_header_for("http://api.example.test/a/b", &[], now)
        .unwrap_or_default()
        .contains("sid"));
    assert!(jar
        .cookie_header_for("https://other.test/", &["*.example.test".into()], now)
        .is_none());
    assert_eq!(
        jar.cookie_header_for(
            "https://api.example.test/a/b",
            &["*.example.test".into()],
            now
        ),
        Some("scoped=two".to_owned())
    );
    let views = jar.views();
    assert_eq!(views.len(), 2);
    assert!(views.iter().all(|view| view.value_masked == "••••"));
    assert!(views.iter().all(|view| !view.value_masked.contains("two")));
    let host_view = views.iter().find(|view| view.name == "host").unwrap();
    assert!(host_view.host_only);
    jar.clear(Some("other.test"));
    assert!(jar.views().iter().all(|view| view.domain != "other.test"));
    jar.clear(None);
    assert!(jar.is_empty());
}

#[test]
fn cookie_jar_default_path_secure_domain_rules_allowlist_and_capacity() {
    let now = ts("2026-12-23T12:00:00Z");
    let mut jar = CookieJar::new();
    assert_eq!(default_cookie_path("/a/b/c"), "/a/b");
    assert_eq!(default_cookie_path("/a"), "/");
    assert!(jar.process_set_cookie("https://app.example.test/x/y", "default=1", &[], now));
    assert_eq!(
        jar.cookie_header_for("https://app.example.test/x/y", &[], now),
        Some("default=1".to_owned())
    );
    assert!(jar
        .cookie_header_for("https://app.example.test/other", &[], now)
        .is_none());
    assert!(jar
        .cookie_header_for("https://app.example.test/xy", &[], now)
        .is_none());

    assert!(!jar.process_set_cookie("https://app.example.test/", "bad=1; Domain=test", &[], now));
    assert!(!jar.process_set_cookie(
        "https://app.example.test/",
        "bad=2; Domain=other.test",
        &[],
        now
    ));
    assert!(jar.process_set_cookie("https://127.0.0.1/", "ip=1; Domain=127.0.0.1", &[], now));
    assert_eq!(
        jar.cookie_header_for("https://127.0.0.1/", &[], now),
        Some("ip=1".to_owned())
    );
    assert!(!jar.process_set_cookie("https://127.0.0.1/", "ip=2; Domain=example.test", &[], now));

    assert!(!jar.process_set_cookie(
        "https://blocked.test/",
        "blocked=1",
        &["example.test".into()],
        now
    ));
    assert!(jar.process_set_cookie(
        "https://sub.example.test/",
        "allowed=1",
        &["*.example.test".into()],
        now
    ));
    assert!(jar
        .cookie_header_for("https://blocked.test/", &["example.test".into()], now)
        .is_none());
    assert!(!jar.process_set_cookie(
        "https://secure.test/",
        "s=1; Secure; Expires=Thu, 01 Jan 1970 00:00:00 GMT",
        &[],
        now
    ));
    assert!(jar.process_set_cookie(
        "https://secure.test/",
        "s=2; Secure; Max-Age=999999",
        &[],
        now
    ));
    assert_eq!(jar.cookie_header_for("http://secure.test/", &[], now), None);
    assert!(jar
        .cookie_header_for("https://secure.test/", &[], now)
        .is_some());
    jar.purge_expired(ts("2027-12-23T12:00:00Z"));
    assert!(jar
        .cookie_header_for("https://secure.test/", &[], now)
        .is_none());

    for index in 0..330 {
        assert!(jar.process_set_cookie(
            "https://capacity.test/",
            &format!("c{index}=v; Path=/"),
            &["capacity.test".into()],
            now
        ));
    }
    let views = jar.views();
    assert!(views.len() <= MAX_COOKIES);
    assert!(!views.iter().any(|view| view.name == "c0"));
    let big = format!("too-big={}", "x".repeat(MAX_COOKIE_BYTES));
    assert!(!jar.process_set_cookie(
        "https://capacity.test/",
        &big,
        &["capacity.test".into()],
        now
    ));
}
