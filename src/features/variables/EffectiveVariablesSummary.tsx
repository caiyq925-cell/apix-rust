import type { Environment } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import {
  computeEffectiveVariables,
  DYNAMIC_VARIABLE_TOKENS,
  type EffectiveVariableEntry,
  type VariableSource,
} from './model';
import type { KeyValue } from '../../contract/generated';

function sourceLabel(source: VariableSource, t: (key: MessageKey) => string): string {
  switch (source) {
    case 'temporary':
      return t('variablesSourceTemporary');
    case 'environment':
      return t('variablesSourceEnvironment');
    case 'request':
      return t('variablesSourceRequest');
    case 'collection':
      return t('variablesSourceCollection');
    case 'global':
      return t('variablesSourceGlobal');
  }
}

function displayValue(entry: EffectiveVariableEntry, t: (key: MessageKey) => string): string {
  if (entry.secret) {
    return t(
      entry.secretConfigured ? 'environmentSecretConfigured' : 'environmentSecretNotConfigured',
    );
  }
  return entry.value === '' ? '—' : entry.value;
}

interface Props {
  t: (key: MessageKey) => string;
  environment: Environment | null;
  requestVariables: KeyValue[];
  collectionVariables: KeyValue[];
  globalsVariables: KeyValue[];
  temporaryVariables: KeyValue[];
  onCopyReference: (reference: string) => void;
}

export function EffectiveVariablesSummary({
  t,
  environment,
  requestVariables,
  collectionVariables,
  globalsVariables,
  temporaryVariables,
  onCopyReference,
}: Props) {
  const effective = computeEffectiveVariables({
    temporary: temporaryVariables,
    environment: environment?.variables ?? [],
    request: requestVariables,
    collection: collectionVariables,
    globals: globalsVariables,
  });
  return (
    <>
      <section className="variables-effective" aria-label={t('variablesEffectiveTitle')}>
        <div className="variables-effective-heading">
          <strong>{t('variablesEffectiveTitle')}</strong>
          <span className="variables-effective-order">
            {['temporary', 'environment', 'request', 'collection', 'global']
              .map((source) => sourceLabel(source as VariableSource, t))
              .join(' > ')}
          </span>
        </div>
        {effective.length === 0 ? (
          <div className="variables-effective-empty">{t('variablesEffectiveEmpty')}</div>
        ) : (
          <ul className="variables-effective-list">
            {effective.map((entry) => (
              <li
                key={entry.key}
                className="variables-effective-item"
                data-variable-effective-key={entry.key}
                data-variable-source={entry.source}
              >
                <span className="variables-effective-key" title={entry.key}>
                  {entry.key}
                </span>
                <span className={`variables-source-badge source-${entry.source}`}>
                  {sourceLabel(entry.source, t)}
                </span>
                <span
                  className={
                    entry.secret
                      ? 'variables-effective-value is-secret'
                      : 'variables-effective-value'
                  }
                  title={entry.secret ? undefined : entry.value}
                >
                  {displayValue(entry, t)}
                </span>
                {entry.shadowed.length > 0 ? (
                  <span
                    className="variables-shadowed"
                    title={entry.shadowed.map((item) => sourceLabel(item, t)).join(', ')}
                  >
                    {t('variablesShadowed')}:{' '}
                    {entry.shadowed.map((item) => sourceLabel(item, t)).join(', ')}
                  </span>
                ) : null}
              </li>
            ))}
          </ul>
        )}
      </section>
      <section className="variables-dynamic" aria-label={t('variablesDynamicTitle')}>
        <div className="variables-dynamic-heading">
          <strong>{t('variablesDynamicTitle')}</strong>
          <span className="variables-scope-hint">{t('variablesDynamicHint')}</span>
        </div>
        <div className="variables-dynamic-list">
          {DYNAMIC_VARIABLE_TOKENS.map((token) => (
            <button
              key={token}
              type="button"
              className="variables-dynamic-token"
              title={`${t('variablesCopyReference')} {{${token}}}`}
              aria-label={`${t('variablesCopyReference')} {{${token}}}`}
              onClick={() => onCopyReference(`{{${token}}}`)}
            >
              {`{{${token}}}`}
            </button>
          ))}
        </div>
      </section>
      <p className="variables-reference-hint">{t('variablesReferenceHint')}</p>
    </>
  );
}
