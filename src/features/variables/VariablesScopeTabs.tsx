import type { MessageKey } from '../../i18n';
import type { VariablesScope } from './model';

interface Props {
  t: (key: MessageKey) => string;
  activeScope: VariablesScope;
  globalsDirty: boolean;
  collectionDirty: boolean;
  onScopeChange: (scope: VariablesScope, trigger: HTMLElement) => void;
}

const SCOPES = ['globals', 'collection', 'request', 'temporary'] as const;

function scopeLabel(scope: VariablesScope, t: (key: MessageKey) => string): string {
  switch (scope) {
    case 'globals':
      return t('variablesScopeGlobals');
    case 'collection':
      return t('variablesScopeCollection');
    case 'request':
      return t('variablesScopeRequest');
    case 'temporary':
      return t('variablesScopeTemporary');
  }
}

export function VariablesScopeTabs({
  t,
  activeScope,
  globalsDirty,
  collectionDirty,
  onScopeChange,
}: Props) {
  return (
    <div className="variables-scope-tabs" role="tablist" aria-label={t('variablesPanelTitle')}>
      {SCOPES.map((scope) => {
        const dirty =
          (scope === 'globals' && globalsDirty) || (scope === 'collection' && collectionDirty);
        return (
          <button
            key={scope}
            type="button"
            role="tab"
            id={`variables-tab-${scope}`}
            aria-selected={activeScope === scope}
            aria-controls={`variables-scope-${scope}`}
            className={
              activeScope === scope ? 'variables-scope-tab is-active' : 'variables-scope-tab'
            }
            onClick={(event) => onScopeChange(scope, event.currentTarget)}
          >
            <span>{scopeLabel(scope, t)}</span>
            {dirty ? <span className="variables-tab-dot" aria-hidden="true" /> : null}
          </button>
        );
      })}
    </div>
  );
}
