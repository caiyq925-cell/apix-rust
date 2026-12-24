import { useState } from 'react';
import { CloseIcon } from '../../icons';
import type { MessageKey } from '../../i18n';
import { AuthFields } from './AuthFields';
import { AuthItem } from './AuthItem';
import { buildAuthCreateParams, emptyEditorValues, type AuthEditorValues } from './authModel';
import type { AuthController } from './useAuthController';

interface Props {
  t: (key: MessageKey) => string;
  desktopReady: boolean;
  controller: AuthController;
}

export function AuthPanel({ t, desktopReady, controller }: Props) {
  const [createValues, setCreateValues] = useState<AuthEditorValues>(() => emptyEditorValues());
  const disabled = !desktopReady || controller.busy;

  const submitCreate = async () => {
    const built = buildAuthCreateParams(createValues);
    if (built.params === null) {
      controller.notifyFieldError(built.errorKey ?? 'authFieldOAuth2ConfigInvalid');
      return;
    }
    const ok = await controller.createAuth(built.params);
    if (ok) setCreateValues(emptyEditorValues());
  };

  return (
    <div
      id="auth-panel"
      className="auth-panel"
      role="dialog"
      aria-label={t('authPanelTitle')}
      onKeyDown={controller.handlePanelKeyDown}
    >
      <div className="auth-panel-header">
        <strong>{t('authPanelTitle')}</strong>
        <button
          type="button"
          className="icon-button auth-panel-close"
          aria-label={t('authPanelClose')}
          title={t('authPanelClose')}
          onClick={controller.closePanel}
        >
          <CloseIcon className="icon-md" />
        </button>
      </div>
      <form
        className="auth-create"
        onSubmit={(event) => {
          event.preventDefault();
          void submitCreate();
        }}
      >
        <div className="auth-create-body">
          <AuthFields
            t={t}
            values={createValues}
            disabled={disabled}
            allowTypeChange
            nameInputRef={controller.createInputRef}
            onChange={setCreateValues}
          />
        </div>
        <div className="auth-create-actions">
          <button
            type="submit"
            className="outline-button small-button auth-create-button"
            disabled={disabled || createValues.name.trim() === ''}
          >
            {t('authCreateAction')}
          </button>
        </div>
      </form>
      {controller.configs.length === 0 ? (
        <div className="environment-empty">
          <strong>{t('authEmptyTitle')}</strong>
          <p>{t('authEmptyHint')}</p>
        </div>
      ) : (
        <div className="auth-list">
          {controller.configs.map((auth) => (
            <AuthItem
              key={auth.id}
              t={t}
              desktopReady={desktopReady}
              auth={auth}
              controller={controller}
            />
          ))}
        </div>
      )}
      <p className="auth-hint">{t('authSecretHint')}</p>
    </div>
  );
}
