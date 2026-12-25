import type { MessageKey } from '../../i18n';
import type { ResponseMapEntryDraft } from './responseMapEditorModel';

interface Props {
  index: number;
  entry: ResponseMapEntryDraft;
  disabled: boolean;
  canRemove: boolean;
  t: (key: MessageKey) => string;
  onChange: (patch: Partial<ResponseMapEntryDraft>) => void;
  onRemove: () => void;
}

/** One ResponseMap entry: status text plus JSON Schema / examples textareas. */
export function ResponseMapEntryEditor({
  index,
  entry,
  disabled,
  canRemove,
  t,
  onChange,
  onRemove,
}: Props) {
  const suffix = String(index + 1);
  return (
    <fieldset className="response-map-entry" data-entry-index={index}>
      <legend>
        {t('responseMapEntryLabel')} {suffix}
      </legend>
      <label className="response-map-editor-field">
        <span>{t('responseMapFieldStatus')}</span>
        <input
          type="text"
          aria-label={`${t('responseMapFieldStatus')} ${suffix}`}
          value={entry.statusCodeText}
          disabled={disabled}
          onChange={(event) => onChange({ statusCodeText: event.target.value })}
        />
      </label>
      <label className="response-map-editor-field">
        <span>{t('datamodelFieldDescription')}</span>
        <input
          type="text"
          aria-label={`${t('datamodelFieldDescription')} ${suffix}`}
          value={entry.description}
          disabled={disabled}
          onChange={(event) => onChange({ description: event.target.value })}
        />
      </label>
      <label className="response-map-editor-field">
        <span>{t('responseMapFieldHeaders')}</span>
        <textarea
          aria-label={`${t('responseMapFieldHeaders')} ${suffix}`}
          value={entry.headersSchemaText}
          disabled={disabled}
          spellCheck={false}
          onChange={(event) => onChange({ headersSchemaText: event.target.value })}
        />
      </label>
      <label className="response-map-editor-field">
        <span>{t('responseMapFieldBody')}</span>
        <textarea
          aria-label={`${t('responseMapFieldBody')} ${suffix}`}
          value={entry.bodySchemaText}
          disabled={disabled}
          spellCheck={false}
          onChange={(event) => onChange({ bodySchemaText: event.target.value })}
        />
      </label>
      <label className="response-map-editor-field">
        <span>{t('datamodelFieldExamples')}</span>
        <textarea
          aria-label={`${t('datamodelFieldExamples')} ${suffix}`}
          value={entry.examplesText}
          disabled={disabled}
          spellCheck={false}
          onChange={(event) => onChange({ examplesText: event.target.value })}
        />
      </label>
      <button
        type="button"
        className="outline-button small-button response-map-remove-entry"
        disabled={disabled || !canRemove}
        onClick={onRemove}
      >
        {t('responseMapRemoveEntry')}
      </button>
    </fieldset>
  );
}
