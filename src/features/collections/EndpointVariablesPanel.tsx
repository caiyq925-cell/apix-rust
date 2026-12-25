import type { RequestDraft } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { KeyValueEditor } from '../../components/KeyValueEditor';

interface Props {
  draft: RequestDraft;
  disabled: boolean;
  t: (key: MessageKey) => string;
  onChange: (draft: RequestDraft) => void;
}

/** Edits operation.variables with the shared KeyValue table. */
export function EndpointVariablesPanel({ draft, t, onChange }: Props) {
  return (
    <div className="endpoint-variables-panel">
      <p className="endpoint-panel-hint">{t('endpointVariablesHint')}</p>
      <KeyValueEditor
        rows={draft.variables}
        onChange={(rows) => onChange({ ...draft, variables: rows })}
        kind="endpoint-variables"
        nameLabel={t('variableName')}
        valueLabel={t('variableValue')}
        addLabel={t('addVariable')}
        removeLabel={t('removeRow')}
        enabledLabel={t('enabled')}
      />
    </div>
  );
}
