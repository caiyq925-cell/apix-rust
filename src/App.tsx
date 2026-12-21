import { useCallback, useEffect, useState } from 'react';
import { desktopClient } from './contract/client';
import { type HealthResponse, IPC_CONTRACT_VERSION } from './contract/generated';
import { type Language, type messages, translate } from './i18n';
import './styles.css';

type HealthState =
  | { state: 'checking' }
  | { state: 'ready'; value: HealthResponse }
  | { state: 'unavailable' }
  | { state: 'failed' };

type Theme = 'dark' | 'light' | 'system';

export function App() {
  const [language, setLanguage] = useState<Language>('zh');
  const [theme, setTheme] = useState<Theme>('dark');
  const [health, setHealth] = useState<HealthState>({ state: 'checking' });
  const t = (key: keyof (typeof messages)['zh']) => translate(language, key);

  const checkHealth = useCallback(async () => {
    if (!('__TAURI_INTERNALS__' in window)) {
      setHealth({ state: 'unavailable' });
      return;
    }
    setHealth({ state: 'checking' });
    try {
      const result = await desktopClient.healthCheck();
      setHealth(
        result.status === 'ready' && result.contractVersion === IPC_CONTRACT_VERSION
          ? { state: 'ready', value: result }
          : { state: 'failed' },
      );
    } catch {
      // Do not echo IPC error payloads (or potential secrets) into the interface.
      setHealth({ state: 'failed' });
    }
  }, []);

  useEffect(() => {
    void checkHealth();
  }, [checkHealth]);

  const healthLabel =
    health.state === 'ready'
      ? t('ready')
      : health.state === 'failed'
        ? t('failed')
        : health.state === 'unavailable'
          ? t('notDesktop')
          : t('checking');

  return (
    <div className="app" data-theme={theme}>
      <header className="topbar">
        <div className="brand">
          <span className="brand-mark" aria-hidden="true">
            A
          </span>
          <span>{t('appName')}</span>
          <small>{t('edition')}</small>
        </div>
        <div className="topbar-workspace">
          <span className="topbar-label">{t('workspace')}</span>
          <strong>{t('workspaceName')}</strong>
          <span className="local-pill">{t('local')}</span>
        </div>
        <div className="preferences">
          <label className="select-control">
            <span>{t('theme')}</span>
            <select
              aria-label={t('theme')}
              value={theme}
              onChange={(event) => setTheme(event.target.value as Theme)}
            >
              <option value="dark">{t('themeDark')}</option>
              <option value="light">{t('themeLight')}</option>
              <option value="system">{t('themeSystem')}</option>
            </select>
          </label>
          <label className="select-control">
            <span>{t('language')}</span>
            <select
              aria-label={t('language')}
              value={language}
              onChange={(event) => setLanguage(event.target.value as Language)}
            >
              <option value="zh">中文</option>
              <option value="en">English</option>
            </select>
          </label>
        </div>
      </header>

      <div className="workbench">
        <aside className="sidebar" aria-label={t('collections')}>
          <div className="sidebar-heading">
            <span>{t('collections')}</span>
            <span className="heading-count">0</span>
          </div>
          <div className="sidebar-empty">
            <span className="sidebar-icon" aria-hidden="true">
              ▤
            </span>
            <strong>{t('collectionsEmpty')}</strong>
            <span>{t('collectionsHint')}</span>
          </div>
          <div className="sidebar-footnote">{t('workspacePending')}</div>
        </aside>

        <main className="content">
          <div className="tab-strip" role="tablist" aria-label={t('requestTitle')}>
            <div role="tab" aria-selected="true" tabIndex={0} className="request-tab">
              <span className="tab-dot" aria-hidden="true" />
              {t('requestTab')}
            </div>
          </div>
          <div className="request-pane">
            <div className="pane-heading">
              <div>
                <h1>{t('requestTitle')}</h1>
                <p>{t('requestSubtitle')}</p>
              </div>
              <span className="foundation-tag">M0-001</span>
            </div>
            <div className="request-bar">
              <label className="field-method">
                <span className="sr-only">{t('method')}</span>
                <select aria-label={t('method')} disabled defaultValue="GET">
                  <option value="GET">GET</option>
                </select>
              </label>
              <label className="field-url">
                <span className="sr-only">{t('url')}</span>
                <input aria-label={t('url')} disabled placeholder={t('urlPlaceholder')} />
              </label>
              <button type="button" disabled className="send-button">
                {t('send')}
              </button>
            </div>
            <div className="subtabs">
              <span className="subtab-active">{t('parameters')}</span>
              <span>{t('headers')}</span>
              <span>{t('body')}</span>
            </div>
            <div className="editor-placeholder">
              <div className="editor-gutter">
                01
                <br />
                02
                <br />
                03
              </div>
              <div className="editor-message">
                <span className="muted-kicker">REQUEST · DRAFT</span>
                <p>{t('editorEmpty')}</p>
                <button type="button" disabled className="outline-button">
                  {t('save')}
                </button>
              </div>
            </div>
          </div>
          <section className="response-pane" aria-label={t('responseTitle')}>
            <div className="response-heading">
              <h2>{t('responseTitle')}</h2>
              <span>{t('inactive')}</span>
            </div>
            <div className="subtabs">
              <span className="subtab-active">{t('responseBody')}</span>
              <span>{t('responseHeaders')}</span>
            </div>
            <div className="response-empty">
              <span className="response-symbol" aria-hidden="true">{`{ }`}</span>
              <strong>{t('responseEmpty')}</strong>
              <span>{t('responseHint')}</span>
            </div>
          </section>
        </main>
      </div>

      <footer className="statusbar">
        <output className="status-health" aria-live="polite">
          <span className={`status-led status-${health.state}`} aria-hidden="true" />
          <span>{t('health')}:</span>
          <strong>{healthLabel}</strong>
          <button
            className="retry-button"
            type="button"
            onClick={() => void checkHealth()}
            aria-label={t('retry')}
            title={t('retryTooltip')}
          >
            ↻
          </button>
        </output>
        <div className="status-right">
          <span>{t('noProxy')}</span>
          <span className="status-divider" />
          <span>
            {t('version')} {health.state === 'ready' ? health.value.contractVersion : '—'}
          </span>
          <span className="status-divider" />
          <span>{t('desktop')}</span>
        </div>
      </footer>
    </div>
  );
}
