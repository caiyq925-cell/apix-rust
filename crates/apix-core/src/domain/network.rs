//! Workspace network defaults, request-level network overrides and validation.
//! Certificates and cookies never belong to these persisted settings.

pub const MAX_REDIRECTS_LIMIT: u32 = 20;
pub const MIN_RETRY_ATTEMPTS: u32 = 1;
pub const MAX_RETRY_ATTEMPTS: u32 = 10;
pub const MAX_BACKOFF_MS: u64 = 60_000;
pub const MAX_RETRY_BACKOFF_MS: u64 = 300_000;
pub const MAX_TOTAL_DEADLINE_MS: u64 = 300_000;
pub const MAX_PROXY_URL_BYTES: usize = 2048;
pub const MAX_NETWORK_LIST_ITEMS: usize = 100;
pub const MAX_CERT_PEM_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetrySettings {
    pub max_attempts: u32,
    pub backoff_ms: u64,
    pub max_backoff_ms: u64,
    pub jitter: bool,
    pub total_deadline_ms: Option<u64>,
    pub allow_non_idempotent: bool,
}

impl Default for RetrySettings {
    fn default() -> Self {
        Self {
            max_attempts: 1,
            backoff_ms: 500,
            max_backoff_ms: 30_000,
            jitter: true,
            total_deadline_ms: None,
            allow_non_idempotent: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TlsSettings {
    pub insecure_skip_verify: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProxyMode {
    #[default]
    None,
    Custom,
}

impl ProxyMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Custom => "custom",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ProxySettings {
    pub mode: ProxyMode,
    pub url: Option<String>,
    pub no_proxy: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CookieJarSettings {
    pub enabled: bool,
    pub domains_allowlist: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkSettings {
    pub follow_redirects: bool,
    pub max_redirects: u32,
    pub preserve_method_on_redirect: bool,
    pub preserve_authorization_on_cross_host: bool,
    pub remove_referer_on_redirect: bool,
    pub retry: RetrySettings,
    pub tls: TlsSettings,
    pub proxy: ProxySettings,
    pub cookie_jar: CookieJarSettings,
}

impl Default for NetworkSettings {
    fn default() -> Self {
        Self {
            follow_redirects: true,
            max_redirects: 5,
            preserve_method_on_redirect: false,
            preserve_authorization_on_cross_host: false,
            remove_referer_on_redirect: true,
            retry: RetrySettings::default(),
            tls: TlsSettings::default(),
            proxy: ProxySettings::default(),
            cookie_jar: CookieJarSettings {
                enabled: true,
                domains_allowlist: Vec::new(),
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RequestProxyMode {
    #[default]
    Inherit,
    Direct,
}

impl RequestProxyMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Inherit => "inherit",
            Self::Direct => "direct",
        }
    }
}

/// Sparse per-request override. `None` means inherit the workspace default.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RequestNetwork {
    pub follow_redirects: Option<bool>,
    pub max_redirects: Option<u32>,
    pub preserve_method_on_redirect: Option<bool>,
    pub preserve_authorization_on_cross_host: Option<bool>,
    pub remove_referer_on_redirect: Option<bool>,
    pub retry_max_attempts: Option<u32>,
    pub retry_allow_non_idempotent: Option<bool>,
    pub tls_insecure_skip_verify: Option<bool>,
    pub cookie_jar_disabled: Option<bool>,
    pub proxy_mode: Option<RequestProxyMode>,
}

impl RequestNetwork {
    pub fn is_empty(&self) -> bool {
        self.follow_redirects.is_none()
            && self.max_redirects.is_none()
            && self.preserve_method_on_redirect.is_none()
            && self.preserve_authorization_on_cross_host.is_none()
            && self.remove_referer_on_redirect.is_none()
            && self.retry_max_attempts.is_none()
            && self.retry_allow_non_idempotent.is_none()
            && self.tls_insecure_skip_verify.is_none()
            && self.cookie_jar_disabled.is_none()
            && self.proxy_mode.is_none()
    }

    pub fn normalized(self) -> Option<Self> {
        (!self.is_empty()).then_some(self)
    }
}

/// Applies sparse request overrides; explicit `false` / `0` values are preserved.
pub fn apply_request_network(
    defaults: &NetworkSettings,
    overrides: Option<&RequestNetwork>,
) -> NetworkSettings {
    let mut effective = defaults.clone();
    let Some(overrides) = overrides else {
        return effective;
    };
    if let Some(value) = overrides.follow_redirects {
        effective.follow_redirects = value;
    }
    if let Some(value) = overrides.max_redirects {
        effective.max_redirects = value;
    }
    if let Some(value) = overrides.preserve_method_on_redirect {
        effective.preserve_method_on_redirect = value;
    }
    if let Some(value) = overrides.preserve_authorization_on_cross_host {
        effective.preserve_authorization_on_cross_host = value;
    }
    if let Some(value) = overrides.remove_referer_on_redirect {
        effective.remove_referer_on_redirect = value;
    }
    if let Some(value) = overrides.retry_max_attempts {
        effective.retry.max_attempts = value;
    }
    if let Some(value) = overrides.retry_allow_non_idempotent {
        effective.retry.allow_non_idempotent = value;
    }
    if let Some(value) = overrides.tls_insecure_skip_verify {
        effective.tls.insecure_skip_verify = value;
    }
    if let Some(disabled) = overrides.cookie_jar_disabled {
        effective.cookie_jar.enabled = !disabled;
    }
    if overrides.proxy_mode == Some(RequestProxyMode::Direct) {
        effective.proxy.mode = ProxyMode::None;
        effective.proxy.url = None;
    }
    effective
}

/// Parses IMF-fixdate / RFC 1123 HTTP dates into Unix epoch seconds.
pub fn parse_http_date_unix(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    let core = trimmed
        .split_once(',')
        .map_or(trimmed, |(_, rest)| rest.trim());
    let mut parts = core.split_whitespace();
    let day: u8 = parts.next()?.parse().ok()?;
    let month = match parts.next()?.to_ascii_lowercase().as_str() {
        "jan" => time::Month::January,
        "feb" => time::Month::February,
        "mar" => time::Month::March,
        "apr" => time::Month::April,
        "may" => time::Month::May,
        "jun" => time::Month::June,
        "jul" => time::Month::July,
        "aug" => time::Month::August,
        "sep" => time::Month::September,
        "oct" => time::Month::October,
        "nov" => time::Month::November,
        "dec" => time::Month::December,
        _ => return None,
    };
    let year: i32 = parts.next()?.parse().ok()?;
    let mut clock = parts.next()?.split(':');
    let hour: u8 = clock.next()?.parse().ok()?;
    let minute: u8 = clock.next()?.parse().ok()?;
    let second: u8 = clock.next()?.parse().ok()?;
    let date = time::Date::from_calendar_date(year, month, day).ok()?;
    let clock = time::Time::from_hms(hour, minute, second).ok()?;
    Some(
        time::PrimitiveDateTime::new(date, clock)
            .assume_utc()
            .unix_timestamp(),
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetworkScope {
    pub settings: NetworkSettings,
    pub revision: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NetworkCertificateStatus {
    pub ca_configured: bool,
    pub client_identity_configured: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkLoad {
    pub revision: Option<String>,
    pub settings: NetworkSettings,
    pub certificates: NetworkCertificateStatus,
}

/// Exponential backoff with optional deterministic ±20% jitter percentage (-20..=20).
pub fn compute_retry_delay_ms(
    attempt: u32,
    backoff_ms: u64,
    max_backoff_ms: u64,
    jitter: bool,
    jitter_percent: i64,
) -> u64 {
    let exponent = attempt.saturating_sub(1).min(30);
    let base = backoff_ms.saturating_mul(1_u64 << exponent);
    let capped = base.min(max_backoff_ms);
    if !jitter {
        return capped;
    }
    let percent = jitter_percent.clamp(-20, 20);
    capped
        .saturating_mul((100 + percent) as u64)
        .checked_div(100)
        .unwrap_or(capped)
}

/// Parses `Retry-After` (delta seconds or HTTP-date), capped by `max_backoff_ms`.
pub fn compute_retry_after_ms(raw: &str, now_unix: i64, max_backoff_ms: u64) -> Option<u64> {
    let value = raw.trim();
    if value.is_empty() {
        return None;
    }
    if let Ok(seconds) = value.parse::<u64>() {
        return Some(seconds.saturating_mul(1000).min(max_backoff_ms));
    }
    let target = parse_http_date_unix(value)?;
    let delta_ms = target.saturating_sub(now_unix).max(0).saturating_mul(1000);
    Some((delta_ms as u64).min(max_backoff_ms))
}
