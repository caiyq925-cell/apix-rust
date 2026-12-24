//! Network settings, certificate and Cookie Jar contract DTOs.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{DecimalU64, UtcTimestamp};
use crate::domain;

pub const NETWORK_LOAD_COMMAND: &str = "network_load";
pub const NETWORK_UPDATE_COMMAND: &str = "network_update";
pub const NETWORK_CERTIFICATE_SET_COMMAND: &str = "network_certificate_set";
pub const NETWORK_CERTIFICATE_CLEAR_COMMAND: &str = "network_certificate_clear";
pub const COOKIE_JAR_LIST_COMMAND: &str = "cookie_jar_list";
pub const COOKIE_JAR_CLEAR_COMMAND: &str = "cookie_jar_clear";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum NetworkProxyMode {
    None,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum RequestNetworkProxyMode {
    Inherit,
    Direct,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NetworkRetrySettings {
    pub max_attempts: u32,
    pub backoff_ms: DecimalU64,
    pub max_backoff_ms: DecimalU64,
    pub jitter: bool,
    pub total_deadline_ms: Option<DecimalU64>,
    pub allow_non_idempotent: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NetworkTlsSettings {
    pub insecure_skip_verify: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NetworkProxySettings {
    pub mode: NetworkProxyMode,
    pub url: Option<String>,
    pub no_proxy: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NetworkCookieJarSettings {
    pub enabled: bool,
    pub domains_allowlist: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NetworkSettings {
    pub follow_redirects: bool,
    pub max_redirects: u32,
    pub preserve_method_on_redirect: bool,
    pub preserve_authorization_on_cross_host: bool,
    pub remove_referer_on_redirect: bool,
    pub retry: NetworkRetrySettings,
    pub tls: NetworkTlsSettings,
    pub proxy: NetworkProxySettings,
    pub cookie_jar: NetworkCookieJarSettings,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS, Default)]
#[serde(rename_all = "camelCase")]
pub struct RequestNetwork {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub follow_redirects: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub max_redirects: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub preserve_method_on_redirect: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub preserve_authorization_on_cross_host: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub remove_referer_on_redirect: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub retry_max_attempts: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub retry_allow_non_idempotent: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tls_insecure_skip_verify: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub cookie_jar_disabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub proxy_mode: Option<RequestNetworkProxyMode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NetworkCertificateStatus {
    pub ca_configured: bool,
    pub client_identity_configured: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NetworkLoadResponse {
    pub revision: Option<String>,
    pub settings: NetworkSettings,
    pub certificates: NetworkCertificateStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NetworkUpdateParams {
    pub settings: NetworkSettings,
    pub base_revision: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum NetworkCertificateKind {
    Ca,
    ClientIdentity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NetworkCertificateSetParams {
    pub kind: NetworkCertificateKind,
    pub pem: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct NetworkCertificateKindParams {
    pub kind: NetworkCertificateKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CookieView {
    pub domain: String,
    pub path: String,
    pub name: String,
    pub value_masked: String,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: Option<String>,
    pub host_only: bool,
    pub expires_at: Option<UtcTimestamp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CookieJarListResponse {
    pub cookies: Vec<CookieView>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct CookieJarClearParams {
    pub domain: Option<String>,
}

impl From<NetworkProxyMode> for domain::ProxyMode {
    fn from(value: NetworkProxyMode) -> Self {
        match value {
            NetworkProxyMode::None => Self::None,
            NetworkProxyMode::Custom => Self::Custom,
        }
    }
}

impl From<domain::ProxyMode> for NetworkProxyMode {
    fn from(value: domain::ProxyMode) -> Self {
        match value {
            domain::ProxyMode::None => Self::None,
            domain::ProxyMode::Custom => Self::Custom,
        }
    }
}

impl From<RequestNetworkProxyMode> for domain::RequestProxyMode {
    fn from(value: RequestNetworkProxyMode) -> Self {
        match value {
            RequestNetworkProxyMode::Inherit => Self::Inherit,
            RequestNetworkProxyMode::Direct => Self::Direct,
        }
    }
}

impl From<domain::RequestProxyMode> for RequestNetworkProxyMode {
    fn from(value: domain::RequestProxyMode) -> Self {
        match value {
            domain::RequestProxyMode::Inherit => Self::Inherit,
            domain::RequestProxyMode::Direct => Self::Direct,
        }
    }
}

impl From<NetworkSettings> for domain::NetworkSettings {
    fn from(value: NetworkSettings) -> Self {
        Self {
            follow_redirects: value.follow_redirects,
            max_redirects: value.max_redirects,
            preserve_method_on_redirect: value.preserve_method_on_redirect,
            preserve_authorization_on_cross_host: value.preserve_authorization_on_cross_host,
            remove_referer_on_redirect: value.remove_referer_on_redirect,
            retry: domain::RetrySettings {
                max_attempts: value.retry.max_attempts,
                backoff_ms: value.retry.backoff_ms.get(),
                max_backoff_ms: value.retry.max_backoff_ms.get(),
                jitter: value.retry.jitter,
                total_deadline_ms: value.retry.total_deadline_ms.map(DecimalU64::get),
                allow_non_idempotent: value.retry.allow_non_idempotent,
            },
            tls: domain::TlsSettings {
                insecure_skip_verify: value.tls.insecure_skip_verify,
            },
            proxy: domain::ProxySettings {
                mode: value.proxy.mode.into(),
                url: value.proxy.url,
                no_proxy: value.proxy.no_proxy,
            },
            cookie_jar: domain::CookieJarSettings {
                enabled: value.cookie_jar.enabled,
                domains_allowlist: value.cookie_jar.domains_allowlist,
            },
        }
    }
}

impl From<domain::NetworkSettings> for NetworkSettings {
    fn from(value: domain::NetworkSettings) -> Self {
        Self {
            follow_redirects: value.follow_redirects,
            max_redirects: value.max_redirects,
            preserve_method_on_redirect: value.preserve_method_on_redirect,
            preserve_authorization_on_cross_host: value.preserve_authorization_on_cross_host,
            remove_referer_on_redirect: value.remove_referer_on_redirect,
            retry: NetworkRetrySettings {
                max_attempts: value.retry.max_attempts,
                backoff_ms: DecimalU64(value.retry.backoff_ms),
                max_backoff_ms: DecimalU64(value.retry.max_backoff_ms),
                jitter: value.retry.jitter,
                total_deadline_ms: value.retry.total_deadline_ms.map(DecimalU64),
                allow_non_idempotent: value.retry.allow_non_idempotent,
            },
            tls: NetworkTlsSettings {
                insecure_skip_verify: value.tls.insecure_skip_verify,
            },
            proxy: NetworkProxySettings {
                mode: value.proxy.mode.into(),
                url: value.proxy.url,
                no_proxy: value.proxy.no_proxy,
            },
            cookie_jar: NetworkCookieJarSettings {
                enabled: value.cookie_jar.enabled,
                domains_allowlist: value.cookie_jar.domains_allowlist,
            },
        }
    }
}

impl From<RequestNetwork> for domain::RequestNetwork {
    fn from(value: RequestNetwork) -> Self {
        Self {
            follow_redirects: value.follow_redirects,
            max_redirects: value.max_redirects,
            preserve_method_on_redirect: value.preserve_method_on_redirect,
            preserve_authorization_on_cross_host: value.preserve_authorization_on_cross_host,
            remove_referer_on_redirect: value.remove_referer_on_redirect,
            retry_max_attempts: value.retry_max_attempts,
            retry_allow_non_idempotent: value.retry_allow_non_idempotent,
            tls_insecure_skip_verify: value.tls_insecure_skip_verify,
            cookie_jar_disabled: value.cookie_jar_disabled,
            proxy_mode: value.proxy_mode.map(Into::into),
        }
    }
}

impl From<domain::RequestNetwork> for RequestNetwork {
    fn from(value: domain::RequestNetwork) -> Self {
        Self {
            follow_redirects: value.follow_redirects,
            max_redirects: value.max_redirects,
            preserve_method_on_redirect: value.preserve_method_on_redirect,
            preserve_authorization_on_cross_host: value.preserve_authorization_on_cross_host,
            remove_referer_on_redirect: value.remove_referer_on_redirect,
            retry_max_attempts: value.retry_max_attempts,
            retry_allow_non_idempotent: value.retry_allow_non_idempotent,
            tls_insecure_skip_verify: value.tls_insecure_skip_verify,
            cookie_jar_disabled: value.cookie_jar_disabled,
            proxy_mode: value.proxy_mode.map(Into::into),
        }
    }
}

impl From<domain::CookieView> for CookieView {
    fn from(value: domain::CookieView) -> Self {
        Self {
            domain: value.domain,
            path: value.path,
            name: value.name,
            value_masked: value.value_masked,
            secure: value.secure,
            http_only: value.http_only,
            same_site: value.same_site,
            host_only: value.host_only,
            expires_at: value.expires_at.map(UtcTimestamp::from),
        }
    }
}

impl From<domain::NetworkCertificateStatus> for NetworkCertificateStatus {
    fn from(value: domain::NetworkCertificateStatus) -> Self {
        Self {
            ca_configured: value.ca_configured,
            client_identity_configured: value.client_identity_configured,
        }
    }
}

impl From<domain::NetworkLoad> for NetworkLoadResponse {
    fn from(value: domain::NetworkLoad) -> Self {
        Self {
            revision: value.revision,
            settings: value.settings.into(),
            certificates: value.certificates.into(),
        }
    }
}
