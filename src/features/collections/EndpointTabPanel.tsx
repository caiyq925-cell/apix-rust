import type { MessageKey } from '../../i18n';
import type { AuthController } from '../auth/useAuthController';
import { EndpointEditor } from './EndpointEditor';
import { EndpointPlaceholder } from './EndpointPlaceholder';
import type { EndpointTabRef } from './endpointTreeModel';
import type { EndpointEditorSessionsController } from './useEndpointEditorSessions';

interface Props {
  tabId: string;
  endpointTab: EndpointTabRef;
  controller: EndpointEditorSessionsController;
  desktopReady: boolean;
  auth: AuthController;
  t: (key: MessageKey) => string;
}

/** Endpoint tab content: S3 read-only placeholder by default, editable panel in edit mode. */
export function EndpointTabPanel({ tabId, endpointTab, controller, desktopReady, auth, t }: Props) {
  const { collectionId, endpointId } = endpointTab;
  const session = controller.getSession(tabId);
  const mode = session?.mode ?? 'readonly';
  const editing = mode === 'edit';
  return (
    <div className="endpoint-tab-panel" data-endpoint-mode={mode}>
      <div className="endpoint-mode-bar">
        <span className="endpoint-mode-caption">{t('endpointEditorModeLabel')}</span>
        {/* biome-ignore lint/a11y/useSemanticElements: compact segmented control reuses button styles */}
        <div
          className="endpoint-mode-switch"
          role="group"
          aria-label={t('endpointEditorModeLabel')}
        >
          <button
            type="button"
            className={
              editing
                ? 'outline-button small-button endpoint-mode-button'
                : 'outline-button small-button endpoint-mode-button is-active'
            }
            aria-pressed={!editing}
            onClick={() => controller.setMode(tabId, collectionId, endpointId, 'readonly')}
          >
            {t('endpointReadOnlyMode')}
          </button>
          <button
            type="button"
            className={
              editing
                ? 'outline-button small-button endpoint-mode-button is-active'
                : 'outline-button small-button endpoint-mode-button'
            }
            aria-pressed={editing}
            disabled={!desktopReady}
            onClick={() => controller.setMode(tabId, collectionId, endpointId, 'edit')}
          >
            {t('endpointEditMode')}
          </button>
        </div>
      </div>
      {editing ? (
        <EndpointEditor
          tabId={tabId}
          collectionId={collectionId}
          endpointId={endpointId}
          session={session}
          controller={controller}
          desktopReady={desktopReady}
          authConfigs={auth.configs}
          authPanelOpen={auth.panelOpen}
          manageButtonRef={auth.manageButtonRef}
          onToggleAuthPanel={(trigger) => auth.togglePanel(trigger)}
          t={t}
        />
      ) : (
        <EndpointPlaceholder
          tabId={tabId}
          collectionId={collectionId}
          endpointId={endpointId}
          desktopReady={desktopReady}
          t={t}
          authConfigs={auth.configs}
        />
      )}
    </div>
  );
}
