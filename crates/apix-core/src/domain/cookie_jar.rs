//! In-memory, per-workspace Cookie Jar. Values are never persisted or returned by views.

use super::network::parse_http_date_unix;
use super::network_rules::{host_matches_any, is_ip_host, normalize_host};
use super::Timestamp;

pub const MAX_COOKIES: usize = 300;
pub const MAX_COOKIE_BYTES: usize = 4096;
pub const MAX_TOTAL_COOKIE_BYTES: usize = 64 * 1024;
pub const COOKIE_VALUE_MASK: &str = "••••";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: Option<String>,
    pub host_only: bool,
    pub expires_at: Option<Timestamp>,
}

impl Cookie {
    fn serialized_len(&self) -> usize {
        self.name.len()
            + self.value.len()
            + self.domain.len()
            + self.path.len()
            + 64
            + self.same_site.as_ref().map_or(0, String::len)
    }

    fn is_expired(&self, now: Timestamp) -> bool {
        self.expires_at
            .is_some_and(|expires| expires.to_rfc3339() <= now.to_rfc3339())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CookieView {
    pub domain: String,
    pub path: String,
    pub name: String,
    pub value_masked: String,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: Option<String>,
    pub host_only: bool,
    pub expires_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Default)]
pub struct CookieJar {
    cookies: Vec<Cookie>,
}

impl CookieJar {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn len(&self) -> usize {
        self.cookies.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cookies.is_empty()
    }

    pub fn purge_expired(&mut self, now: Timestamp) -> usize {
        let before = self.cookies.len();
        self.cookies.retain(|cookie| !cookie.is_expired(now));
        before - self.cookies.len()
    }

    pub fn clear(&mut self, domain: Option<&str>) {
        match domain {
            None => self.cookies.clear(),
            Some(raw) => {
                let target = normalize_host(raw);
                self.cookies
                    .retain(|cookie| normalize_host(&cookie.domain) != target);
            }
        }
    }

    pub fn views(&self) -> Vec<CookieView> {
        self.cookies
            .iter()
            .map(|cookie| CookieView {
                domain: cookie.domain.clone(),
                path: cookie.path.clone(),
                name: cookie.name.clone(),
                value_masked: COOKIE_VALUE_MASK.to_owned(),
                secure: cookie.secure,
                http_only: cookie.http_only,
                same_site: cookie.same_site.clone(),
                host_only: cookie.host_only,
                expires_at: cookie.expires_at,
            })
            .collect()
    }

    /// Parses and stores one `Set-Cookie` header. Returns true when a cookie was stored/updated.
    pub fn process_set_cookie(
        &mut self,
        request_url: &str,
        header: &str,
        allowlist: &[String],
        now: Timestamp,
    ) -> bool {
        let Ok(url) = url::Url::parse(request_url) else {
            return false;
        };
        if !matches!(url.scheme(), "http" | "https") {
            return false;
        }
        let Some(raw_host) = url.host_str() else {
            return false;
        };
        let host = normalize_host(raw_host);
        if !host_matches_any(&host, allowlist) {
            return false;
        }
        let mut segments = header.split(';');
        let Some(pair) = segments.next() else {
            return false;
        };
        let Some((name, value)) = pair.split_once('=') else {
            return false;
        };
        let name = name.trim();
        let value = value.trim();
        if !is_valid_cookie_name(name) || !is_valid_cookie_value(value) {
            return false;
        }
        let mut domain_attr: Option<String> = None;
        let mut path_attr: Option<String> = None;
        let mut max_age: Option<i64> = None;
        let mut expires_unix: Option<i64> = None;
        let mut secure = false;
        let mut http_only = false;
        let mut same_site: Option<String> = None;
        for segment in segments {
            let segment = segment.trim();
            if segment.is_empty() {
                continue;
            }
            let (key, val) = segment
                .split_once('=')
                .map_or((segment, ""), |(key, val)| (key.trim(), val.trim()));
            match key.to_ascii_lowercase().as_str() {
                "domain" if !val.is_empty() => {
                    domain_attr = Some(val.trim_start_matches('.').to_ascii_lowercase());
                }
                "path" if val.starts_with('/') => path_attr = Some(val.to_owned()),
                "max-age" => max_age = val.parse::<i64>().ok(),
                "expires" => expires_unix = parse_http_date_unix(val),
                "secure" => secure = true,
                "httponly" => http_only = true,
                "samesite" => {
                    same_site = match val.to_ascii_lowercase().as_str() {
                        "strict" => Some("Strict".to_owned()),
                        "lax" => Some("Lax".to_owned()),
                        "none" => Some("None".to_owned()),
                        _ => None,
                    };
                }
                _ => {}
            }
        }
        let now_unix = parse_timestamp_unix(now);
        let expired_by_max_age = max_age.is_some_and(|age| age <= 0);
        let expires_ts = match (max_age, expires_unix) {
            (Some(age), _) if age > 0 => now_unix.checked_add(age).and_then(unix_to_timestamp),
            (Some(_), _) => None,
            (None, Some(unix)) => unix_to_timestamp(unix),
            (None, None) => None,
        };
        let expired = expired_by_max_age
            || expires_ts.is_some_and(|expires| expires.to_rfc3339() <= now.to_rfc3339());
        let (domain, host_only) = match domain_attr {
            None => (host.clone(), true),
            Some(candidate) => {
                if !is_valid_domain_attribute(&host, &candidate) {
                    return false;
                }
                (candidate, false)
            }
        };
        let path = path_attr.unwrap_or_else(|| default_cookie_path(url.path()));
        if expired {
            self.remove_matching(name, &domain, &path);
            return false;
        }
        let cookie = Cookie {
            name: name.to_owned(),
            value: value.to_owned(),
            domain,
            path,
            secure,
            http_only,
            same_site,
            host_only,
            expires_at: expires_ts,
        };
        if cookie.serialized_len() > MAX_COOKIE_BYTES {
            return false;
        }
        self.remove_matching(&cookie.name, &cookie.domain, &cookie.path);
        self.cookies.push(cookie);
        self.evict_to_limits();
        true
    }

    fn remove_matching(&mut self, name: &str, domain: &str, path: &str) {
        self.cookies.retain(|cookie| {
            !(cookie.name == name
                && cookie.domain.eq_ignore_ascii_case(domain)
                && cookie.path == path)
        });
    }

    fn evict_to_limits(&mut self) {
        while self.cookies.len() > MAX_COOKIES {
            self.cookies.remove(0);
        }
        while self.total_bytes() > MAX_TOTAL_COOKIE_BYTES && !self.cookies.is_empty() {
            self.cookies.remove(0);
        }
    }

    fn total_bytes(&self) -> usize {
        self.cookies.iter().map(Cookie::serialized_len).sum()
    }

    /// Builds the automatic `Cookie` header for a target URL. Empty when no cookie applies.
    pub fn cookie_header_for(
        &self,
        request_url: &str,
        allowlist: &[String],
        now: Timestamp,
    ) -> Option<String> {
        let url = url::Url::parse(request_url).ok()?;
        if !matches!(url.scheme(), "http" | "https") {
            return None;
        }
        let host = normalize_host(url.host_str()?);
        if !host_matches_any(&host, allowlist) {
            return None;
        }
        let request_path = url.path();
        let is_https = url.scheme() == "https";
        let mut matches: Vec<&Cookie> = self
            .cookies
            .iter()
            .filter(|cookie| {
                !cookie.is_expired(now)
                    && (!cookie.secure || is_https)
                    && (if cookie.host_only {
                        host == cookie.domain
                    } else {
                        domain_matches(&host, &cookie.domain)
                    })
                    && path_matches(request_path, &cookie.path)
            })
            .collect();
        if matches.is_empty() {
            return None;
        }
        matches.sort_by_key(|cookie| std::cmp::Reverse(cookie.path.len()));
        let value = matches
            .iter()
            .map(|cookie| format!("{}={}", cookie.name, cookie.value))
            .collect::<Vec<_>>()
            .join("; ");
        Some(value)
    }
}

pub fn parse_timestamp_unix(timestamp: Timestamp) -> i64 {
    timestamp
        .unix_timestamp_seconds()
        .parse::<i64>()
        .unwrap_or(0)
}

fn unix_to_timestamp(unix: i64) -> Option<Timestamp> {
    time::OffsetDateTime::from_unix_timestamp(unix)
        .ok()
        .map(Timestamp::from_utc)
}

fn is_valid_cookie_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 256
        && !name
            .bytes()
            .any(|byte| byte <= 0x20 || byte == b';' || byte == b'=' || byte == 0x7f)
}

fn is_valid_cookie_value(value: &str) -> bool {
    value.len() <= 2048
        && !value
            .bytes()
            .any(|byte| byte == b'\r' || byte == b'\n' || byte == 0 || byte == b';')
}

fn is_valid_domain_attribute(host: &str, domain: &str) -> bool {
    if domain.is_empty() || domain.len() > 253 || !domain.contains('.') {
        return false;
    }
    if is_ip_host(domain) {
        return host == domain;
    }
    if !domain.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
    }) {
        return false;
    }
    !is_ip_host(host) && domain_matches(host, domain)
}

/// RFC 6265 domain matching (non-IP host) or exact IP match.
pub fn domain_matches(host: &str, domain: &str) -> bool {
    let host = normalize_host(host);
    let domain = normalize_host(domain);
    if host == domain {
        return true;
    }
    if is_ip_host(&host) || is_ip_host(&domain) {
        return false;
    }
    host.len() > domain.len() + 1 && host.ends_with(&format!(".{domain}")) && !host.starts_with('.')
}

pub fn path_matches(request_path: &str, cookie_path: &str) -> bool {
    if cookie_path == "/" {
        return true;
    }
    if request_path == cookie_path {
        return true;
    }
    if let Some(rest) = request_path.strip_prefix(cookie_path) {
        return rest.starts_with('/') || cookie_path.ends_with('/');
    }
    false
}

pub fn default_cookie_path(request_path: &str) -> String {
    if !request_path.starts_with('/') {
        return "/".to_owned();
    }
    match request_path.rfind('/') {
        Some(0) | None => "/".to_owned(),
        Some(index) => request_path[..index].to_owned(),
    }
}
