import { useEffect, useState } from 'react';
import { desktopClient } from '../../contract/client';
import type { ApiError, DataModelDto } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { toApiError } from '../../workbench';
import { collectSchemaRefIds, formatSchemaJson } from './datamodelPlaceholderModel';

interface Props {
  datamodelId: string;
  t: (key: MessageKey) => string;
}

type LoadState =
  | { status: 'loading' }
  | { status: 'error'; error: ApiError }
  | { status: 'ready'; data: DataModelDto };

/** Read-only DataModel detail: name, JSON Schema object, examples and `$ref` targets. */
export function DataModelPlaceholder({ datamodelId, t }: Props) {
  const [state, setState] = useState<LoadState>({ status: 'loading' });

  useEffect(() => {
    let cancelled = false;
    setState({ status: 'loading' });
    void desktopClient
      .datamodelLoad({ datamodelId })
      .then((data) => {
        if (!cancelled) setState({ status: 'ready', data });
      })
      .catch((error: unknown) => {
        if (!cancelled) setState({ status: 'error', error: toApiError(error) });
      });
    return () => {
      cancelled = true;
    };
  }, [datamodelId]);

  if (state.status === 'loading') {
    return (
      <section className="datamodel-placeholder" aria-label={t('datamodelLoading')}>
        <strong>{t('datamodelLoading')}</strong>
      </section>
    );
  }

  if (state.status === 'error') {
    return (
      <section className="datamodel-placeholder" aria-label={t('datamodelLoadError')}>
        <strong>{t('datamodelLoadError')}</strong>
        <div className="datamodel-placeholder-error" role="alert">
          {state.error.message.length > 0 ? state.error.message : t('datamodelLoadError')}
        </div>
      </section>
    );
  }

  const model = state.data;
  const refIds = collectSchemaRefIds(model.schema);

  return (
    <section
      className="datamodel-placeholder"
      aria-label={model.name}
      data-datamodel-id={model.id}
      data-readonly="true"
    >
      <div className="datamodel-placeholder-header">
        <strong className="datamodel-placeholder-name">{model.name}</strong>
        <span className="endpoint-v2-badge">{t('datamodelBadge')}</span>
      </div>
      <p className="endpoint-placeholder-note">{t('datamodelReadOnlyHint')}</p>
      <dl className="endpoint-placeholder-fields">
        <div className="endpoint-placeholder-field">
          <dt>{t('endpointFieldName')}</dt>
          <dd data-field="name">{model.name}</dd>
        </div>
        <div className="endpoint-placeholder-field">
          <dt>{t('datamodelFieldSchema')}</dt>
          <dd data-field="schema">
            <pre className="datamodel-schema-json">{formatSchemaJson(model.schema)}</pre>
          </dd>
        </div>
        <div className="endpoint-placeholder-field">
          <dt>{t('datamodelFieldRefs')}</dt>
          <dd data-field="refs">
            {refIds.length === 0 ? t('datamodelNoRefs') : refIds.join(', ')}
          </dd>
        </div>
        <div className="endpoint-placeholder-field">
          <dt>{t('datamodelFieldExamples')}</dt>
          <dd data-field="examples">
            {model.examples.length === 0
              ? t('datamodelNoExamples')
              : model.examples.map((example) => example.label).join(', ')}
          </dd>
        </div>
      </dl>
    </section>
  );
}
