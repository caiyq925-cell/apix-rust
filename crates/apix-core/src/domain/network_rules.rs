//! Network settings validation, host pattern matching and PEM boundary validation.

use super::network::{
    NetworkSettings, ProxyMode, RequestNetwork, MAX_BACKOFF_MS, MAX_CERT_PEM_BYTES,
    MAX_NETWORK_LIST_ITEMS, MAX_PROXY_URL_BYTES, MAX_REDIRECTS_LIMIT, MAX_RETRY_ATTEMPTS,
    MAX_RETRY_BACKOFF_MS, MAX_TOTAL_DEADLINE_MS, MIN_RETRY_ATTEMPTS,
};
use super::FieldIssue;

pub fn validate_network_settings(settings: &NetworkSettings) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if settings.max_redirects > MAX_REDIRECTS_LIMIT {
        issues.push(FieldIssue::new(
            "settings.maxRedirects",
            format!("maxRedirects must be between 0 and {MAX_REDIRECTS_LIMIT}"),
        ));
    }
    if !(MIN_RETRY_ATTEMPTS..=MAX_RETRY_ATTEMPTS).contains(&settings.retry.max_attempts) {
        issues.push(FieldIssue::new(
            "settings.retry.maxAttempts",
            format!("maxAttempts must be between {MIN_RETRY_ATTEMPTS} and {MAX_RETRY_ATTEMPTS}"),
        ));
    }
    if settings.retry.backoff_ms > MAX_BACKOFF_MS {
        issues.push(FieldIssue::new(
            "settings.retry.backoffMs",
            format!("backoffMs must not exceed {MAX_BACKOFF_MS}"),
        ));
    }
    if settings.retry.max_backoff_ms > MAX_RETRY_BACKOFF_MS {
        issues.push(FieldIssue::new(
            "settings.retry.maxBackoffMs",
            format!("maxBackoffMs must not exceed {MAX_RETRY_BACKOFF_MS}"),
        ));
    }
    if let Some(total) = settings.retry.total_deadline_ms {
        if total == 0 || total > MAX_TOTAL_DEADLINE_MS {
            issues.push(FieldIssue::new(
                "settings.retry.totalDeadlineMs",
                format!("totalDeadlineMs must be between 1 and {MAX_TOTAL_DEADLINE_MS}"),
            ));
        }
    }
    match settings.proxy.mode {
        ProxyMode::None => {}
        ProxyMode::Custom => match settings.proxy.url.as_deref() {
            None | Some("") => issues.push(FieldIssue::new(
                "settings.proxy.url",
                "A proxy URL is required when proxy mode is custom",
            )),
            Some(raw) => {
                if let Err(message) = validate_proxy_url(raw) {
                    issues.push(FieldIssue::new("settings.proxy.url", message));
                }
            }
        },
    }
    if settings.proxy.mode == ProxyMode::None {
        if let Some(raw) = settings.proxy.url.as_deref() {
            if validate_proxy_url(raw).is_err() {
                issues.push(FieldIssue::new(
                    "settings.proxy.url",
                    "Proxy URL must use http or https without userinfo",
                ));
            }
        }
    }
    if settings.proxy.no_proxy.len() > MAX_NETWORK_LIST_ITEMS {
        issues.push(FieldIssue::new(
            "settings.proxy.noProxy",
            format!("noProxy may contain at most {MAX_NETWORK_LIST_ITEMS} entries"),
        ));
    }
    for (index, entry) in settings.proxy.no_proxy.iter().enumerate() {
        if !is_valid_host_pattern(entry) {
            issues.push(FieldIssue::new(
                format!("settings.proxy.noProxy[{index}]"),
                "noProxy entries must be a host or *.suffix",
            ));
        }
    }
    if settings.cookie_jar.domains_allowlist.len() > MAX_NETWORK_LIST_ITEMS {
        issues.push(FieldIssue::new(
            "settings.cookieJar.domainsAllowlist",
            format!("domainsAllowlist may contain at most {MAX_NETWORK_LIST_ITEMS} entries"),
        ));
    }
    for (index, entry) in settings.cookie_jar.domains_allowlist.iter().enumerate() {
        if !is_valid_host_pattern(entry) {
            issues.push(FieldIssue::new(
                format!("settings.cookieJar.domainsAllowlist[{index}]"),
                "Allowlist entries must be a host or *.suffix",
            ));
        }
    }
    issues
}

pub fn validate_request_network(network: &RequestNetwork) -> Vec<FieldIssue> {
    let mut issues = Vec::new();
    if let Some(max) = network.max_redirects {
        if max > MAX_REDIRECTS_LIMIT {
            issues.push(FieldIssue::new(
                "network.maxRedirects",
                format!("maxRedirects must be between 0 and {MAX_REDIRECTS_LIMIT}"),
            ));
        }
    }
    if let Some(attempts) = network.retry_max_attempts {
        if !(MIN_RETRY_ATTEMPTS..=MAX_RETRY_ATTEMPTS).contains(&attempts) {
            issues.push(FieldIssue::new(
                "network.retryMaxAttempts",
                format!(
                    "retryMaxAttempts must be between {MIN_RETRY_ATTEMPTS} and {MAX_RETRY_ATTEMPTS}"
                ),
            ));
        }
    }
    issues
}

pub fn validate_proxy_url(raw: &str) -> Result<(), &'static str> {
    if raw.is_empty() || raw.len() > MAX_PROXY_URL_BYTES {
        return Err("Proxy URL must be 1-2048 bytes");
    }
    let parsed = url::Url::parse(raw).map_err(|_| "Proxy URL is invalid")?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("Proxy URL must use http or https");
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err("Proxy URL must not contain userinfo");
    }
    if parsed.host_str().is_none() {
        return Err("Proxy URL must contain a host");
    }
    Ok(())
}

/// Validates a host or `*.suffix` pattern used by noProxy / cookie allowlist.
pub fn is_valid_host_pattern(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > 253 || raw.chars().any(char::is_whitespace) {
        return false;
    }
    let host = raw.strip_prefix("*.").unwrap_or(raw);
    if host.is_empty() || host.starts_with('.') || host.ends_with('.') || host.contains('*') {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && label
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    })
}

pub fn host_matches_pattern(host: &str, pattern: &str) -> bool {
    let host = normalize_host(host);
    let pattern = pattern.trim().to_ascii_lowercase();
    if let Some(suffix) = pattern.strip_prefix("*.") {
        host.len() > suffix.len() + 1 && host.ends_with(&format!(".{suffix}"))
    } else {
        host == pattern
    }
}

pub fn host_matches_any(host: &str, patterns: &[String]) -> bool {
    patterns.is_empty()
        || patterns
            .iter()
            .any(|pattern| host_matches_pattern(host, pattern))
}

pub fn normalize_host(raw: &str) -> String {
    raw.trim()
        .to_ascii_lowercase()
        .trim_end_matches('.')
        .to_owned()
}

pub fn is_ip_host(host: &str) -> bool {
    host.parse::<std::net::IpAddr>().is_ok()
}

pub fn validate_ca_pem(pem: &str) -> Result<(), FieldIssue> {
    validate_pem_common(pem, false)
}

pub fn validate_client_identity_pem(pem: &str) -> Result<(), FieldIssue> {
    validate_pem_common(pem, true)
}

fn validate_pem_common(pem: &str, require_key: bool) -> Result<(), FieldIssue> {
    let field = if require_key {
        "clientIdentityPem"
    } else {
        "caPem"
    };
    if pem.trim().is_empty() || pem.len() > MAX_CERT_PEM_BYTES {
        return Err(FieldIssue::new(
            field,
            "PEM must be non-empty and at most 64 KiB",
        ));
    }
    if !pem.contains("-----BEGIN CERTIFICATE-----") || !pem.contains("-----END CERTIFICATE-----") {
        return Err(FieldIssue::new(
            field,
            "PEM must contain a complete CERTIFICATE block",
        ));
    }
    if require_key
        && (!pem.contains("-----BEGIN PRIVATE KEY-----")
            || !pem.contains("-----END PRIVATE KEY-----"))
        && (!pem.contains("-----BEGIN RSA PRIVATE KEY-----")
            || !pem.contains("-----END RSA PRIVATE KEY-----"))
        && (!pem.contains("-----BEGIN EC PRIVATE KEY-----")
            || !pem.contains("-----END EC PRIVATE KEY-----"))
    {
        return Err(FieldIssue::new(
            field,
            "Client identity PEM must contain a complete PRIVATE KEY block",
        ));
    }
    Ok(())
}

pub fn cert_kind_valid(kind: &str) -> bool {
    matches!(kind, "ca" | "clientIdentity")
}
