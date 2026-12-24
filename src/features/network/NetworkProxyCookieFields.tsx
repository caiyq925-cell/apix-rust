import type { NetworkSettings } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { parsePatternList } from './networkModel';

interface Props {
  t: (key: MessageKey) => string;
  settings: NetworkSettings;
  disabled: boolean;
  onChange: (updater: (current: NetworkSettings) => NetworkSettings) => void;
}

export function NetworkProxyCookieFields({ t, settings, disabled, onChange }: Props) {
  return (
    <div className="network-proxy-cookie-fields">
      <section className="network-section">
        <h3 className="network-section-title">{t('networkProxySection')}</h3>
        <div className="network-grid">
          <label className="network-field">
            <span>{t('networkProxyMode')}</span>
            <select
              aria-label={t('networkProxyMode')}
              value={settings.proxy.mode}
              disabled={disabled}
              onChange={(event) =>
                onChange((current) => ({
                  ...current,
                  proxy: {
                    ...current.proxy,
                    mode: event.target.value as NetworkSettings['proxy']['mode'],
                  },
                }))
              }
            >
              <option value="none">{t('networkProxyModeNone')}</option>
              <option value="custom">{t('networkProxyModeCustom')}</option>
            </select>
          </label>
          <label className="network-field">
            <span>{t('networkProxyUrl')}</span>
            <input
              type="text"
              aria-label={t('networkProxyUrl')}
              placeholder={t('networkProxyUrlPlaceholder')}
              value={settings.proxy.url ?? ''}
              disabled={disabled}
              onChange={(event) =>
                onChange((current) => ({
                  ...current,
                  proxy: {
                    ...current.proxy,
                    url: event.target.value.trim() === '' ? null : event.target.value.trim(),
                  },
                }))
              }
            />
          </label>
        </div>
        <label className="network-field">
          <span>{t('networkProxyNoProxy')}</span>
          <textarea
            aria-label={t('networkProxyNoProxy')}
            rows={2}
            value={settings.proxy.noProxy.join('\n')}
            disabled={disabled}
            onChange={(event) =>
              onChange((current) => ({
                ...current,
                proxy: { ...current.proxy, noProxy: parsePatternList(event.target.value) },
              }))
            }
          />
          <small className="network-hint">{t('networkProxyNoProxyHint')}</small>
        </label>
      </section>

      <section className="network-section">
        <h3 className="network-section-title">{t('networkCookieJarSection')}</h3>
        <label className="network-check-field">
          <input
            type="checkbox"
            aria-label={t('networkCookieJarEnabled')}
            checked={settings.cookieJar.enabled}
            disabled={disabled}
            onChange={(event) =>
              onChange((current) => ({
                ...current,
                cookieJar: { ...current.cookieJar, enabled: event.target.checked },
              }))
            }
          />
          <span>{t('networkCookieJarEnabled')}</span>
        </label>
        <label className="network-field">
          <span>{t('networkCookieJarAllowlist')}</span>
          <textarea
            aria-label={t('networkCookieJarAllowlist')}
            rows={2}
            value={settings.cookieJar.domainsAllowlist.join('\n')}
            disabled={disabled}
            onChange={(event) =>
              onChange((current) => ({
                ...current,
                cookieJar: {
                  ...current.cookieJar,
                  domainsAllowlist: parsePatternList(event.target.value),
                },
              }))
            }
          />
          <small className="network-hint">{t('networkCookieJarAllowlistHint')}</small>
        </label>
        <p className="network-hint">{t('networkCookieJarNotice')}</p>
      </section>
    </div>
  );
}
