import { useState } from 'react';
import type { EndpointDto, KeyValue } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { KeyValueEditor } from '../../components/KeyValueEditor';

export interface EndpointMetadataPatch {
  name?: string;
  path?: string;
  description?: string | null;
  tags?: string[];
  params?: KeyValue[];
  operationKey?: string | null;
}

interface Props {
  endpoint: EndpointDto;
  disabled: boolean;
  t: (key: MessageKey) => string;
  onPatch: (patch: EndpointMetadataPatch) => void;
}

/** Edits endpoint metadata: name/path/description/tags/params/operationKey; keeps audit fields. */
export function EndpointMetadataPanel({ endpoint, disabled, t, onPatch }: Props) {
  const [tagsText, setTagsText] = useState(() => endpoint.tags.join('\n'));
  const metadata = endpoint.metadata;
  const sourceText =
    metadata.source !== undefined ? `${metadata.source.kind} · ${metadata.source.key}` : null;
  const auditRows: Array<[string, string]> = [];
  if (sourceText !== null) auditRows.push([t('endpointMetaSource'), sourceText]);
  if (metadata.createdAt !== undefined) {
    auditRows.push([t('endpointMetaCreatedAt'), metadata.createdAt]);
  }
  if (metadata.updatedAt !== undefined) {
    auditRows.push([t('endpointMetaUpdatedAt'), metadata.updatedAt]);
  }
  if (metadata.updatedBy !== undefined) {
    auditRows.push([t('endpointMetaUpdatedBy'), metadata.updatedBy]);
  }

  return (
    <div className="endpoint-metadata-panel">
      <div className="endpoint-form-grid">
        <label className="endpoint-form-field">
          <span>{t('endpointFieldName')}</span>
          <input
            type="text"
            data-field="endpoint-name"
            aria-label={t('endpointFieldName')}
            value={endpoint.name}
            disabled={disabled}
            maxLength={128}
            onChange={(event) => onPatch({ name: event.target.value })}
          />
        </label>
        <label className="endpoint-form-field">
          <span>{t('endpointFieldProtocol')}</span>
          <input
            type="text"
            aria-label={t('endpointFieldProtocol')}
            value={endpoint.protocol}
            disabled
            readOnly
          />
        </label>
        <label className="endpoint-form-field endpoint-form-field-wide">
          <span>{t('endpointFieldPath')}</span>
          <input
            type="text"
            data-field="endpoint-path"
            aria-label={t('endpointFieldPath')}
            value={endpoint.path}
            disabled={disabled}
            onChange={(event) => onPatch({ path: event.target.value })}
          />
        </label>
        <label className="endpoint-form-field endpoint-form-field-wide">
          <span>{t('endpointDescription')}</span>
          <textarea
            data-field="endpoint-description"
            aria-label={t('endpointDescription')}
            className="endpoint-description-input"
            value={endpoint.description ?? ''}
            disabled={disabled}
            spellCheck={false}
            onChange={(event) =>
              onPatch({ description: event.target.value === '' ? null : event.target.value })
            }
          />
        </label>
        <label className="endpoint-form-field">
          <span>{t('endpointOperationKey')}</span>
          <input
            type="text"
            data-field="endpoint-operation-key"
            aria-label={t('endpointOperationKey')}
            value={metadata.operationKey ?? ''}
            disabled={disabled}
            onChange={(event) =>
              onPatch({ operationKey: event.target.value === '' ? null : event.target.value })
            }
          />
        </label>
        <label className="endpoint-form-field">
          <span>{t('endpointTags')}</span>
          <textarea
            data-field="endpoint-tags"
            aria-label={t('endpointTags')}
            className="endpoint-tags-input"
            value={tagsText}
            disabled={disabled}
            spellCheck={false}
            placeholder={t('endpointTagsHint')}
            onChange={(event) => {
              const raw = event.target.value;
              setTagsText(raw);
              const tags = raw
                .split(/[\n,]/)
                .map((tag) => tag.trim())
                .filter((tag) => tag.length > 0);
              onPatch({ tags });
            }}
          />
        </label>
      </div>
      {auditRows.length > 0 ? (
        <dl className="endpoint-meta-audit">
          {auditRows.map(([label, value]) => (
            <div className="endpoint-meta-audit-row" key={label}>
              <dt>{label}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      ) : null}
      <section className="endpoint-params-section">
        <div className="editor-section-heading">{t('endpointParams')}</div>
        <KeyValueEditor
          rows={endpoint.params}
          onChange={(rows) => onPatch({ params: rows })}
          kind="endpoint-params"
          nameLabel={t('pathParamName')}
          valueLabel={t('pathParamValue')}
          addLabel={t('addPathParam')}
          removeLabel={t('removeRow')}
          enabledLabel={t('enabled')}
        />
      </section>
    </div>
  );
}
