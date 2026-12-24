import type { CookieView } from '../../contract/generated';
import type { MessageKey } from '../../i18n';

interface Props {
  t: (key: MessageKey) => string;
  cookies: CookieView[];
  loading: boolean;
  disabled: boolean;
  onRefresh: () => void;
  onClearAll: () => void;
  onClearDomain: (domain: string) => void;
}

function formatExpires(raw: string | null, t: (key: MessageKey) => string): string {
  if (raw === null) return t('networkCookieExpiresSession');
  const date = new Date(raw);
  return Number.isNaN(date.getTime()) ? raw : date.toLocaleString();
}

export function NetworkCookieList({
  t,
  cookies,
  loading,
  disabled,
  onRefresh,
  onClearAll,
  onClearDomain,
}: Props) {
  return (
    <section className="network-section network-cookie-section">
      <div className="network-section-heading">
        <h3 className="network-section-title">{t('networkCookieJarSection')}</h3>
        <div className="network-cookie-actions">
          <button
            type="button"
            className="outline-button small-button"
            disabled={disabled || loading}
            onClick={onRefresh}
          >
            {t('networkCookieJarRefresh')}
          </button>
          <button
            type="button"
            className="outline-button small-button toast-danger-action"
            disabled={disabled || cookies.length === 0}
            onClick={onClearAll}
          >
            {t('networkCookieJarClearAll')}
          </button>
        </div>
      </div>
      {loading ? <div className="network-empty">{t('loading')}</div> : null}
      {!loading && cookies.length === 0 ? (
        <div className="network-empty">{t('networkCookieJarEmpty')}</div>
      ) : null}
      {!loading && cookies.length > 0 ? (
        <div className="network-cookie-table-wrap">
          <table className="network-cookie-table" aria-label={t('networkCookieJarSection')}>
            <thead>
              <tr>
                <th>{t('networkCookieColumnDomain')}</th>
                <th>{t('networkCookieColumnPath')}</th>
                <th>{t('networkCookieColumnName')}</th>
                <th>{t('networkCookieColumnValue')}</th>
                <th>{t('networkCookieColumnFlags')}</th>
                <th>{t('networkCookieColumnExpires')}</th>
                <th aria-label={t('treeActions')} />
              </tr>
            </thead>
            <tbody>
              {cookies.map((cookie) => {
                const flags = [
                  cookie.secure ? 'Secure' : null,
                  cookie.httpOnly ? 'HttpOnly' : null,
                  cookie.sameSite,
                ].filter((value): value is string => value !== null);
                return (
                  <tr key={`${cookie.domain}|${cookie.path}|${cookie.name}`}>
                    <td title={cookie.domain}>{cookie.domain}</td>
                    <td title={cookie.path}>{cookie.path}</td>
                    <td title={cookie.name}>{cookie.name}</td>
                    <td title={t('networkCookieJarMasked')}>{cookie.valueMasked}</td>
                    <td>{flags.length > 0 ? flags.join(' · ') : '—'}</td>
                    <td>{formatExpires(cookie.expiresAt, t)}</td>
                    <td>
                      <button
                        type="button"
                        className="outline-button small-button"
                        disabled={disabled}
                        aria-label={`${t('networkCookieJarClearDomain')} ${cookie.domain}`}
                        onClick={() => onClearDomain(cookie.domain)}
                      >
                        {t('networkCookieJarClearDomain')}
                      </button>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      ) : null}
    </section>
  );
}
