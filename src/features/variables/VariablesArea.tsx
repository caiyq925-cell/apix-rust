import type { Environment, KeyValue } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import type { VariablesController } from './useVariablesController';
import { VariablesPanel } from './VariablesPanel';

interface Props {
  t: (key: MessageKey) => string;
  desktopReady: boolean;
  controller: VariablesController;
  environment: Environment | null;
  requestVariables: KeyValue[];
  onRequestVariablesChange: (rows: KeyValue[]) => void;
}

export function VariablesArea({
  t,
  desktopReady,
  controller,
  environment,
  requestVariables,
  onRequestVariablesChange,
}: Props) {
  const dirty = controller.globals.state.dirty || controller.collection.dirty;
  return (
    <div className="variables-area">
      <button
        type="button"
        ref={controller.panelButtonRef}
        className={
          dirty
            ? 'outline-button small-button variables-toggle-button is-dirty'
            : 'outline-button small-button variables-toggle-button'
        }
        disabled={!desktopReady}
        aria-expanded={controller.panelOpen}
        aria-controls="variables-panel"
        aria-label={t('variables')}
        title={t('variables')}
        onClick={(event) => controller.togglePanel(event.currentTarget)}
      >
        {t('variables')}
      </button>
      {controller.panelOpen ? (
        <VariablesPanel
          t={t}
          desktopReady={desktopReady}
          activeScope={controller.activeScope}
          onScopeChange={controller.handleScopeChange}
          onClose={controller.requestClosePanel}
          onPanelKeyDown={controller.handlePanelKeyDown}
          closeButtonRef={controller.panelCloseRef}
          environment={environment}
          onManageEnvironment={controller.handleManageEnvironment}
          requestVariables={requestVariables}
          onRequestVariablesChange={onRequestVariablesChange}
          temporaryVariables={controller.temporaryVariables}
          onTemporaryVariablesChange={controller.changeTemporaryVariables}
          onClearTemporaryVariables={controller.clearTemporaryVariables}
          globals={controller.globals.state}
          onGlobalsChange={controller.globals.change}
          onGlobalsSave={() => void controller.globals.save()}
          onGlobalsRevert={controller.globals.revert}
          onGlobalsReload={controller.globals.reload}
          collection={controller.collection}
          onCollectionChange={controller.collection.change}
          onCollectionSave={() => void controller.collection.save()}
          onCollectionRevert={controller.collection.revert}
          onCollectionReload={controller.collection.reload}
          onCopyReference={controller.copyReference}
        />
      ) : null}
    </div>
  );
}
