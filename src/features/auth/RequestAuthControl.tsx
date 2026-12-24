import type { RefObject } from 'react';
import type { AuthConfig, AuthMode, RequestDraft } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { normalizedRequestAuthMode } from './authModel';

interface Props {
  t: (key: MessageKey) => string;
  desktopReady: boolean;
  draft: RequestDraft;
  configs: AuthConfig[];
  panelOpen: boolean;
  manageButtonRef: RefObject<HTMLButtonElement | null>;
  onTogglePanel: (trigger: HTMLElement) => void;
  onChange: (patch: { authMode?: AuthMode; authRef?: string | null }) => void;
}

/** Compact tab-strip controls. The effective source and warnings render in RequestAuthStatus. */
export function RequestAuthControl({
  t,
  desktopReady,
  draft,
  configs,
  panelOpen,
  manageButtonRef,
  onTogglePanel,
  onChange,
}: Props) {
  const mode = normalizedRequestAuthMode(draft);

  return (
    <div className="request-auth-controls">
      <label className="select-control request-auth-control">
        <span>{t('auth')}</span>
        <select
          aria-label={t('requestAuth')}
          value={mode}
          disabled={!desktopReady}
          onChange={(event) => {
            const value = event.target.value as AuthMode;
            if (value === 'config') onChange({ authMode: 'config' });
            else onChange({ authMode: value, authRef: null });
          }}
        >
          <option value="inherit">{t('authModeInherit')}</option>
          <option value="none">{t('authModeNone')}</option>
          <option value="config">{t('authModeConfig')}</option>
        </select>
      </label>
      {mode === 'config' ? (
        <label className="select-control request-auth-control">
          <span>{t('authConfigSelect')}</span>
          <select
            aria-label={t('authConfigSelect')}
            value={draft.authRef ?? ''}
            disabled={!desktopReady}
            onChange={(event) =>
              onChange({
                authMode: 'config',
                authRef: event.target.value === '' ? null : event.target.value,
              })
            }
          >
            <option value="">{t('authConfigSelectPlaceholder')}</option>
            {configs.map((auth) => (
              <option key={auth.id} value={auth.id}>
                {auth.name}
              </option>
            ))}
          </select>
        </label>
      ) : null}
      <button
        type="button"
        ref={manageButtonRef}
        className="outline-button small-button auth-manage-button"
        disabled={!desktopReady}
        aria-expanded={panelOpen}
        aria-controls="auth-panel"
        onClick={(event) => onTogglePanel(event.currentTarget)}
      >
        {t('authManage')}
      </button>
    </div>
  );
}
