import { useEffect, useState } from 'react';
import { desktopClient } from '../../contract/client';
import type { ApiError, AuthConfig, EndpointLoadResponse } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { toApiError } from '../../workbench';
import { endpointAuthSummary } from './endpointPlaceholderModel';
import { EndpointResponseMapPanel } from './EndpointResponseMapPanel';

interface Props {
  tabId: string;
  collectionId: string;
  endpointId: string;
  desktopReady: boolean;
  t: (key: MessageKey) => string;
  authConfigs: AuthConfig[];
}

type LoadState =
  | { status: 'loading' }
  | { status: 'error'; error: ApiError }
  | { status: 'ready'; data: EndpointLoadResponse };

function authSourceLabel(
  source: 'request' | 'folder' | 'collection' | 'none',
  t: (key: MessageKey) => string,
): string {
  if (source === 'request') return t('endpointAuthSourceEndpoint');
  if (source === 'folder') return t('endpointAuthSourceFolder');
  if (source === 'collection') return t('endpointAuthSourceCollection');
  return t('endpointAuthNone');
}

/** Endpoint field summary; ResponseMap write controls live in the response section. */
export function EndpointPlaceholder({
  tabId,
  collectionId,
  endpointId,
  desktopReady,
  t,
  authConfigs,
}: Props) {
  const [state, setState] = useState<LoadState>({ status: 'loading' });

  useEffect(() => {
    let cancelled = false;
    setState({ status: 'loading' });
    void desktopClient
      .endpointLoad({ collectionId, endpointId })
      .then((data) => {
        if (!cancelled) setState({ status: 'ready', data });
      })
      .catch((error: unknown) => {
        if (!cancelled) setState({ status: 'error', error: toApiError(error) });
      });
    return () => {
      cancelled = true;
    };
  }, [collectionId, endpointId]);

  if (state.status === 'loading') {
    return (
      <section className="endpoint-placeholder" aria-label={t('endpointLoading')}>
        <div className="endpoint-placeholder-header">
          <strong>{t('endpointLoading')}</strong>
        </div>
        <div className="endpoint-placeholder-note">{t('endpointReadOnlyHint')}</div>
      </section>
    );
  }

  if (state.status === 'error') {
    return (
      <section className="endpoint-placeholder" aria-label={t('endpointLoadError')}>
        <div className="endpoint-placeholder-header">
          <strong>{t('endpointLoadError')}</strong>
          <span className="endpoint-v2-badge">{t('v2EndpointBadge')}</span>
        </div>
        <div className="endpoint-placeholder-error" role="alert">
          {state.error.message.length > 0 ? state.error.message : t('endpointLoadError')}
        </div>
        <div className="endpoint-placeholder-note">{t('endpointReadOnlyHint')}</div>
      </section>
    );
  }

  const { endpoint, effective } = state.data;
  const summary = endpointAuthSummary(endpoint, effective, authConfigs);
  const sourceLabel = authSourceLabel(summary.source, t);
  const authText =
    summary.authId === null
      ? summary.source === 'none'
        ? t('endpointAuthNone')
        : `${sourceLabel} · ${t('endpointAuthNone')}`
      : summary.authName !== null
        ? `${sourceLabel} · ${summary.authName} (${summary.authId})`
        : `${sourceLabel} · ${summary.authId}`;
  const method = endpoint.operation.extension.method.toUpperCase();

  return (
    <section
      className="endpoint-placeholder"
      aria-label={endpoint.name}
      data-endpoint-id={endpoint.id}
      data-readonly="true"
    >
      <div className="endpoint-placeholder-header">
        <div className="endpoint-placeholder-title">
          <span className={`method-tag method-${method.toLowerCase()}`}>{method}</span>
          <strong className="endpoint-placeholder-name">{endpoint.name}</strong>
        </div>
        <span className="endpoint-v2-badge">{t('v2EndpointBadge')}</span>
      </div>
      <p className="endpoint-placeholder-note">{t('endpointReadOnlyHint')}</p>
      <dl className="endpoint-placeholder-fields">
        <div className="endpoint-placeholder-field">
          <dt>{t('endpointFieldName')}</dt>
          <dd data-field="name">{endpoint.name}</dd>
        </div>
        <div className="endpoint-placeholder-field">
          <dt>{t('endpointFieldMethod')}</dt>
          <dd data-field="method">{method}</dd>
        </div>
        <div className="endpoint-placeholder-field">
          <dt>{t('endpointFieldPath')}</dt>
          <dd data-field="path">{endpoint.path}</dd>
        </div>
        <div className="endpoint-placeholder-field">
          <dt>{t('endpointFieldProtocol')}</dt>
          <dd data-field="protocol">{endpoint.protocol}</dd>
        </div>
        <div className="endpoint-placeholder-field">
          <dt>{t('endpointFieldAuth')}</dt>
          <dd data-field="auth" data-auth-source={summary.source}>
            {authText}
          </dd>
        </div>
      </dl>
      <EndpointResponseMapPanel
        tabId={tabId}
        collectionId={collectionId}
        endpointId={endpointId}
        desktopReady={desktopReady}
        t={t}
      />
    </section>
  );
}
