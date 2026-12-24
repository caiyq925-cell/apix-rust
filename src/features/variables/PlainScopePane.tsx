import type { KeyValue } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { PlainVariableEditor } from './PlainVariableEditor';
import type { PlainVariablesView } from './types';

interface Props {
  t: (key: MessageKey) => string;
  desktopReady: boolean;
  scope: 'globals' | 'collection';
  view: PlainVariablesView;
  collectionId: string | null;
  collectionName: string | null;
  onChange: (rows: KeyValue[]) => void;
  onSave: () => void;
  onRevert: () => void;
  onReload: () => void;
  commonEditorLabels: {
    nameLabel: string;
    valueLabel: string;
    addLabel: string;
    removeLabel: string;
    enabledLabel: string;
  };
}

export function PlainScopePane({
  t,
  desktopReady,
  scope,
  view,
  collectionId,
  collectionName,
  onChange,
  onSave,
  onRevert,
  onReload,
  commonEditorLabels,
}: Props) {
  const isCollection = scope === 'collection';
  const disabledEditor = !desktopReady || view.saving || view.loading;
  const emptyTitle = isCollection
    ? t('variablesEmptyCollectionTitle')
    : t('variablesEmptyGlobalsTitle');
  const emptyHint = isCollection
    ? t('variablesEmptyCollectionHint')
    : t('variablesEmptyGlobalsHint');
  return (
    <div
      id={`variables-scope-${scope}`}
      className="variables-scope-pane"
      role="tabpanel"
      aria-labelledby={`variables-tab-${scope}`}
    >
      <div className="variables-scope-heading">
        <div className="variables-scope-title">
          <strong>
            {isCollection
              ? `${t('variablesScopeCollection')}${collectionName ? ` · ${collectionName}` : ''}`
              : t('variablesScopeGlobals')}
          </strong>
          <span className="variables-scope-hint">
            {isCollection ? t('variablesScopeCollectionHint') : t('variablesScopeGlobalsHint')}
          </span>
        </div>
        <span
          className={
            view.dirty
              ? 'dirty-badge is-dirty variables-dirty-badge'
              : 'dirty-badge variables-dirty-badge'
          }
        >
          {view.dirty ? t('variablesUnsaved') : t('variablesSaved')}
        </span>
      </div>
      <div className="variables-actions">
        <button
          type="button"
          className="outline-button small-button variables-save-button"
          disabled={!desktopReady || !view.dirty || view.saving || view.loading}
          onClick={onSave}
        >
          {view.saving ? t('variablesSaving') : t('variablesSave')}
        </button>
        <button
          type="button"
          className="outline-button small-button variables-revert-button"
          disabled={!view.dirty || view.saving || view.loading}
          onClick={onRevert}
        >
          {t('variablesRevert')}
        </button>
        {view.conflict ? (
          <button
            type="button"
            className="outline-button small-button variables-reload-button"
            disabled={view.saving || view.loading}
            onClick={onReload}
          >
            {t('variablesReload')}
          </button>
        ) : null}
      </div>
      {isCollection && collectionId === null ? (
        <div className="variables-empty">
          <strong>{t('variablesCollectionMissing')}</strong>
        </div>
      ) : view.loading ? (
        <div className="variables-loading">{t('loading')}</div>
      ) : (
        <>
          {view.variables.length === 0 ? (
            <div className="variables-empty">
              <strong>{emptyTitle}</strong>
              <p>{emptyHint}</p>
            </div>
          ) : null}
          <PlainVariableEditor
            kind={scope}
            rows={view.variables}
            onChange={onChange}
            disabled={disabledEditor}
            {...commonEditorLabels}
          />
        </>
      )}
    </div>
  );
}
