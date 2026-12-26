import { useState } from 'react';
import type { MessageKey } from '../../i18n';
import { SaveIcon } from '../../icons';
import { responseMapBodyRefIds, responseMapStatusCodes } from './datamodelPlaceholderModel';
import { EndpointConfirmToast } from './EndpointConfirmToast';
import { EndpointResponseValidationPanel } from './EndpointResponseValidationPanel';
import { ResponseMapConflictToast } from './ResponseMapConflictToast';
import { ResponseMapEntryEditor } from './ResponseMapEntryEditor';
import { summaryFromDraft } from './responseMapEditorModel';
import { useResponseMapEditorSession } from './useResponseMapEditorSession';

interface Props {
  tabId: string;
  collectionId: string;
  endpointId: string;
  desktopReady: boolean;
  t: (key: MessageKey) => string;
}

/** ResponseMap write surface on the Endpoint read-only placeholder. */
export function EndpointResponseMapPanel({
  tabId,
  collectionId,
  endpointId,
  desktopReady,
  t,
}: Props) {
  const { session, updateEntry, addEntry, removeEntry, create, save, reloadLatest, remove } =
    useResponseMapEditorSession(tabId, collectionId, endpointId, desktopReady);
  const [deleteOpen, setDeleteOpen] = useState(false);

  if (session.loadStatus === 'loading') {
    return (
      <div className="endpoint-response-map" data-response-map="loading">
        {t('responseMapLoading')}
      </div>
    );
  }
  if (session.loadStatus === 'error') {
    return (
      <div className="endpoint-response-map" data-response-map="error" role="alert">
        {session.loadError !== null && session.loadError.message.length > 0
          ? session.loadError.message
          : t('responseMapLoadError')}
      </div>
    );
  }
  if (session.loadStatus === 'unbound') {
    return (
      <div className="endpoint-response-map" data-response-map="unbound">
        <p>{t('responseMapUnbound')}</p>
        <button
          type="button"
          className="outline-button small-button response-map-create-button"
          disabled={!desktopReady || session.saving}
          onClick={() => void create()}
        >
          {t('responseMapNew')}
        </button>
      </div>
    );
  }
  if (session.draft === null || session.baseline === null) {
    return (
      <div className="endpoint-response-map" data-response-map="loading">
        {t('responseMapLoading')}
      </div>
    );
  }

  const draftSummary = summaryFromDraft(session.draft);
  const statuses = draftSummary?.statuses ?? responseMapStatusCodes(session.baseline);
  const bodyRefs = draftSummary?.bodyRefs ?? responseMapBodyRefIds(session.baseline);
  const disabled = !desktopReady || session.saving;

  return (
    <div
      className="endpoint-response-map response-map-editor"
      data-response-map="ready"
      data-dirty={session.dirty ? 'true' : 'false'}
    >
      <dl className="endpoint-placeholder-fields">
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
      <div className="response-map-editor-actions">
        <span className={session.dirty ? 'dirty-badge is-dirty' : 'dirty-badge'}>
          {session.dirty ? <span className="dirty-dot" aria-hidden="true" /> : null}
          {session.dirty ? t('dirty') : t('saved')}
        </span>
        <button
          type="button"
          className="ghost-button save-button response-map-save-button"
          aria-label={t('save')}
          disabled={disabled || !session.dirty}
          onClick={() => void save()}
        >
          <SaveIcon className="icon-md" />
          <span>{session.saving ? t('saving') : t('save')}</span>
        </button>
        <button
          type="button"
          className="outline-button small-button response-map-delete-button"
          disabled={disabled}
          onClick={() => setDeleteOpen(true)}
        >
          {t('responseMapDelete')}
        </button>
      </div>
      {session.draft.entries.map((entry, index) => (
        <ResponseMapEntryEditor
          key={entry.id}
          index={index}
          entry={entry}
          disabled={disabled}
          canRemove={session.draft !== null && session.draft.entries.length > 1}
          t={t}
          onChange={(patch) => updateEntry(index, patch)}
          onRemove={() => removeEntry(index)}
        />
      ))}
      <button
        type="button"
        className="outline-button small-button response-map-add-entry"
        disabled={disabled}
        onClick={addEntry}
      >
        {t('responseMapAddEntry')}
      </button>
      <EndpointResponseValidationPanel
        key={session.baseline.revision}
        collectionId={collectionId}
        endpointId={endpointId}
        initialStatusCode={session.baseline.responses[0]?.statusCode[0] ?? 200}
        disabled={session.dirty}
        desktopReady={desktopReady}
        t={t}
      />
      {session.conflict ? <ResponseMapConflictToast t={t} onReload={reloadLatest} /> : null}
      {deleteOpen ? (
        <EndpointConfirmToast
          dialogLabel={t('responseMapDeletePrompt')}
          name={session.baseline.endpointId}
          cancelLabel={t('responseMapDeleteCancel')}
          confirmLabel={t('responseMapDeleteConfirm')}
          onCancel={() => setDeleteOpen(false)}
          onConfirm={() => {
            setDeleteOpen(false);
            void remove();
          }}
        />
      ) : null}
    </div>
  );
}
