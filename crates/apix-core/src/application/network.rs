//! Network settings, session certificates and Cookie Jar use cases.

use super::*;
use crate::domain::{cert_kind_valid, validate_ca_pem, validate_client_identity_pem};
use crate::execution::ExecutionSnapshot;
use crate::ports::{TransportError, TransportNetwork, TransportRequest, TransportResponse};
use tokio::sync::watch;
use tokio::time::Instant;

impl Application {
    pub async fn network_load(&self) -> Result<NetworkLoad, AppError> {
        let scope = self.inner.deps.workspace.load_network().await?;
        let certificates = self.inner.network_session.lock().await.certificate_status();
        Ok(NetworkLoad {
            revision: scope.revision,
            settings: scope.settings,
            certificates,
        })
    }

    pub async fn network_update(
        &self,
        settings: NetworkSettings,
        base_revision: Option<String>,
    ) -> Result<NetworkLoad, AppError> {
        let issues = domain::validate_network_settings(&settings);
        if !issues.is_empty() {
            return Err(AppError::validation(
                "Network settings validation failed",
                issues,
            ));
        }
        let scope = self
            .inner
            .deps
            .workspace
            .update_network(settings, base_revision)
            .await?;
        let certificates = self.inner.network_session.lock().await.certificate_status();
        Ok(NetworkLoad {
            revision: scope.revision,
            settings: scope.settings,
            certificates,
        })
    }

    pub async fn network_certificate_set(
        &self,
        kind: &str,
        pem: &str,
    ) -> Result<NetworkCertificateStatus, AppError> {
        if !cert_kind_valid(kind) {
            return Err(AppError::validation(
                "Network certificate validation failed",
                vec![FieldIssue::new(
                    "kind",
                    "Certificate kind must be ca or clientIdentity",
                )],
            ));
        }
        let result = if kind == "ca" {
            validate_ca_pem(pem)
        } else {
            validate_client_identity_pem(pem)
        };
        if let Err(issue) = result {
            return Err(AppError::validation(
                "Network certificate validation failed",
                vec![issue],
            ));
        }
        let mut session = self.inner.network_session.lock().await;
        if kind == "ca" {
            session.ca_pem = Some(pem.to_owned());
        } else {
            session.client_identity_pem = Some(pem.to_owned());
        }
        Ok(session.certificate_status())
    }

    pub async fn network_certificate_clear(
        &self,
        kind: &str,
    ) -> Result<NetworkCertificateStatus, AppError> {
        if !cert_kind_valid(kind) {
            return Err(AppError::validation(
                "Network certificate validation failed",
                vec![FieldIssue::new(
                    "kind",
                    "Certificate kind must be ca or clientIdentity",
                )],
            ));
        }
        let mut session = self.inner.network_session.lock().await;
        if kind == "ca" {
            session.ca_pem = None;
        } else {
            session.client_identity_pem = None;
        }
        Ok(session.certificate_status())
    }

    pub async fn cookie_jar_list(&self) -> Result<Vec<domain::CookieView>, AppError> {
        let now = self.inner.deps.clock.now();
        let jar = self.inner.network_session.lock().await.cookie_jar.clone();
        let mut jar = jar
            .lock()
            .map_err(|_| AppError::storage("Cookie jar is unavailable"))?;
        jar.purge_expired(now);
        Ok(jar.views())
    }

    pub async fn cookie_jar_clear(
        &self,
        domain_filter: Option<String>,
    ) -> Result<Vec<domain::CookieView>, AppError> {
        let normalized = match domain_filter {
            None => None,
            Some(raw) => {
                let trimmed = raw
                    .trim()
                    .trim_start_matches('.')
                    .trim_end_matches('.')
                    .to_ascii_lowercase();
                if trimmed.is_empty() || trimmed.len() > 253 {
                    return Err(AppError::validation(
                        "Cookie jar validation failed",
                        vec![FieldIssue::new("domain", "Cookie domain filter is invalid")],
                    ));
                }
                Some(trimmed)
            }
        };
        let now = self.inner.deps.clock.now();
        let jar = self.inner.network_session.lock().await.cookie_jar.clone();
        let mut jar = jar
            .lock()
            .map_err(|_| AppError::storage("Cookie jar is unavailable"))?;
        jar.clear(normalized.as_deref());
        jar.purge_expired(now);
        Ok(jar.views())
    }
}

impl Application {
    pub(super) async fn execution_network_context(
        &self,
    ) -> Result<
        (
            NetworkSettings,
            Option<String>,
            Option<String>,
            Arc<std::sync::Mutex<CookieJar>>,
        ),
        AppError,
    > {
        let network_defaults = self.inner.deps.workspace.load_network().await?.settings;
        let session = self.inner.network_session.lock().await;
        Ok((
            network_defaults,
            session.ca_pem.clone(),
            session.client_identity_pem.clone(),
            session.cookie_jar.clone(),
        ))
    }

    pub(super) async fn acquire_response_with_retry(
        &self,
        snapshot: &ExecutionSnapshot,
        cancel_receiver: watch::Receiver<bool>,
        cookie_jar: Arc<std::sync::Mutex<CookieJar>>,
    ) -> AcquireOutcome {
        let start = Instant::now();
        let network = snapshot.network_settings().clone();
        let total_deadline_ms = network
            .retry
            .total_deadline_ms
            .unwrap_or_else(|| snapshot.timeout_ms());
        let overall_deadline = start + std::time::Duration::from_millis(total_deadline_ms);
        let method_retryable =
            is_idempotent_method(snapshot.method()) || network.retry.allow_non_idempotent;
        let max_attempts = if method_retryable {
            network.retry.max_attempts.max(1)
        } else {
            1
        };
        let mut attempt: u32 = 1;
        loop {
            let attempt_start = Instant::now();
            if attempt_start >= overall_deadline {
                let error = AppError::new(error_codes::TIMEOUT, "Request timed out", true);
                return AcquireOutcome::Finished(RunOutcome::failed(
                    elapsed_ms(start),
                    None,
                    0,
                    None,
                    false,
                    false,
                    error,
                ));
            }
            let attempt_deadline =
                std::cmp::min(overall_deadline, attempt_start + snapshot.timeout());
            let transport_request = TransportRequest {
                method: snapshot.method().to_owned(),
                url: snapshot.url().to_owned(),
                headers: snapshot
                    .headers()
                    .iter()
                    .map(|header| (header.key.clone(), header.value.clone()))
                    .collect(),
                body: snapshot.body().map(<[u8]>::to_vec),
                network: TransportNetwork {
                    settings: network.clone(),
                    ca_pem: snapshot.ca_pem().map(str::to_owned),
                    client_identity_pem: snapshot.client_identity_pem().map(str::to_owned),
                    cookie_jar: Some(cookie_jar.clone()),
                    now: self.inner.deps.clock.now(),
                },
            };
            let send = self.inner.deps.transport.send(transport_request);
            tokio::pin!(send);
            let attempt_result: Result<TransportResponse, TransportError> = tokio::select! {
                biased;
                _ = super::wait_cancel(cancel_receiver.clone()) => {
                    return AcquireOutcome::Finished(RunOutcome::cancelled(
                        elapsed_ms(start), None, 0, None, false, false,
                    ));
                }
                _ = tokio::time::sleep_until(attempt_deadline) => Err(TransportError::new(
                    error_codes::TIMEOUT,
                    "Request timed out",
                    true,
                )),
                result = &mut send => result,
            };
            match attempt_result {
                Ok(response) => {
                    if is_retryable_status(response.status) && attempt < max_attempts {
                        let now_unix = self
                            .inner
                            .deps
                            .clock
                            .now()
                            .unix_timestamp_seconds()
                            .parse::<i64>()
                            .unwrap_or(0);
                        let retry_after = retry_after_from_headers(
                            &response.headers,
                            now_unix,
                            network.retry.max_backoff_ms,
                        );
                        let delay = retry_after.unwrap_or_else(|| {
                            domain::compute_retry_delay_ms(
                                attempt,
                                network.retry.backoff_ms,
                                network.retry.max_backoff_ms,
                                network.retry.jitter,
                                jitter_percent(snapshot.execution_id().as_str(), attempt),
                            )
                        });
                        let retry_at = Instant::now() + std::time::Duration::from_millis(delay);
                        if retry_at < overall_deadline {
                            drop(response);
                            if let Some(outcome) = self
                                .wait_retry_delay(delay, &cancel_receiver, overall_deadline, start)
                                .await
                            {
                                return AcquireOutcome::Finished(outcome);
                            }
                            attempt += 1;
                            continue;
                        }
                    }
                    return AcquireOutcome::Response {
                        response,
                        deadline: attempt_deadline,
                    };
                }
                Err(error) => {
                    if attempt < max_attempts && is_retryable_transport_error(&error) {
                        let delay = domain::compute_retry_delay_ms(
                            attempt,
                            network.retry.backoff_ms,
                            network.retry.max_backoff_ms,
                            network.retry.jitter,
                            jitter_percent(snapshot.execution_id().as_str(), attempt),
                        );
                        let retry_at = Instant::now() + std::time::Duration::from_millis(delay);
                        if retry_at < overall_deadline {
                            if let Some(outcome) = self
                                .wait_retry_delay(delay, &cancel_receiver, overall_deadline, start)
                                .await
                            {
                                return AcquireOutcome::Finished(outcome);
                            }
                            attempt += 1;
                            continue;
                        }
                    }
                    let app_error = AppError::new(error.code, error.message, error.retryable);
                    return AcquireOutcome::Finished(RunOutcome::failed(
                        elapsed_ms(start),
                        None,
                        0,
                        None,
                        false,
                        false,
                        app_error,
                    ));
                }
            }
        }
    }

    async fn wait_retry_delay(
        &self,
        delay: u64,
        cancel_receiver: &watch::Receiver<bool>,
        overall_deadline: Instant,
        start: Instant,
    ) -> Option<RunOutcome> {
        if delay == 0 {
            return None;
        }
        tokio::select! {
            biased;
            _ = super::wait_cancel(cancel_receiver.clone()) => {
                Some(RunOutcome::cancelled(elapsed_ms(start), None, 0, None, false, false))
            }
            _ = tokio::time::sleep_until(overall_deadline) => {
                let error = AppError::new(error_codes::TIMEOUT, "Request timed out", true);
                Some(RunOutcome::failed(elapsed_ms(start), None, 0, None, false, false, error))
            }
            _ = tokio::time::sleep(std::time::Duration::from_millis(delay)) => None,
        }
    }
}

pub(super) enum AcquireOutcome {
    Response {
        response: TransportResponse,
        deadline: Instant,
    },
    Finished(RunOutcome),
}

pub(super) fn is_idempotent_method(method: &str) -> bool {
    matches!(method, "GET" | "HEAD" | "OPTIONS" | "PUT" | "DELETE")
}

pub(super) fn is_retryable_transport_error(error: &TransportError) -> bool {
    matches!(
        error.code.as_str(),
        error_codes::CONNECT_FAILED | error_codes::TIMEOUT | error_codes::TRANSPORT_ERROR
    )
}

pub(super) fn is_retryable_status(status: u16) -> bool {
    matches!(status, 429 | 502 | 503 | 504)
}

pub(super) fn jitter_percent(execution_id: &str, attempt: u32) -> i64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in execution_id.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash ^= u64::from(attempt);
    hash = hash.wrapping_mul(0x100000001b3);
    (hash % 41) as i64 - 20
}

pub(super) fn retry_after_from_headers(
    headers: &[(String, String)],
    now_unix: i64,
    max_backoff_ms: u64,
) -> Option<u64> {
    headers.iter().find_map(|(key, value)| {
        key.eq_ignore_ascii_case("retry-after")
            .then(|| domain::compute_retry_after_ms(value, now_unix, max_backoff_ms))
            .flatten()
    })
}
