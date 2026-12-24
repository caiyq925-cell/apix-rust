import type { NetworkSettings } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { NetworkProxyCookieFields } from './NetworkProxyCookieFields';

interface Props {
  t: (key: MessageKey) => string;
  settings: NetworkSettings;
  disabled: boolean;
  onChange: (updater: (current: NetworkSettings) => NetworkSettings) => void;
}

function intValue(raw: string, fallback: number): number {
  if (raw.trim() === '') return 0;
  if (!/^\d+$/.test(raw.trim())) return fallback;
  return Number(raw);
}

export function NetworkSettingsFields({ t, settings, disabled, onChange }: Props) {
  return (
    <div className="network-fields">
      <section className="network-section">
        <h3 className="network-section-title">{t('networkRedirectsSection')}</h3>
        <label className="network-check-field">
          <input
            type="checkbox"
            aria-label={t('networkFollowRedirects')}
            checked={settings.followRedirects}
            disabled={disabled}
            onChange={(event) =>
              onChange((current) => ({ ...current, followRedirects: event.target.checked }))
            }
          />
          <span>{t('networkFollowRedirects')}</span>
        </label>
        <label className="network-field">
          <span>{t('networkMaxRedirects')}</span>
          <input
            type="text"
            inputMode="numeric"
            aria-label={t('networkMaxRedirects')}
            value={String(settings.maxRedirects)}
            disabled={disabled}
            onChange={(event) =>
              onChange((current) => ({
                ...current,
                maxRedirects: intValue(event.target.value, current.maxRedirects),
              }))
            }
          />
        </label>
        <label className="network-check-field">
          <input
            type="checkbox"
            aria-label={t('networkPreserveMethodOnRedirect')}
            checked={settings.preserveMethodOnRedirect}
            disabled={disabled}
            onChange={(event) =>
              onChange((current) => ({
                ...current,
                preserveMethodOnRedirect: event.target.checked,
              }))
            }
          />
          <span>{t('networkPreserveMethodOnRedirect')}</span>
        </label>
        <label className="network-check-field">
          <input
            type="checkbox"
            aria-label={t('networkPreserveAuthorizationOnCrossHost')}
            checked={settings.preserveAuthorizationOnCrossHost}
            disabled={disabled}
            onChange={(event) =>
              onChange((current) => ({
                ...current,
                preserveAuthorizationOnCrossHost: event.target.checked,
              }))
            }
          />
          <span>{t('networkPreserveAuthorizationOnCrossHost')}</span>
        </label>
        <label className="network-check-field">
          <input
            type="checkbox"
            aria-label={t('networkRemoveRefererOnRedirect')}
            checked={settings.removeRefererOnRedirect}
            disabled={disabled}
            onChange={(event) =>
              onChange((current) => ({ ...current, removeRefererOnRedirect: event.target.checked }))
            }
          />
          <span>{t('networkRemoveRefererOnRedirect')}</span>
        </label>
      </section>

      <section className="network-section">
        <h3 className="network-section-title">{t('networkRetrySection')}</h3>
        <div className="network-grid">
          <label className="network-field">
            <span>{t('networkRetryMaxAttempts')}</span>
            <input
              type="text"
              inputMode="numeric"
              aria-label={t('networkRetryMaxAttempts')}
              value={String(settings.retry.maxAttempts)}
              disabled={disabled}
              onChange={(event) =>
                onChange((current) => ({
                  ...current,
                  retry: {
                    ...current.retry,
                    maxAttempts: intValue(event.target.value, current.retry.maxAttempts),
                  },
                }))
              }
            />
          </label>
          <label className="network-field">
            <span>{t('networkRetryBackoffMs')}</span>
            <input
              type="text"
              inputMode="numeric"
              aria-label={t('networkRetryBackoffMs')}
              value={settings.retry.backoffMs}
              disabled={disabled}
              onChange={(event) =>
                onChange((current) => ({
                  ...current,
                  retry: { ...current.retry, backoffMs: event.target.value.trim() },
                }))
              }
            />
          </label>
          <label className="network-field">
            <span>{t('networkRetryMaxBackoffMs')}</span>
            <input
              type="text"
              inputMode="numeric"
              aria-label={t('networkRetryMaxBackoffMs')}
              value={settings.retry.maxBackoffMs}
              disabled={disabled}
              onChange={(event) =>
                onChange((current) => ({
                  ...current,
                  retry: { ...current.retry, maxBackoffMs: event.target.value.trim() },
                }))
              }
            />
          </label>
          <label className="network-field">
            <span>{t('networkRetryTotalDeadlineMs')}</span>
            <input
              type="text"
              inputMode="numeric"
              aria-label={t('networkRetryTotalDeadlineMs')}
              placeholder={t('networkRetryTotalDeadlineHint')}
              value={settings.retry.totalDeadlineMs ?? ''}
              disabled={disabled}
              onChange={(event) =>
                onChange((current) => ({
                  ...current,
                  retry: {
                    ...current.retry,
                    totalDeadlineMs:
                      event.target.value.trim() === '' ? null : event.target.value.trim(),
                  },
                }))
              }
            />
          </label>
        </div>
        <label className="network-check-field">
          <input
            type="checkbox"
            aria-label={t('networkRetryJitter')}
            checked={settings.retry.jitter}
            disabled={disabled}
            onChange={(event) =>
              onChange((current) => ({
                ...current,
                retry: { ...current.retry, jitter: event.target.checked },
              }))
            }
          />
          <span>{t('networkRetryJitter')}</span>
        </label>
        <label className="network-check-field">
          <input
            type="checkbox"
            aria-label={t('networkRetryAllowNonIdempotent')}
            checked={settings.retry.allowNonIdempotent}
            disabled={disabled}
            onChange={(event) =>
              onChange((current) => ({
                ...current,
                retry: { ...current.retry, allowNonIdempotent: event.target.checked },
              }))
            }
          />
          <span>{t('networkRetryAllowNonIdempotent')}</span>
        </label>
      </section>

      <section className="network-section">
        <h3 className="network-section-title">{t('networkTlsSection')}</h3>
        <label className="network-check-field">
          <input
            type="checkbox"
            aria-label={t('networkTlsInsecureSkipVerify')}
            checked={settings.tls.insecureSkipVerify}
            disabled={disabled}
            onChange={(event) =>
              onChange((current) => ({
                ...current,
                tls: { ...current.tls, insecureSkipVerify: event.target.checked },
              }))
            }
          />
          <span>{t('networkTlsInsecureSkipVerify')}</span>
        </label>
        {settings.tls.insecureSkipVerify ? (
          <p className="network-risk-warning" role="alert">
            {t('networkTlsRiskWarning')}
          </p>
        ) : null}
      </section>

      <NetworkProxyCookieFields t={t} settings={settings} disabled={disabled} onChange={onChange} />
    </div>
  );
}
