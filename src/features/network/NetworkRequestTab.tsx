import type { NetworkSettings, RequestNetwork } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import {
  cleanRequestNetwork,
  parseOptionalCount,
  parseTriState,
  triStateValue,
} from './networkModel';

interface Props {
  t: (key: MessageKey) => string;
  network: RequestNetwork | undefined;
  globalSettings: NetworkSettings | null;
  disabled: boolean;
  onChange: (next: RequestNetwork | undefined) => void;
}

export function NetworkRequestTab({ t, network, globalSettings, disabled, onChange }: Props) {
  const current: RequestNetwork = network ?? {};
  const update = (patch: Partial<RequestNetwork>) => {
    onChange(cleanRequestNetwork({ ...current, ...patch }));
  };
  const tri = (
    label: string,
    key: keyof Pick<
      RequestNetwork,
      | 'followRedirects'
      | 'preserveMethodOnRedirect'
      | 'preserveAuthorizationOnCrossHost'
      | 'removeRefererOnRedirect'
      | 'retryAllowNonIdempotent'
      | 'tlsInsecureSkipVerify'
      | 'cookieJarDisabled'
    >,
  ) => (
    <label className="network-field" key={key}>
      <span>{label}</span>
      <select
        aria-label={label}
        value={triStateValue(current[key])}
        disabled={disabled}
        onChange={(event) => update({ [key]: parseTriState(event.target.value) })}
      >
        <option value="inherit">{t('requestNetworkInherit')}</option>
        <option value="true">{t('requestNetworkOverrideOn')}</option>
        <option value="false">{t('requestNetworkOverrideOff')}</option>
      </select>
    </label>
  );

  const insecure =
    current.tlsInsecureSkipVerify === true ||
    (current.tlsInsecureSkipVerify === undefined &&
      globalSettings?.tls.insecureSkipVerify === true);

  return (
    <div className="network-request-tab" id="request-network-tab" role="tabpanel">
      <h3 className="network-section-title">{t('requestNetworkTitle')}</h3>
      <p className="network-hint">{t('requestNetworkInheritHint')}</p>
      {globalSettings !== null ? (
        <p className="network-global-summary">
          {t('requestNetworkInheritGlobalSummary')
            .replace(
              '{redirects}',
              globalSettings.followRedirects
                ? t('requestNetworkGlobalOn')
                : t('requestNetworkGlobalOff'),
            )
            .replace('{maxRedirects}', String(globalSettings.maxRedirects))
            .replace('{attempts}', String(globalSettings.retry.maxAttempts))
            .replace(
              '{cookies}',
              globalSettings.cookieJar.enabled
                ? t('requestNetworkGlobalOn')
                : t('requestNetworkGlobalOff'),
            )}
        </p>
      ) : null}
      {insecure ? (
        <p className="network-risk-warning" role="alert">
          {current.tlsInsecureSkipVerify === true
            ? t('requestNetworkInsecureWarning')
            : t('requestNetworkGlobalInsecureWarning')}
        </p>
      ) : null}
      <div className="network-request-grid">
        {tri(t('requestNetworkFollowRedirects'), 'followRedirects')}
        <label className="network-field">
          <span>{t('requestNetworkMaxRedirects')}</span>
          <input
            type="text"
            inputMode="numeric"
            aria-label={t('requestNetworkMaxRedirects')}
            placeholder={t('requestNetworkInherit')}
            value={current.maxRedirects === undefined ? '' : String(current.maxRedirects)}
            disabled={disabled}
            onChange={(event) => update({ maxRedirects: parseOptionalCount(event.target.value) })}
          />
        </label>
        {tri(t('requestNetworkPreserveMethodOnRedirect'), 'preserveMethodOnRedirect')}
        {tri(
          t('requestNetworkPreserveAuthorizationOnCrossHost'),
          'preserveAuthorizationOnCrossHost',
        )}
        {tri(t('requestNetworkRemoveRefererOnRedirect'), 'removeRefererOnRedirect')}
        <label className="network-field">
          <span>{t('requestNetworkRetryMaxAttempts')}</span>
          <input
            type="text"
            inputMode="numeric"
            aria-label={t('requestNetworkRetryMaxAttempts')}
            placeholder={t('requestNetworkInherit')}
            value={current.retryMaxAttempts === undefined ? '' : String(current.retryMaxAttempts)}
            disabled={disabled}
            onChange={(event) =>
              update({ retryMaxAttempts: parseOptionalCount(event.target.value) })
            }
          />
        </label>
        {tri(t('requestNetworkRetryAllowNonIdempotent'), 'retryAllowNonIdempotent')}
        {tri(t('requestNetworkTlsInsecureSkipVerify'), 'tlsInsecureSkipVerify')}
        {tri(t('requestNetworkCookieJarDisabled'), 'cookieJarDisabled')}
        <label className="network-field">
          <span>{t('requestNetworkProxyMode')}</span>
          <select
            aria-label={t('requestNetworkProxyMode')}
            value={current.proxyMode ?? 'inherit'}
            disabled={disabled}
            onChange={(event) => {
              const value = event.target.value;
              update({ proxyMode: value === 'direct' ? 'direct' : undefined });
            }}
          >
            <option value="inherit">{t('requestNetworkProxyInherit')}</option>
            <option value="direct">{t('requestNetworkProxyDirect')}</option>
          </select>
        </label>
      </div>
    </div>
  );
}
