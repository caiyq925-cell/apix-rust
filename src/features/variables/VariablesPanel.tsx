import type { RefObject } from 'react';
import type { Environment, KeyValue } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { CloseIcon } from '../../icons';
import { EffectiveVariablesSummary } from './EffectiveVariablesSummary';
import type { VariablesScope } from './model';
import { PlainScopePane } from './PlainScopePane';
import { PlainVariableEditor } from './PlainVariableEditor';
import { VariablesScopeTabs } from './VariablesScopeTabs';
import type { CollectionVariablesView, PlainVariablesView } from './types';

interface Props {
  t: (key: MessageKey) => string;
  desktopReady: boolean;
  activeScope: VariablesScope;
  onScopeChange: (scope: VariablesScope, trigger: HTMLElement) => void;
  onClose: () => void;
  onPanelKeyDown: (event: React.KeyboardEvent<HTMLDivElement>) => void;
  closeButtonRef: RefObject<HTMLButtonElement | null>;
  environment: Environment | null;
  onManageEnvironment: (trigger: HTMLElement) => void;
  requestVariables: KeyValue[];
  onRequestVariablesChange: (rows: KeyValue[]) => void;
  temporaryVariables: KeyValue[];
  onTemporaryVariablesChange: (rows: KeyValue[]) => void;
  onClearTemporaryVariables: () => void;
  globals: PlainVariablesView;
  onGlobalsChange: (rows: KeyValue[]) => void;
  onGlobalsSave: () => void;
  onGlobalsRevert: () => void;
  onGlobalsReload: () => void;
  collection: CollectionVariablesView;
  onCollectionChange: (rows: KeyValue[]) => void;
  onCollectionSave: () => void;
  onCollectionRevert: () => void;
  onCollectionReload: () => void;
  onCopyReference: (reference: string) => void;
}

export function VariablesPanel({
  t,
  desktopReady,
  activeScope,
  onScopeChange,
  onClose,
  onPanelKeyDown,
  closeButtonRef,
  environment,
  onManageEnvironment,
  requestVariables,
  onRequestVariablesChange,
  temporaryVariables,
  onTemporaryVariablesChange,
  onClearTemporaryVariables,
  globals,
  onGlobalsChange,
  onGlobalsSave,
  onGlobalsRevert,
  onGlobalsReload,
  collection,
  onCollectionChange,
  onCollectionSave,
  onCollectionRevert,
  onCollectionReload,
  onCopyReference,
}: Props) {
  const commonEditorLabels = {
    nameLabel: t('variableName'),
    valueLabel: t('variableValue'),
    addLabel: t('variablesAdd'),
    removeLabel: t('removeRow'),
    enabledLabel: t('enabled'),
  };
  return (
    <div
      id="variables-panel"
      className="variables-panel"
      role="dialog"
      aria-label={t('variablesPanelTitle')}
      onKeyDown={onPanelKeyDown}
    >
      <div className="variables-panel-header">
        <strong>{t('variablesPanelTitle')}</strong>
        <button
          type="button"
          ref={closeButtonRef}
          className="icon-button variables-panel-close"
          aria-label={t('variablesPanelClose')}
          title={t('variablesPanelClose')}
          onClick={onClose}
        >
          <CloseIcon className="icon-md" />
        </button>
      </div>
      <div className="variables-environment-summary">
        <div className="variables-environment-info">
          <span className="variables-environment-label">{t('variablesEnvironmentTitle')}</span>
          <strong title={environment?.name ?? t('variablesEnvironmentNone')}>
            {environment?.name ?? t('variablesEnvironmentNone')}
          </strong>
          {environment !== null ? (
            <span className="variables-environment-count">
              {environment.variables.length} {t('variablesEnvironmentSummary')}
            </span>
          ) : null}
        </div>
        <button
          type="button"
          className="outline-button small-button variables-manage-environment-button"
          disabled={!desktopReady}
          onClick={(event) => onManageEnvironment(event.currentTarget)}
        >
          {t('variablesManageEnvironment')}
        </button>
      </div>
      <VariablesScopeTabs
        t={t}
        activeScope={activeScope}
        globalsDirty={globals.dirty}
        collectionDirty={collection.dirty}
        onScopeChange={onScopeChange}
      />
      {activeScope === 'globals' ? (
        <PlainScopePane
          t={t}
          desktopReady={desktopReady}
          scope="globals"
          view={globals}
          collectionId={collection.collectionId}
          collectionName={collection.collectionName}
          onChange={onGlobalsChange}
          onSave={onGlobalsSave}
          onRevert={onGlobalsRevert}
          onReload={onGlobalsReload}
          commonEditorLabels={commonEditorLabels}
        />
      ) : null}
      {activeScope === 'collection' ? (
        <PlainScopePane
          t={t}
          desktopReady={desktopReady}
          scope="collection"
          view={collection}
          collectionId={collection.collectionId}
          collectionName={collection.collectionName}
          onChange={onCollectionChange}
          onSave={onCollectionSave}
          onRevert={onCollectionRevert}
          onReload={onCollectionReload}
          commonEditorLabels={commonEditorLabels}
        />
      ) : null}
      {activeScope === 'request' ? (
        <div
          id="variables-scope-request"
          className="variables-scope-pane"
          role="tabpanel"
          aria-labelledby="variables-tab-request"
        >
          <div className="variables-scope-heading">
            <div className="variables-scope-title">
              <strong>{t('variablesScopeRequest')}</strong>
              <span className="variables-scope-hint">{t('variablesScopeRequestHint')}</span>
            </div>
            <span className="variables-note">{t('variablesRequestSavesWithRequest')}</span>
          </div>
          {requestVariables.length === 0 ? (
            <div className="variables-empty">
              <strong>{t('variablesEmptyRequestTitle')}</strong>
              <p>{t('variablesEmptyRequestHint')}</p>
            </div>
          ) : null}
          <PlainVariableEditor
            kind="requestVariables"
            rows={requestVariables}
            onChange={onRequestVariablesChange}
            disabled={!desktopReady}
            {...commonEditorLabels}
          />
        </div>
      ) : null}
      {activeScope === 'temporary' ? (
        <div
          id="variables-scope-temporary"
          className="variables-scope-pane"
          role="tabpanel"
          aria-labelledby="variables-tab-temporary"
        >
          <div className="variables-scope-heading">
            <div className="variables-scope-title">
              <strong>{t('variablesScopeTemporary')}</strong>
              <span className="variables-scope-hint">{t('variablesScopeTemporaryHint')}</span>
            </div>
          </div>
          <div className="variables-actions">
            <button
              type="button"
              className="outline-button small-button variables-clear-temporary-button"
              disabled={!desktopReady || temporaryVariables.length === 0}
              onClick={onClearTemporaryVariables}
            >
              {t('variablesTemporaryClear')}
            </button>
          </div>
          {temporaryVariables.length === 0 ? (
            <div className="variables-empty">
              <strong>{t('variablesEmptyTemporaryTitle')}</strong>
              <p>{t('variablesEmptyTemporaryHint')}</p>
            </div>
          ) : null}
          <PlainVariableEditor
            kind="temporaryVariables"
            rows={temporaryVariables}
            onChange={onTemporaryVariablesChange}
            disabled={!desktopReady}
            {...commonEditorLabels}
          />
        </div>
      ) : null}
      <EffectiveVariablesSummary
        t={t}
        environment={environment}
        requestVariables={requestVariables}
        collectionVariables={collection.variables}
        globalsVariables={globals.variables}
        temporaryVariables={temporaryVariables}
        onCopyReference={onCopyReference}
      />
    </div>
  );
}
