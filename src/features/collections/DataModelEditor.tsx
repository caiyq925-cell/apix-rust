import { useState } from 'react';
import type { MessageKey } from '../../i18n';
import { SaveIcon } from '../../icons';
import { parseSchemaText } from './datamodelEditorModel';
import { collectSchemaRefIds } from './datamodelPlaceholderModel';
import { DataModelConflictToast } from './DataModelConflictToast';
import { EndpointConfirmToast } from './EndpointConfirmToast';
import { useDataModelEditorSession } from './useDataModelEditorSession';

interface Props {
  tabId: string;
  collectionId: string;
  datamodelId: string;
  desktopReady: boolean;
  t: (key: MessageKey) => string;
}

/** Editable DataModel detail: name, description, JSON Schema text, examples and delete. */
export function DataModelEditor({ tabId, collectionId, datamodelId, desktopReady, t }: Props) {
  const { session, updateDraft, save, reloadLatest, remove } = useDataModelEditorSession(
    tabId,
    collectionId,
    datamodelId,
    desktopReady,
  );
  const [deleteOpen, setDeleteOpen] = useState(false);

  if (session.loadStatus === 'loading' || session.draft === null || session.baseline === null) {
    if (session.loadStatus === 'error') {
      return (
        <section className="datamodel-editor" aria-label={t('datamodelLoadError')}>
          <strong>{t('datamodelLoadError')}</strong>
          <div className="datamodel-placeholder-error" role="alert">
            {session.loadError !== null && session.loadError.message.length > 0
              ? session.loadError.message
              : t('datamodelLoadError')}
          </div>
        </section>
      );
    }
    return (
      <section className="datamodel-editor" aria-label={t('datamodelLoading')}>
        <strong>{t('datamodelLoading')}</strong>
      </section>
    );
  }

  const draft = session.draft;
  const parsedSchema = parseSchemaText(draft.schemaText);
  const refIds = parsedSchema === null ? [] : collectSchemaRefIds(parsedSchema);
  const disabled = !desktopReady || session.saving;

  return (
    <section
      className="datamodel-editor"
      aria-label={t('datamodelEditorTitle')}
      data-datamodel-id={session.baseline.id}
      data-dirty={session.dirty ? 'true' : 'false'}
    >
      <header className="datamodel-editor-header">
        <div className="datamodel-editor-heading">
          <strong className="datamodel-editor-name" title={draft.name}>
            {draft.name}
          </strong>
          <span className="endpoint-v2-badge">{t('datamodelBadge')}</span>
          <span className="datamodel-editor-revision">{session.baseline.revision}</span>
        </div>
        <div className="datamodel-editor-actions">
          <span className={session.dirty ? 'dirty-badge is-dirty' : 'dirty-badge'}>
            {session.dirty ? <span className="dirty-dot" aria-hidden="true" /> : null}
            {session.dirty ? t('dirty') : t('saved')}
          </span>
          <button
            type="button"
            className="ghost-button save-button datamodel-save-button"
            aria-label={t('save')}
            disabled={disabled || !session.dirty}
            onClick={() => void save()}
          >
            <SaveIcon className="icon-md" />
            <span>{session.saving ? t('saving') : t('save')}</span>
          </button>
          <button
            type="button"
            className="outline-button small-button datamodel-delete-button"
            disabled={disabled}
            onClick={() => setDeleteOpen(true)}
          >
            {t('datamodelDelete')}
          </button>
        </div>
      </header>
      <div className="datamodel-editor-body">
        <label className="datamodel-editor-field">
          <span>{t('endpointFieldName')}</span>
          <input
            type="text"
            aria-label={t('endpointFieldName')}
            value={draft.name}
            maxLength={128}
            disabled={disabled}
            onChange={(event) => updateDraft({ name: event.target.value })}
          />
        </label>
        <label className="datamodel-editor-field">
          <span>{t('datamodelFieldDescription')}</span>
          <input
            type="text"
            aria-label={t('datamodelFieldDescription')}
            value={draft.description}
            disabled={disabled}
            onChange={(event) => updateDraft({ description: event.target.value })}
          />
        </label>
        <label className="datamodel-editor-field">
          <span>{t('datamodelFieldSchema')}</span>
          <textarea
            aria-label={t('datamodelFieldSchema')}
            value={draft.schemaText}
            disabled={disabled}
            spellCheck={false}
            onChange={(event) => updateDraft({ schemaText: event.target.value })}
          />
        </label>
        <p className="datamodel-editor-refs" data-field="refs">
          {t('datamodelFieldRefs')}:{' '}
          {refIds.length === 0 ? t('datamodelNoRefs') : refIds.join(', ')}
        </p>
        <label className="datamodel-editor-field">
          <span>{t('datamodelFieldExamples')}</span>
          <textarea
            aria-label={t('datamodelFieldExamples')}
            value={draft.examplesText}
            disabled={disabled}
            spellCheck={false}
            onChange={(event) => updateDraft({ examplesText: event.target.value })}
          />
        </label>
      </div>
      {session.conflict ? <DataModelConflictToast t={t} onReload={reloadLatest} /> : null}
      {deleteOpen ? (
        <EndpointConfirmToast
          dialogLabel={t('datamodelDeletePrompt')}
          name={session.baseline.name}
          cancelLabel={t('datamodelDeleteCancel')}
          confirmLabel={t('datamodelDeleteConfirm')}
          onCancel={() => setDeleteOpen(false)}
          onConfirm={() => {
            setDeleteOpen(false);
            void remove();
          }}
        />
      ) : null}
    </section>
  );
}
