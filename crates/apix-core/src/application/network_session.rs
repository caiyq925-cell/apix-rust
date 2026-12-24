//! Per-workspace in-memory network session (certificates and Cookie Jar).

use super::*;

pub(super) struct NetworkSession {
    pub(super) workspace_id: Option<String>,
    pub(super) ca_pem: Option<String>,
    pub(super) client_identity_pem: Option<String>,
    pub(super) cookie_jar: Arc<std::sync::Mutex<CookieJar>>,
}

impl Default for NetworkSession {
    fn default() -> Self {
        Self {
            workspace_id: None,
            ca_pem: None,
            client_identity_pem: None,
            cookie_jar: Arc::new(std::sync::Mutex::new(CookieJar::new())),
        }
    }
}

impl NetworkSession {
    pub(super) fn certificate_status(&self) -> NetworkCertificateStatus {
        NetworkCertificateStatus {
            ca_configured: self.ca_pem.is_some(),
            client_identity_configured: self.client_identity_pem.is_some(),
        }
    }

    pub(super) fn clear_scoped_state(&mut self) {
        self.ca_pem = None;
        self.client_identity_pem = None;
        if let Ok(mut jar) = self.cookie_jar.lock() {
            jar.clear(None);
        }
    }
}
