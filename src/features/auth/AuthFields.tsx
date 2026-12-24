import type { Ref } from 'react';
import type { AuthType, OAuth2GrantType, TokenEndpointAuthMethod } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import type { AuthEditorValues, JwtFormValues, OAuth2FormValues } from './authModel';

interface Props {
  t: (key: MessageKey) => string;
  values: AuthEditorValues;
  disabled: boolean;
  allowTypeChange: boolean;
  nameInputRef?: Ref<HTMLInputElement>;
  onChange: (next: AuthEditorValues) => void;
}

export function AuthFields({
  t,
  values,
  disabled,
  allowTypeChange,
  nameInputRef,
  onChange,
}: Props) {
  const updateOAuth2 = (patch: Partial<OAuth2FormValues>) =>
    onChange({ ...values, oauth2: { ...values.oauth2, ...patch } });
  const updateJwt = (patch: Partial<JwtFormValues>) =>
    onChange({ ...values, jwtBearer: { ...values.jwtBearer, ...patch } });
  const isAuthCode = values.oauth2.grantType === 'authorizationCode';
  return (
    <div className="auth-fields">
      <div className="auth-create-row">
        <label className="environment-field auth-name-field">
          <span>{allowTypeChange ? t('authCreateName') : t('authName')}</span>
          <input
            ref={nameInputRef}
            type="text"
            aria-label={allowTypeChange ? t('authCreateName') : t('authName')}
            placeholder={allowTypeChange ? t('authCreatePlaceholder') : undefined}
            value={values.name}
            disabled={disabled}
            onChange={(event) => onChange({ ...values, name: event.target.value })}
          />
        </label>
        {allowTypeChange ? (
          <label className="environment-field auth-type-field">
            <span>{t('authType')}</span>
            <select
              aria-label={t('authType')}
              value={values.type}
              disabled={disabled}
              onChange={(event) => onChange({ ...values, type: event.target.value as AuthType })}
            >
              <option value="bearer">{t('authTypeBearer')}</option>
              <option value="basic">{t('authTypeBasic')}</option>
              <option value="apiKey">{t('authTypeApiKey')}</option>
              <option value="oauth2">{t('authTypeOAuth2')}</option>
              <option value="jwtBearer">{t('authTypeJwtBearer')}</option>
            </select>
          </label>
        ) : null}
      </div>
      {values.type === 'basic' ? (
        <label className="environment-field">
          <span>{t('authUsername')}</span>
          <input
            type="text"
            aria-label={t('authUsername')}
            value={values.username}
            disabled={disabled}
            onChange={(event) => onChange({ ...values, username: event.target.value })}
          />
        </label>
      ) : null}
      {values.type === 'apiKey' ? (
        <div className="auth-create-row">
          <label className="environment-field">
            <span>{t('authApiKeyName')}</span>
            <input
              type="text"
              aria-label={t('authApiKeyName')}
              placeholder={values.apiKeyLocation === 'header' ? 'X-Api-Key' : 'api_key'}
              value={values.apiKeyName}
              disabled={disabled}
              onChange={(event) => onChange({ ...values, apiKeyName: event.target.value })}
            />
          </label>
          <label className="environment-field">
            <span>{t('authApiKeyLocation')}</span>
            <select
              aria-label={t('authApiKeyLocation')}
              value={values.apiKeyLocation}
              disabled={disabled}
              onChange={(event) =>
                onChange({
                  ...values,
                  apiKeyLocation: event.target.value as 'header' | 'query',
                })
              }
            >
              <option value="header">{t('authApiKeyHeader')}</option>
              <option value="query">{t('authApiKeyQuery')}</option>
            </select>
          </label>
        </div>
      ) : null}
      {values.type === 'oauth2' ? (
        <div className="auth-oauth2-fields">
          <div className="auth-create-row">
            <label className="environment-field">
              <span>{t('authOAuth2GrantType')}</span>
              <select
                aria-label={t('authOAuth2GrantType')}
                value={values.oauth2.grantType}
                disabled={disabled}
                onChange={(event) =>
                  updateOAuth2({ grantType: event.target.value as OAuth2GrantType })
                }
              >
                <option value="authorizationCode">{t('authOAuth2GrantAuthorizationCode')}</option>
                <option value="clientCredentials">{t('authOAuth2GrantClientCredentials')}</option>
              </select>
            </label>
            <label className="environment-field">
              <span>{t('authOAuth2AuthMethod')}</span>
              <select
                aria-label={t('authOAuth2AuthMethod')}
                value={values.oauth2.tokenEndpointAuthMethod}
                disabled={disabled}
                onChange={(event) =>
                  updateOAuth2({
                    tokenEndpointAuthMethod: event.target.value as TokenEndpointAuthMethod,
                  })
                }
              >
                <option value="none">{t('authOAuth2AuthNone')}</option>
                <option value="clientSecretBasic">{t('authOAuth2AuthBasic')}</option>
                <option value="clientSecretPost">{t('authOAuth2AuthPost')}</option>
              </select>
            </label>
          </div>
          {isAuthCode ? (
            <label className="environment-field">
              <span>{t('authOAuth2AuthorizationUrl')}</span>
              <input
                type="text"
                aria-label={t('authOAuth2AuthorizationUrl')}
                value={values.oauth2.authorizationUrl}
                disabled={disabled}
                onChange={(event) => updateOAuth2({ authorizationUrl: event.target.value })}
              />
            </label>
          ) : null}
          <label className="environment-field">
            <span>{t('authOAuth2TokenUrl')}</span>
            <input
              type="text"
              aria-label={t('authOAuth2TokenUrl')}
              value={values.oauth2.tokenUrl}
              disabled={disabled}
              onChange={(event) => updateOAuth2({ tokenUrl: event.target.value })}
            />
          </label>
          <div className="auth-create-row">
            <label className="environment-field">
              <span>{t('authOAuth2ClientId')}</span>
              <input
                type="text"
                aria-label={t('authOAuth2ClientId')}
                value={values.oauth2.clientId}
                disabled={disabled}
                onChange={(event) => updateOAuth2({ clientId: event.target.value })}
              />
            </label>
            <label className="environment-field">
              <span>{t('authOAuth2Scopes')}</span>
              <input
                type="text"
                aria-label={t('authOAuth2Scopes')}
                placeholder={t('authOAuth2ScopesPlaceholder')}
                value={values.oauth2.scopes}
                disabled={disabled}
                onChange={(event) => updateOAuth2({ scopes: event.target.value })}
              />
            </label>
          </div>
          {isAuthCode ? (
            <label className="environment-field">
              <span>{t('authOAuth2RedirectUri')}</span>
              <input
                type="text"
                aria-label={t('authOAuth2RedirectUri')}
                value={values.oauth2.redirectUri}
                disabled={disabled}
                onChange={(event) => updateOAuth2({ redirectUri: event.target.value })}
              />
            </label>
          ) : null}
          <label className="environment-field">
            <span>{t('authOAuth2Audience')}</span>
            <input
              type="text"
              aria-label={t('authOAuth2Audience')}
              value={values.oauth2.audience}
              disabled={disabled}
              onChange={(event) => updateOAuth2({ audience: event.target.value })}
            />
          </label>
          <label className="environment-field">
            <span>{t('authOAuth2ExtraParams')}</span>
            <input
              type="text"
              aria-label={t('authOAuth2ExtraParams')}
              placeholder={t('authOAuth2ExtraParamsPlaceholder')}
              value={values.oauth2.extraParams}
              disabled={disabled}
              onChange={(event) => updateOAuth2({ extraParams: event.target.value })}
            />
          </label>
          <p className="auth-hint">{t('authOAuth2PkceHint')}</p>
        </div>
      ) : null}
      {values.type === 'jwtBearer' ? (
        <div className="auth-jwt-fields">
          <div className="auth-create-row">
            <label className="environment-field">
              <span>{t('authJwtAlgorithm')}</span>
              <input
                type="text"
                aria-label={t('authJwtAlgorithm')}
                value="HS256"
                readOnly
                disabled={disabled}
              />
            </label>
            <label className="environment-field">
              <span>{t('authJwtKeyId')}</span>
              <input
                type="text"
                aria-label={t('authJwtKeyId')}
                value={values.jwtBearer.keyId}
                disabled={disabled}
                onChange={(event) => updateJwt({ keyId: event.target.value })}
              />
            </label>
          </div>
          <div className="auth-create-row">
            <label className="environment-field">
              <span>{t('authJwtIssuer')}</span>
              <input
                type="text"
                aria-label={t('authJwtIssuer')}
                value={values.jwtBearer.issuer}
                disabled={disabled}
                onChange={(event) => updateJwt({ issuer: event.target.value })}
              />
            </label>
            <label className="environment-field">
              <span>{t('authJwtSubject')}</span>
              <input
                type="text"
                aria-label={t('authJwtSubject')}
                value={values.jwtBearer.subject}
                disabled={disabled}
                onChange={(event) => updateJwt({ subject: event.target.value })}
              />
            </label>
          </div>
          <div className="auth-create-row">
            <label className="environment-field">
              <span>{t('authJwtAudience')}</span>
              <input
                type="text"
                aria-label={t('authJwtAudience')}
                value={values.jwtBearer.audience}
                disabled={disabled}
                onChange={(event) => updateJwt({ audience: event.target.value })}
              />
            </label>
            <label className="environment-field">
              <span>{t('authJwtTtlSeconds')}</span>
              <input
                type="text"
                inputMode="numeric"
                aria-label={t('authJwtTtlSeconds')}
                value={values.jwtBearer.ttlSeconds}
                disabled={disabled}
                onChange={(event) => updateJwt({ ttlSeconds: event.target.value })}
              />
            </label>
          </div>
          <label className="environment-field">
            <span>{t('authJwtClaims')}</span>
            <textarea
              aria-label={t('authJwtClaims')}
              placeholder={t('authJwtClaimsPlaceholder')}
              rows={2}
              value={values.jwtBearer.claims}
              disabled={disabled}
              onChange={(event) => updateJwt({ claims: event.target.value })}
            />
          </label>
        </div>
      ) : null}
    </div>
  );
}
