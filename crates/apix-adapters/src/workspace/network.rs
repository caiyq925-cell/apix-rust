//! Workspace `network.yaml` persistence and request network override YAML mapping.

use super::*;
use apix_core::domain::{
    validate_network_settings, validate_request_network, CookieJarSettings, NetworkScope,
    NetworkSettings, ProxyMode, ProxySettings, RequestNetwork, RequestProxyMode, RetrySettings,
    TlsSettings,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum ProxyModeFile {
    None,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum RequestProxyModeFile {
    Inherit,
    Direct,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RetryFile {
    max_attempts: u32,
    backoff_ms: u64,
    max_backoff_ms: u64,
    jitter: bool,
    total_deadline_ms: Option<u64>,
    allow_non_idempotent: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct TlsFile {
    insecure_skip_verify: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ProxyFile {
    mode: ProxyModeFile,
    url: Option<String>,
    #[serde(default)]
    no_proxy: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CookieJarFile {
    enabled: bool,
    #[serde(default)]
    domains_allowlist: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct NetworkSettingsFile {
    follow_redirects: bool,
    max_redirects: u32,
    preserve_method_on_redirect: bool,
    preserve_authorization_on_cross_host: bool,
    remove_referer_on_redirect: bool,
    retry: RetryFile,
    tls: TlsFile,
    proxy: ProxyFile,
    cookie_jar: CookieJarFile,
}

impl NetworkSettingsFile {
    fn from_domain(settings: &NetworkSettings) -> Self {
        Self {
            follow_redirects: settings.follow_redirects,
            max_redirects: settings.max_redirects,
            preserve_method_on_redirect: settings.preserve_method_on_redirect,
            preserve_authorization_on_cross_host: settings.preserve_authorization_on_cross_host,
            remove_referer_on_redirect: settings.remove_referer_on_redirect,
            retry: RetryFile {
                max_attempts: settings.retry.max_attempts,
                backoff_ms: settings.retry.backoff_ms,
                max_backoff_ms: settings.retry.max_backoff_ms,
                jitter: settings.retry.jitter,
                total_deadline_ms: settings.retry.total_deadline_ms,
                allow_non_idempotent: settings.retry.allow_non_idempotent,
            },
            tls: TlsFile {
                insecure_skip_verify: settings.tls.insecure_skip_verify,
            },
            proxy: ProxyFile {
                mode: match settings.proxy.mode {
                    ProxyMode::None => ProxyModeFile::None,
                    ProxyMode::Custom => ProxyModeFile::Custom,
                },
                url: settings.proxy.url.clone(),
                no_proxy: settings.proxy.no_proxy.clone(),
            },
            cookie_jar: CookieJarFile {
                enabled: settings.cookie_jar.enabled,
                domains_allowlist: settings.cookie_jar.domains_allowlist.clone(),
            },
        }
    }

    fn into_domain(self) -> Result<NetworkSettings, AppError> {
        let settings = NetworkSettings {
            follow_redirects: self.follow_redirects,
            max_redirects: self.max_redirects,
            preserve_method_on_redirect: self.preserve_method_on_redirect,
            preserve_authorization_on_cross_host: self.preserve_authorization_on_cross_host,
            remove_referer_on_redirect: self.remove_referer_on_redirect,
            retry: RetrySettings {
                max_attempts: self.retry.max_attempts,
                backoff_ms: self.retry.backoff_ms,
                max_backoff_ms: self.retry.max_backoff_ms,
                jitter: self.retry.jitter,
                total_deadline_ms: self.retry.total_deadline_ms,
                allow_non_idempotent: self.retry.allow_non_idempotent,
            },
            tls: TlsSettings {
                insecure_skip_verify: self.tls.insecure_skip_verify,
            },
            proxy: ProxySettings {
                mode: match self.proxy.mode {
                    ProxyModeFile::None => ProxyMode::None,
                    ProxyModeFile::Custom => ProxyMode::Custom,
                },
                url: self.proxy.url,
                no_proxy: self.proxy.no_proxy,
            },
            cookie_jar: CookieJarSettings {
                enabled: self.cookie_jar.enabled,
                domains_allowlist: self.cookie_jar.domains_allowlist,
            },
        };
        if !validate_network_settings(&settings).is_empty() {
            return Err(AppError::storage(
                "Network settings file has invalid settings",
            ));
        }
        Ok(settings)
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct NetworkFile {
    format_version: u32,
    revision: String,
    settings: NetworkSettingsFile,
}

impl NetworkFile {
    fn into_scope(self) -> Result<NetworkScope, AppError> {
        self.into_scope_version(WORKSPACE_FORMAT_VERSION)
    }

    pub(super) fn into_scope_v2(self) -> Result<NetworkScope, AppError> {
        self.into_scope_version(apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2)
    }

    pub(super) fn from_scope_v2(scope: &NetworkScope) -> Result<Self, AppError> {
        let revision = scope
            .revision
            .clone()
            .filter(|value| is_safe_revision(value))
            .ok_or_else(|| AppError::storage("Network file has an invalid revision"))?;
        Ok(Self {
            format_version: apix_core::domain::limits::WORKSPACE_FORMAT_VERSION_V2,
            revision,
            settings: NetworkSettingsFile::from_domain(&scope.settings),
        })
    }

    fn into_scope_version(self, expected_version: u32) -> Result<NetworkScope, AppError> {
        if self.format_version != expected_version {
            return Err(AppError::storage(
                "Network file formatVersion is not supported",
            ));
        }
        if !is_safe_revision(&self.revision) {
            return Err(AppError::storage("Network file has an invalid revision"));
        }
        Ok(NetworkScope {
            settings: self.settings.into_domain()?,
            revision: Some(self.revision),
        })
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RequestNetworkFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    follow_redirects: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    max_redirects: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preserve_method_on_redirect: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preserve_authorization_on_cross_host: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    remove_referer_on_redirect: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    retry_max_attempts: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    retry_allow_non_idempotent: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    tls_insecure_skip_verify: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cookie_jar_disabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    proxy_mode: Option<RequestProxyModeFile>,
}

impl RequestNetworkFile {
    pub(super) fn from_domain(network: &RequestNetwork) -> Option<Self> {
        let file = Self {
            follow_redirects: network.follow_redirects,
            max_redirects: network.max_redirects,
            preserve_method_on_redirect: network.preserve_method_on_redirect,
            preserve_authorization_on_cross_host: network.preserve_authorization_on_cross_host,
            remove_referer_on_redirect: network.remove_referer_on_redirect,
            retry_max_attempts: network.retry_max_attempts,
            retry_allow_non_idempotent: network.retry_allow_non_idempotent,
            tls_insecure_skip_verify: network.tls_insecure_skip_verify,
            cookie_jar_disabled: network.cookie_jar_disabled,
            proxy_mode: network.proxy_mode.map(|mode| match mode {
                RequestProxyMode::Inherit => RequestProxyModeFile::Inherit,
                RequestProxyMode::Direct => RequestProxyModeFile::Direct,
            }),
        };
        if is_empty_request_network_file(&file) {
            return None;
        }
        Some(file)
    }

    pub(super) fn into_domain(self) -> Result<RequestNetwork, AppError> {
        let network = RequestNetwork {
            follow_redirects: self.follow_redirects,
            max_redirects: self.max_redirects,
            preserve_method_on_redirect: self.preserve_method_on_redirect,
            preserve_authorization_on_cross_host: self.preserve_authorization_on_cross_host,
            remove_referer_on_redirect: self.remove_referer_on_redirect,
            retry_max_attempts: self.retry_max_attempts,
            retry_allow_non_idempotent: self.retry_allow_non_idempotent,
            tls_insecure_skip_verify: self.tls_insecure_skip_verify,
            cookie_jar_disabled: self.cookie_jar_disabled,
            proxy_mode: self.proxy_mode.map(|mode| match mode {
                RequestProxyModeFile::Inherit => RequestProxyMode::Inherit,
                RequestProxyModeFile::Direct => RequestProxyMode::Direct,
            }),
        };
        if !validate_request_network(&network).is_empty() {
            return Err(AppError::storage(
                "Stored request has invalid network overrides",
            ));
        }
        Ok(network)
    }
}

fn is_empty_request_network_file(file: &RequestNetworkFile) -> bool {
    file.follow_redirects.is_none()
        && file.max_redirects.is_none()
        && file.preserve_method_on_redirect.is_none()
        && file.preserve_authorization_on_cross_host.is_none()
        && file.remove_referer_on_redirect.is_none()
        && file.retry_max_attempts.is_none()
        && file.retry_allow_non_idempotent.is_none()
        && file.tls_insecure_skip_verify.is_none()
        && file.cookie_jar_disabled.is_none()
        && file.proxy_mode.is_none()
}

pub(super) fn request_network_file_from_domain(
    network: Option<&RequestNetwork>,
) -> Option<RequestNetworkFile> {
    network.and_then(RequestNetworkFile::from_domain)
}

pub(super) fn request_network_from_file(
    file: Option<RequestNetworkFile>,
) -> Result<Option<RequestNetwork>, AppError> {
    file.map(RequestNetworkFile::into_domain)
        .transpose()
        .map(|value| value.and_then(RequestNetwork::normalized))
}

impl FileWorkspaceRepository {
    fn network_path(&self) -> PathBuf {
        self.root.join("network.yaml")
    }

    fn read_network_file(&self) -> Result<Option<NetworkScope>, AppError> {
        let path = self.network_path();
        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(AppError::storage("Failed to read network file")),
        };
        let file: NetworkFile = serde_yaml_ng::from_str(&raw)
            .map_err(|_| AppError::storage("Network file is not valid YAML"))?;
        file.into_scope().map(Some)
    }

    pub(super) async fn load_network_impl(&self) -> Result<NetworkScope, AppError> {
        Ok(self.read_network_file()?.unwrap_or_default())
    }

    pub(super) async fn update_network_impl(
        &self,
        settings: NetworkSettings,
        base_revision: Option<String>,
    ) -> Result<NetworkScope, AppError> {
        let issues = validate_network_settings(&settings);
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Network settings validation failed",
                issues,
            ));
        }
        let _guard = self.lock()?;
        self.prepare_workspace()?;
        let current = self.read_network_file()?;
        let current_revision = current.as_ref().and_then(|scope| scope.revision.as_deref());
        if base_revision.as_deref() != current_revision {
            return Err(AppError::network_conflict(current_revision));
        }
        let revision = self.ids.next_id("rev");
        let file = NetworkFile {
            format_version: WORKSPACE_FORMAT_VERSION,
            revision: revision.clone(),
            settings: NetworkSettingsFile::from_domain(&settings),
        };
        self.write_yaml_checked(&self.network_path(), &file)?;
        Ok(NetworkScope {
            settings,
            revision: Some(revision),
        })
    }
}

pub(super) fn parse_network_file_v2(raw: &str) -> Result<NetworkScope, AppError> {
    let file: NetworkFile = serde_yaml_ng::from_str(raw)
        .map_err(|_| AppError::storage("Network file is not valid YAML"))?;
    file.into_scope_v2()
}

pub(super) fn network_file_v2_yaml(scope: &NetworkScope) -> Result<String, AppError> {
    let file = NetworkFile::from_scope_v2(scope)?;
    serde_yaml_ng::to_string(&file)
        .map_err(|_| AppError::storage("Failed to serialize network file"))
}
