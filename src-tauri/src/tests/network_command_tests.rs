use super::*;
use apix_core::contract::{
    CookieJarClearParams, NetworkCertificateKindParams, NetworkCertificateSetParams,
    NetworkLoadResponse, NetworkUpdateParams,
};

fn network_settings() -> contract::NetworkSettings {
    contract::NetworkSettings {
        follow_redirects: true,
        max_redirects: 3,
        preserve_method_on_redirect: false,
        preserve_authorization_on_cross_host: false,
        remove_referer_on_redirect: true,
        retry: contract::NetworkRetrySettings {
            max_attempts: 2,
            backoff_ms: DecimalU64(100),
            max_backoff_ms: DecimalU64(5_000),
            jitter: false,
            total_deadline_ms: Some(DecimalU64(10_000)),
            allow_non_idempotent: false,
        },
        tls: contract::NetworkTlsSettings {
            insecure_skip_verify: false,
        },
        proxy: contract::NetworkProxySettings {
            mode: contract::NetworkProxyMode::None,
            url: None,
            no_proxy: vec!["localhost".into()],
        },
        cookie_jar: contract::NetworkCookieJarSettings {
            enabled: true,
            domains_allowlist: vec!["example.test".into()],
        },
    }
}

#[tokio::test]
async fn network_commands_map_settings_certificates_and_cookies() {
    let (_temp, app) = temp_app();

    let initial: NetworkLoadResponse = network_load_inner(&app).await.unwrap();
    assert_eq!(initial.revision, None);
    assert_eq!(
        initial.settings,
        contract::NetworkSettings::from(domain::NetworkSettings::default())
    );
    assert!(!initial.certificates.ca_configured);

    let updated = network_update_inner(
        &app,
        NetworkUpdateParams {
            settings: network_settings(),
            base_revision: None,
        },
    )
    .await
    .unwrap();
    assert!(updated.revision.as_deref().unwrap().starts_with("rev-"));
    assert_eq!(updated.settings.max_redirects, 3);
    assert_eq!(updated.settings.retry.max_attempts, 2);

    let loaded = network_load_inner(&app).await.unwrap();
    assert_eq!(loaded.settings, updated.settings);

    let conflict = network_update_inner(
        &app,
        NetworkUpdateParams {
            settings: network_settings(),
            base_revision: None,
        },
    )
    .await
    .unwrap_err();
    assert_eq!(conflict.code, domain::error_codes::SAVE_CONFLICT);
    assert_eq!(
        conflict
            .details
            .as_ref()
            .and_then(|details| details.get("currentRevision")),
        updated.revision.as_ref()
    );

    let bad_marker = network_certificate_set_inner(
        &app,
        NetworkCertificateSetParams {
            kind: contract::NetworkCertificateKind::Ca,
            pem: "not a pem".into(),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(bad_marker.code, domain::error_codes::INVALID_INPUT);
    assert!(!bad_marker.message.contains("not a pem"));

    let pem = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
    let set = network_certificate_set_inner(
        &app,
        NetworkCertificateSetParams {
            kind: contract::NetworkCertificateKind::Ca,
            pem: pem.into(),
        },
    )
    .await
    .unwrap();
    assert!(set.ca_configured);
    assert_eq!(
        network_certificate_set_inner(
            &app,
            NetworkCertificateSetParams {
                kind: contract::NetworkCertificateKind::ClientIdentity,
                pem: pem.into(),
            },
        )
        .await
        .unwrap_err()
        .code,
        domain::error_codes::INVALID_INPUT
    );
    let cleared = network_certificate_clear_inner(
        &app,
        NetworkCertificateKindParams {
            kind: contract::NetworkCertificateKind::Ca,
        },
    )
    .await
    .unwrap();
    assert!(!cleared.ca_configured);

    let cookies = cookie_jar_list_inner(&app).await.unwrap();
    assert!(cookies.cookies.is_empty());
    let cleared = cookie_jar_clear_inner(&app, CookieJarClearParams { domain: None })
        .await
        .unwrap();
    assert!(cleared.cookies.is_empty());
    let invalid = cookie_jar_clear_inner(
        &app,
        CookieJarClearParams {
            domain: Some(" ".into()),
        },
    )
    .await
    .unwrap_err();
    assert_eq!(invalid.code, domain::error_codes::INVALID_INPUT);
}
