import type { RequestDraft } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { KeyValueEditor } from '../../components/KeyValueEditor';
import { EndpointBodyEditor } from './EndpointBodyEditor';

interface Props {
  draft: RequestDraft;
  disabled: boolean;
  t: (key: MessageKey) => string;
  onChange: (draft: RequestDraft) => void;
}

const METHODS = ['GET', 'POST', 'PUT', 'DELETE', 'PATCH', 'HEAD', 'OPTIONS'] as const;

/** Edits operation.extension (method/url/query/path params/headers/body) via a RequestDraft. */
export function EndpointOperationPanel({ draft, disabled, t, onChange }: Props) {
  return (
    <div className="endpoint-operation-panel">
      <div className="endpoint-request-line">
        <label className="field-method endpoint-method-field">
          <span className="sr-only">{t('method')}</span>
          <select
            className={`method-select method-${draft.method.toLowerCase()}`}
            aria-label={t('method')}
            value={draft.method}
            disabled={disabled}
            onChange={(event) => onChange({ ...draft, method: event.target.value })}
          >
            {METHODS.map((method) => (
              <option key={method} value={method}>
                {method}
              </option>
            ))}
          </select>
        </label>
        <label className="field-url endpoint-url-field">
          <span className="sr-only">{t('url')}</span>
          <input
            type="text"
            data-field="url"
            aria-label={t('url')}
            value={draft.url}
            disabled={disabled}
            placeholder={t('urlPlaceholder')}
            onChange={(event) => onChange({ ...draft, url: event.target.value })}
          />
        </label>
      </div>
      <div className="endpoint-operation-sections">
        <section className="params-editor endpoint-editor-section">
          <div className="editor-section">
            <div className="editor-section-heading">{t('queryParamsSection')}</div>
            <KeyValueEditor
              rows={draft.query}
              onChange={(rows) => onChange({ ...draft, query: rows })}
              kind="query"
              nameLabel={t('paramName')}
              valueLabel={t('paramValue')}
              addLabel={t('addParam')}
              removeLabel={t('removeRow')}
              enabledLabel={t('enabled')}
            />
          </div>
          <div className="editor-section">
            <div className="editor-section-heading">{t('pathParamsSection')}</div>
            <KeyValueEditor
              rows={draft.pathParams}
              onChange={(rows) => onChange({ ...draft, pathParams: rows })}
              kind="pathParams"
              nameLabel={t('pathParamName')}
              valueLabel={t('pathParamValue')}
              addLabel={t('addPathParam')}
              removeLabel={t('removeRow')}
              enabledLabel={t('enabled')}
            />
          </div>
        </section>
        <section className="headers-editor endpoint-editor-section">
          <div className="editor-section-heading">{t('headers')}</div>
          <KeyValueEditor
            rows={draft.headers}
            onChange={(rows) => onChange({ ...draft, headers: rows })}
            kind="headers"
            nameLabel={t('headerName')}
            valueLabel={t('headerValue')}
            addLabel={t('addHeader')}
            removeLabel={t('removeRow')}
            enabledLabel={t('enabled')}
          />
        </section>
        <section className="endpoint-editor-section">
          <div className="editor-section-heading">{t('body')}</div>
          <EndpointBodyEditor draft={draft} disabled={disabled} t={t} onChange={onChange} />
        </section>
      </div>
    </div>
  );
}
