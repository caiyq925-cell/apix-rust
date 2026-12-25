import { useEffect, useState } from 'react';
import { desktopClient } from '../../contract/client';
import type { ApiError, EndpointResponseMapDto } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { toApiError } from '../../workbench';
import { responseMapBodyRefIds, responseMapStatusCodes } from './datamodelPlaceholderModel';

interface Props {
  collectionId: string;
  endpointId: string;
  t: (key: MessageKey) => string;
}

type LoadState =
  | { status: 'loading' }
  | { status: 'unbound' }
  | { status: 'error'; error: ApiError }
  | { status: 'ready'; data: EndpointResponseMapDto };

/** Read-only multi-status response summary for the Endpoint placeholder. */
export function EndpointResponseMapPanel({ collectionId, endpointId, t }: Props) {
  const [state, setState] = useState<LoadState>({ status: 'loading' });

  useEffect(() => {
    let cancelled = false;
    setState({ status: 'loading' });
    void desktopClient
      .responseMapLoad({ collectionId, endpointId })
      .then((data) => {
        if (!cancelled) setState({ status: 'ready', data });
      })
      .catch((error: unknown) => {
        const apiError = toApiError(error);
        if (!cancelled) {
          setState(
            apiError.code === 'RESPONSE_MAP_NOT_FOUND'
              ? { status: 'unbound' }
              : { status: 'error', error: apiError },
          );
        }
      });
    return () => {
      cancelled = true;
    };
  }, [collectionId, endpointId]);

  if (state.status === 'loading') {
    return (
      <div className="endpoint-response-map" data-response-map="loading">
        {t('responseMapLoading')}
      </div>
    );
  }
  if (state.status === 'unbound') {
    return (
      <div className="endpoint-response-map" data-response-map="unbound">
        {t('responseMapUnbound')}
      </div>
    );
  }
  if (state.status === 'error') {
    return (
      <div className="endpoint-response-map" data-response-map="error" role="alert">
        {state.error.message.length > 0 ? state.error.message : t('responseMapLoadError')}
      </div>
    );
  }

  const statuses = responseMapStatusCodes(state.data);
  const bodyRefs = responseMapBodyRefIds(state.data);
  return (
    <dl className="endpoint-placeholder-fields endpoint-response-map" data-response-map="ready">
      <div className="endpoint-placeholder-field">
        <dt>{t('responseMapStatusCodes')}</dt>
        <dd data-field="response-status">{statuses.join(', ')}</dd>
      </div>
      <div className="endpoint-placeholder-field">
        <dt>{t('responseMapBodyRef')}</dt>
        <dd data-field="response-body-ref">
          {bodyRefs.length === 0 ? t('datamodelNoRefs') : bodyRefs.join(', ')}
        </dd>
      </div>
    </dl>
  );
}
