import {
  type KeyboardEvent as ReactKeyboardEvent,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from 'react';
import type { AuthConfig, EndpointDto, RequestDraft } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { SaveIcon } from '../../icons';
import { apiErrorText } from '../toast/errorMapping';
import { EndpointAuthPanel } from './EndpointAuthPanel';
import { EndpointExecutionPanel } from './EndpointExecutionPanel';
import { EndpointMetadataPanel, type EndpointMetadataPatch } from './EndpointMetadataPanel';
import { EndpointOperationPanel } from './EndpointOperationPanel';
import { EndpointScriptsPanel } from './EndpointScriptsPanel';
import { EndpointVariablesPanel } from './EndpointVariablesPanel';
import { endpointToRequestDraft, writeRequestDraftToEndpoint } from './endpointEditorModel';
import type {
  EndpointEditorSession,
  EndpointEditorSessionsController,
} from './useEndpointEditorSessions';

type EditorPanel = 'operation' | 'auth' | 'variables' | 'scripts' | 'execution' | 'metadata';

const PANELS: EditorPanel[] = [
  'operation',
  'auth',
  'variables',
  'scripts',
  'execution',
  'metadata',
];

function panelLabel(panel: EditorPanel, t: (key: MessageKey) => string): string {
  switch (panel) {
    case 'operation':
      return t('endpointPanelOperation');
    case 'auth':
      return t('endpointPanelAuth');
    case 'variables':
      return t('endpointPanelVariables');
    case 'scripts':
      return t('endpointPanelScripts');
    case 'execution':
      return t('endpointPanelExecution');
    case 'metadata':
      return t('endpointPanelMetadata');
  }
}

function applyMetadataPatch(endpoint: EndpointDto, patch: EndpointMetadataPatch): EndpointDto {
  const next: EndpointDto = { ...endpoint };
  if (patch.name !== undefined) next.name = patch.name;
  if (patch.path !== undefined) next.path = patch.path;
  if (patch.description !== undefined) {
    if (patch.description === null) delete next.description;
    else next.description = patch.description;
  }
  if (patch.tags !== undefined) next.tags = patch.tags;
  if (patch.params !== undefined) next.params = patch.params;
  if (patch.operationKey !== undefined) {
    if (patch.operationKey === null) {
      const { operationKey: _omit, ...metadata } = endpoint.metadata;
      next.metadata = metadata;
    } else {
      next.metadata = { ...endpoint.metadata, operationKey: patch.operationKey };
    }
  }
  return next;
}

interface Props {
  tabId: string;
  collectionId: string;
  endpointId: string;
  session: EndpointEditorSession | undefined;
  controller: EndpointEditorSessionsController;
  desktopReady: boolean;
  authConfigs: AuthConfig[];
  authPanelOpen: boolean;
  manageButtonRef: RefObject<HTMLButtonElement | null>;
  onToggleAuthPanel: (trigger: HTMLElement) => void;
  t: (key: MessageKey) => string;
}

/** Editable endpoint panel with auth/variables/scripts/execution/metadata subpanels. */
export function EndpointEditor({
  tabId,
  collectionId,
  endpointId,
  session,
  controller,
  desktopReady,
  authConfigs,
  authPanelOpen,
  manageButtonRef,
  onToggleAuthPanel,
  t,
}: Props) {
  const [activePanel, setActivePanel] = useState<EditorPanel>('operation');
  const [reloadConfirm, setReloadConfirm] = useState(false);
  const reloadTriggerRef = useRef<HTMLButtonElement | null>(null);
  const reloadCancelRef = useRef<HTMLButtonElement | null>(null);
  const reloadAcceptRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (reloadConfirm) reloadCancelRef.current?.focus();
  }, [reloadConfirm]);

  useEffect(() => {
    if (session === undefined && desktopReady) {
      controller.setMode(tabId, collectionId, endpointId, 'edit');
    }
  }, [controller, collectionId, desktopReady, endpointId, session, tabId]);

  const closeReloadConfirm = () => {
    setReloadConfirm(false);
    reloadTriggerRef.current?.focus();
  };
  const handleReloadDialogKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Escape') {
      event.preventDefault();
      closeReloadConfirm();
      return;
    }
    if (event.key !== 'Tab') return;
    const cancel = reloadCancelRef.current;
    const accept = reloadAcceptRef.current;
    if (cancel === null || accept === null) return;
    event.preventDefault();
    if (document.activeElement === cancel) accept.focus();
    else cancel.focus();
  };

  if (session === undefined || session.loadStatus === 'idle' || session.loadStatus === 'loading') {
    return (
      <section className="endpoint-editor endpoint-editor-state" aria-label={t('endpointLoading')}>
        <strong>{t('endpointLoading')}</strong>
      </section>
    );
  }

  if (session.loadStatus === 'error' || session.draft === null || session.baseline === null) {
    const error = session.loadError;
    return (
      <section
        className="endpoint-editor endpoint-editor-state"
        aria-label={t('endpointLoadError')}
      >
        <strong>{t('endpointLoadError')}</strong>
        {error !== null ? (
          <div className="endpoint-placeholder-error" role="alert">
            {error.message.length > 0 ? error.message : t('endpointLoadError')}
          </div>
        ) : null}
        <button
          type="button"
          className="outline-button small-button endpoint-retry-button"
          disabled={!desktopReady}
          onClick={() => controller.reload(tabId)}
        >
          {t('endpointReload')}
        </button>
      </section>
    );
  }

  const endpointDraft = session.draft;
  const baselineEndpoint = session.baseline.endpoint;
  const effective = session.baseline.effective;
  const requestDraft: RequestDraft = endpointToRequestDraft(endpointDraft);
  const disabled = !desktopReady || session.saving;
  const updateOperation = (next: RequestDraft) => {
    controller.updateDraft(tabId, (current) => writeRequestDraftToEndpoint(current, next));
  };
  const updateMetadata = (patch: EndpointMetadataPatch) => {
    controller.updateDraft(tabId, (current) => applyMetadataPatch(current, patch));
  };
  const method = endpointDraft.operation.extension.method.toUpperCase();
  const saveError = session.saveError;
  const conflict = saveError?.code === 'SAVE_CONFLICT';

  return (
    <section
      className="endpoint-editor"
      aria-label={t('endpointEditorTitle')}
      data-endpoint-id={endpointDraft.id}
      data-dirty={session.dirty ? 'true' : 'false'}
    >
      <header className="endpoint-editor-header">
        <div className="endpoint-editor-heading">
          <span className={`method-tag method-${method.toLowerCase()}`}>{method}</span>
          <strong className="endpoint-editor-name" title={endpointDraft.name}>
            {endpointDraft.name}
          </strong>
          <span className="endpoint-editor-revision">{endpointDraft.revision}</span>
        </div>
        <div className="endpoint-editor-actions">
          <span className={session.dirty ? 'dirty-badge is-dirty' : 'dirty-badge'}>
            {session.dirty ? <span className="dirty-dot" aria-hidden="true" /> : null}
            {session.dirty ? t('dirty') : t('saved')}
          </span>
          <button
            type="button"
            className="ghost-button save-button endpoint-save-button"
            aria-label={t('save')}
            disabled={!desktopReady || !session.dirty || session.saving}
            onClick={() => void controller.save(tabId)}
          >
            <SaveIcon className="icon-md" />
            <span>{session.saving ? t('saving') : t('save')}</span>
          </button>
        </div>
      </header>
      {saveError !== null ? (
        <div
          className={conflict ? 'endpoint-save-error is-conflict' : 'endpoint-save-error'}
          role="alert"
          data-error-code={saveError.code}
        >
          <div className="endpoint-save-error-body">
            <strong>
              {conflict
                ? t('endpointSaveConflict')
                : `${t('endpointSaveFailed')}: ${apiErrorText(saveError, t)}`}
            </strong>
            {saveError.fieldErrors.length > 0 ? (
              <ul className="endpoint-save-error-list">
                {saveError.fieldErrors.map((issue) => (
                  <li key={`${issue.field}-${issue.message}`}>
                    {issue.field}: {issue.message}
                  </li>
                ))}
              </ul>
            ) : null}
          </div>
          {conflict ? (
            <button
              type="button"
              ref={reloadTriggerRef}
              className="outline-button small-button endpoint-conflict-reload"
              disabled={session.saving}
              onClick={() => setReloadConfirm(true)}
            >
              {t('conflictReload')}
            </button>
          ) : null}
        </div>
      ) : null}
      <div className="endpoint-editor-tabs" role="tablist" aria-label={t('endpointEditorPanels')}>
        {PANELS.map((panel) => (
          <button
            key={panel}
            type="button"
            role="tab"
            aria-selected={activePanel === panel}
            className={activePanel === panel ? 'subtab subtab-active' : 'subtab'}
            onClick={() => setActivePanel(panel)}
          >
            {panelLabel(panel, t)}
          </button>
        ))}
      </div>
      <div className="endpoint-editor-body">
        {activePanel === 'operation' ? (
          <EndpointOperationPanel
            draft={requestDraft}
            disabled={disabled}
            t={t}
            onChange={updateOperation}
          />
        ) : null}
        {activePanel === 'auth' ? (
          <EndpointAuthPanel
            draft={requestDraft}
            savedEndpoint={baselineEndpoint}
            effective={effective}
            configs={authConfigs}
            panelOpen={authPanelOpen}
            manageButtonRef={manageButtonRef}
            onTogglePanel={onToggleAuthPanel}
            disabled={disabled}
            t={t}
            onChange={updateOperation}
          />
        ) : null}
        {activePanel === 'variables' ? (
          <EndpointVariablesPanel
            draft={requestDraft}
            disabled={disabled}
            t={t}
            onChange={updateOperation}
          />
        ) : null}
        {activePanel === 'scripts' ? (
          <EndpointScriptsPanel
            draft={requestDraft}
            disabled={disabled}
            t={t}
            onChange={updateOperation}
          />
        ) : null}
        {activePanel === 'execution' ? (
          <EndpointExecutionPanel
            draft={requestDraft}
            effectiveTimeoutMs={effective.execution.timeoutMs}
            disabled={disabled}
            t={t}
            onChange={updateOperation}
          />
        ) : null}
        {activePanel === 'metadata' ? (
          <EndpointMetadataPanel
            key={`${endpointDraft.id}:${endpointDraft.revision}`}
            endpoint={endpointDraft}
            disabled={disabled}
            t={t}
            onPatch={updateMetadata}
          />
        ) : null}
      </div>
      {reloadConfirm ? (
        <div className="tree-dialog-backdrop endpoint-reload-confirm-backdrop">
          <div
            className="tree-dialog endpoint-reload-confirm"
            role="alertdialog"
            aria-modal="true"
            aria-label={t('conflictConfirmPrompt')}
            onKeyDown={handleReloadDialogKeyDown}
          >
            <strong className="tree-dialog-title">{t('conflictConfirmPrompt')}</strong>
            <div className="tree-dialog-actions">
              <button
                type="button"
                ref={reloadCancelRef}
                className="outline-button small-button"
                onClick={closeReloadConfirm}
              >
                {t('conflictKeepDraft')}
              </button>
              <button
                type="button"
                ref={reloadAcceptRef}
                className="outline-button small-button toast-danger-action"
                onClick={() => {
                  setReloadConfirm(false);
                  controller.reload(tabId);
                }}
              >
                {t('conflictConfirmReload')}
              </button>
            </div>
          </div>
        </div>
      ) : null}
    </section>
  );
}
