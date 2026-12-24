import { useState } from 'react';
import type {
  AuthConfig,
  AuthOAuth2BeginResponse,
  AuthUpdateParams,
} from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { AuthFields } from './AuthFields';
import {
  authTypeLabelKey,
  buildAuthUpdateParams,
  editorValuesFromAuth,
  type AuthEditorValues,
} from './authModel';
import type { AuthController } from './useAuthController';

interface Props {
  t: (key: MessageKey) => string;
  desktopReady: boolean;
  auth: AuthConfig;
  controller: AuthController;
}

export function AuthItem({ t, desktopReady, auth, controller }: Props) {
  const [editing, setEditing] = useState(false);
  const [editValues, setEditValues] = useState<AuthEditorValues>(() => editorValuesFromAuth(auth));
  const [callbackUrl, setCallbackUrl] = useState('');
  const [beginResult, setBeginResult] = useState<AuthOAuth2BeginResponse | null>(null);
  const [copied, setCopied] = useState(false);
  const disabled = !desktopReady || controller.busy;
  const secretValue = controller.secretInputs[auth.id] ?? '';
  const isOAuth2 = auth.type === 'oauth2';
  const isJwt = auth.type === 'jwtBearer';
  const isPublicOAuth2 = isOAuth2 && auth.oauth2?.tokenEndpointAuthMethod === 'none';
  const secretLabel = isOAuth2
    ? t('authClientSecretLabel')
    : isJwt
      ? t('authSigningKeyLabel')
      : t('authSecretInput');
  const secretPlaceholder = isJwt ? t('authSigningKeyPlaceholder') : t('authSecretPlaceholder');
  const oauth2Status = auth.oauth2Status;

  const beginEdit = () => {
    setEditValues(editorValuesFromAuth(auth));
    setEditing(true);
  };

  const saveEdit = async () => {
    const built = buildAuthUpdateParams(auth, editValues);
    if (built.params === null) {
      controller.notifyFieldError(built.errorKey ?? 'authFieldOAuth2ConfigInvalid');
      return;
    }
    const ok = await controller.updateAuth(built.params as AuthUpdateParams);
    if (ok) setEditing(false);
  };

  const submitSecret = async () => {
    if (secretValue === '') return;
    await controller.setSecret(auth.id, secretValue);
  };

  const copyAuthUrl = () => {
    if (beginResult === null) return;
    setCopied(true);
    controller.notifyPlain('success', 'authOAuth2Copied');
    void navigator.clipboard?.writeText(beginResult.authUrl).catch(() => undefined);
  };

  return (
    <div className="auth-item" key={auth.id} data-auth-id={auth.id}>
      {editing ? (
        <form
          className="auth-edit-form"
          onSubmit={(event) => {
            event.preventDefault();
            void saveEdit();
          }}
        >
          <AuthFields
            t={t}
            values={editValues}
            disabled={controller.busy}
            allowTypeChange={false}
            onChange={setEditValues}
          />
          <div className="auth-item-actions">
            <span className="auth-type-badge">{t(authTypeLabelKey(auth.type))}</span>
            <button
              type="submit"
              className="outline-button small-button auth-edit-save-button"
              disabled={controller.busy || editValues.name.trim() === ''}
            >
              {t('authSave')}
            </button>
            <button
              type="button"
              className="outline-button small-button auth-edit-cancel-button"
              disabled={controller.busy}
              onClick={() => setEditing(false)}
            >
              {t('authCancel')}
            </button>
          </div>
        </form>
      ) : (
        <div className="auth-item-header">
          <span className="auth-item-name" title={auth.name}>
            {auth.name}
          </span>
          <span className="auth-type-badge">{t(authTypeLabelKey(auth.type))}</span>
          {!isOAuth2 ? (
            <span
              className={
                auth.secretConfigured ? 'auth-secret-status is-configured' : 'auth-secret-status'
              }
            >
              {t(auth.secretConfigured ? 'authSecretConfigured' : 'authSecretNotConfigured')}
            </span>
          ) : null}
          <div className="auth-item-actions">
            <button
              type="button"
              className="outline-button small-button auth-edit-button"
              disabled={disabled}
              onClick={beginEdit}
            >
              {t('authEdit')}
            </button>
            <button
              type="button"
              className="outline-button small-button toast-danger-action auth-delete-button"
              disabled={disabled}
              onClick={(event) => controller.requestDelete(auth, event.currentTarget)}
            >
              {t('authDelete')}
            </button>
          </div>
        </div>
      )}
      {isOAuth2 ? (
        <section className="auth-oauth2-status" aria-label={t('authOAuth2StatusTitle')}>
          <span className="auth-status-chip">
            <span>{t('authOAuth2ClientSecretStatus')}</span>
            <span
              className={
                auth.secretConfigured ? 'auth-secret-status is-configured' : 'auth-secret-status'
              }
            >
              {t(auth.secretConfigured ? 'authSecretConfigured' : 'authSecretNotConfigured')}
            </span>
          </span>
          <span className="auth-status-chip">
            <span>{t('authOAuth2AccessTokenStatus')}</span>
            <span
              className={
                oauth2Status?.accessTokenConfigured
                  ? 'auth-secret-status is-configured'
                  : 'auth-secret-status'
              }
            >
              {t(
                oauth2Status?.accessTokenConfigured
                  ? 'authSecretConfigured'
                  : 'authSecretNotConfigured',
              )}
            </span>
          </span>
          <span className="auth-status-chip">
            <span>{t('authOAuth2RefreshTokenStatus')}</span>
            <span
              className={
                oauth2Status?.refreshTokenConfigured
                  ? 'auth-secret-status is-configured'
                  : 'auth-secret-status'
              }
            >
              {t(
                oauth2Status?.refreshTokenConfigured
                  ? 'authSecretConfigured'
                  : 'authSecretNotConfigured',
              )}
            </span>
          </span>
          {oauth2Status ? (
            <span className="auth-status-chip">
              <span>{t('authOAuth2ExpiresAt')}</span>
              <span className="auth-status-value">
                {oauth2Status.expiresAt ?? t('authOAuth2ExpiresNever')}
              </span>
            </span>
          ) : null}
        </section>
      ) : null}
      {!isPublicOAuth2 ? (
        <form
          className="auth-secret-form"
          onSubmit={(event) => {
            event.preventDefault();
            void submitSecret();
          }}
        >
          <input
            type="password"
            aria-label={`${secretLabel} ${auth.name}`}
            placeholder={secretPlaceholder}
            autoComplete="off"
            value={secretValue}
            disabled={disabled}
            onChange={(event) =>
              controller.setSecretInputs((current) => ({
                ...current,
                [auth.id]: event.target.value,
              }))
            }
          />
          <button
            type="submit"
            className="outline-button small-button auth-secret-save-button"
            disabled={disabled || secretValue === ''}
          >
            {t('authSecretSave')}
          </button>
          <button
            type="button"
            className="outline-button small-button auth-secret-clear-button"
            disabled={disabled || !auth.secretConfigured}
            onClick={() => void controller.clearSecret(auth.id)}
          >
            {t('authSecretClear')}
          </button>
        </form>
      ) : (
        <p className="auth-hint">{t('authOAuth2PublicNoSecret')}</p>
      )}
      {isOAuth2 && auth.oauth2 ? (
        <div className="auth-oauth2-actions">
          <div className="auth-oauth2-buttons">
            {auth.oauth2.grantType === 'authorizationCode' ? (
              <button
                type="button"
                className="outline-button small-button auth-oauth2-begin-button"
                disabled={disabled}
                onClick={() =>
                  void controller.oauth2Begin(auth.id).then((result) => {
                    if (result !== null) {
                      setBeginResult(result);
                      setCopied(false);
                    }
                  })
                }
              >
                {t('authOAuth2Authorize')}
              </button>
            ) : (
              <button
                type="button"
                className="outline-button small-button auth-oauth2-acquire-button"
                disabled={disabled}
                onClick={() => void controller.oauth2Acquire(auth.id)}
              >
                {t('authOAuth2Acquire')}
              </button>
            )}
            <button
              type="button"
              className="outline-button small-button auth-oauth2-refresh-button"
              disabled={disabled}
              onClick={() => void controller.oauth2Refresh(auth.id)}
            >
              {t('authOAuth2Refresh')}
            </button>
            <button
              type="button"
              className="outline-button small-button auth-oauth2-clear-button"
              disabled={disabled}
              onClick={() => void controller.oauth2Clear(auth.id)}
            >
              {t('authOAuth2TokensClear')}
            </button>
          </div>
          {beginResult !== null && auth.oauth2.grantType === 'authorizationCode' ? (
            <div className="auth-oauth2-authorize">
              <label className="environment-field">
                <span>{t('authOAuth2AuthUrlLabel')}</span>
                <textarea
                  aria-label={t('authOAuth2AuthUrlLabel')}
                  className="auth-oauth2-url"
                  rows={2}
                  readOnly
                  value={beginResult.authUrl}
                />
              </label>
              <button
                type="button"
                className="outline-button small-button auth-oauth2-copy-button"
                onClick={copyAuthUrl}
              >
                {copied ? t('authOAuth2Copied') : t('authOAuth2CopyUrl')}
              </button>
              <label className="environment-field">
                <span>{t('authOAuth2CallbackUrlLabel')}</span>
                <input
                  type="text"
                  aria-label={t('authOAuth2CallbackUrlLabel')}
                  placeholder={t('authOAuth2CallbackPlaceholder')}
                  value={callbackUrl}
                  disabled={disabled}
                  onChange={(event) => setCallbackUrl(event.target.value)}
                />
              </label>
              <button
                type="button"
                className="outline-button small-button auth-oauth2-complete-button"
                disabled={disabled || callbackUrl.trim() === ''}
                onClick={() =>
                  void controller.oauth2Complete(auth.id, callbackUrl.trim()).then((ok) => {
                    if (ok) {
                      setCallbackUrl('');
                      setBeginResult(null);
                    }
                  })
                }
              >
                {t('authOAuth2Complete')}
              </button>
            </div>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}
