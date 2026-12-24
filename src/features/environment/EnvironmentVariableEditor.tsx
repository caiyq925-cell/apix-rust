import type { EnvironmentVariable } from '../../contract/generated';
import { CloseIcon, LockIcon } from '../../icons';

interface EnvironmentVariableEditorProps {
  rows: EnvironmentVariable[];
  onChange: (rows: EnvironmentVariable[]) => void;
  secretConfigured: Record<string, boolean>;
  secretInputs: Record<string, string>;
  onSecretInputChange: (key: string, value: string) => void;
  onSecretSave: (key: string) => void;
  onSecretClear: (key: string) => void;
  disabled: boolean;
  secretActionsDisabled: boolean;
  nameLabel: string;
  valueLabel: string;
  addLabel: string;
  removeLabel: string;
  enabledLabel: string;
  typeLabel: string;
  kindPlainLabel: string;
  kindSecretLabel: string;
  secretInputLabel: string;
  secretPlaceholder: string;
  secretSaveLabel: string;
  secretClearLabel: string;
  secretConfiguredLabel: string;
  secretNotConfiguredLabel: string;
}

export function EnvironmentVariableEditor({
  rows,
  onChange,
  secretConfigured,
  secretInputs,
  onSecretInputChange,
  onSecretSave,
  onSecretClear,
  disabled,
  secretActionsDisabled,
  nameLabel,
  valueLabel,
  addLabel,
  removeLabel,
  enabledLabel,
  typeLabel,
  kindPlainLabel,
  kindSecretLabel,
  secretInputLabel,
  secretPlaceholder,
  secretSaveLabel,
  secretClearLabel,
  secretConfiguredLabel,
  secretNotConfiguredLabel,
}: EnvironmentVariableEditorProps) {
  const update = (index: number, patch: Partial<EnvironmentVariable>) => {
    onChange(rows.map((row, rowIndex) => (rowIndex === index ? { ...row, ...patch } : row)));
  };
  return (
    <div className="env-var-editor">
      <div className="env-var-header" aria-hidden="true">
        <span />
        <span>{nameLabel}</span>
        <span>{typeLabel}</span>
        <span />
      </div>
      <div className="env-var-rows">
        {rows.map((row, index) => {
          const isSecret = row.valueKind === 'secret';
          const configured = secretConfigured[row.key] === true;
          const secretValue = secretInputs[row.key] ?? '';
          return (
            <div
              className={isSecret ? 'env-var-row env-var-row-secret' : 'env-var-row'}
              key={`${index}-${row.key}`}
              data-env-var-index={index}
              data-env-var-kind={row.valueKind}
            >
              <div className="env-var-row-main">
                <input
                  type="checkbox"
                  checked={row.enabled}
                  aria-label={`${enabledLabel} ${index + 1}`}
                  onChange={(event) => update(index, { enabled: event.target.checked })}
                />
                <input
                  type="text"
                  className="kv-key"
                  value={row.key}
                  placeholder={nameLabel}
                  aria-label={`${nameLabel} ${index + 1}`}
                  disabled={disabled}
                  onChange={(event) => {
                    const nextKey = event.target.value;
                    if (isSecret && nextKey !== row.key) {
                      onSecretInputChange(row.key, '');
                    }
                    update(index, { key: nextKey });
                  }}
                />
                <select
                  className="env-var-kind"
                  aria-label={`${typeLabel} ${index + 1}`}
                  value={row.valueKind}
                  disabled={disabled}
                  onChange={(event) => {
                    const valueKind = event.target.value === 'secret' ? 'secret' : 'plain';
                    if (valueKind === 'secret') {
                      update(index, { valueKind, value: null, secretRef: null });
                    } else {
                      if (row.key !== '') onSecretInputChange(row.key, '');
                      update(index, { valueKind, value: '', secretRef: null });
                    }
                  }}
                >
                  <option value="plain">{kindPlainLabel}</option>
                  <option value="secret">{kindSecretLabel}</option>
                </select>
                <button
                  type="button"
                  className="icon-button kv-remove"
                  aria-label={`${removeLabel} ${index + 1}`}
                  disabled={disabled}
                  onClick={() => {
                    if (isSecret && row.key !== '') onSecretInputChange(row.key, '');
                    onChange(rows.filter((_, rowIndex) => rowIndex !== index));
                  }}
                >
                  <CloseIcon className="icon-sm" />
                </button>
              </div>
              {isSecret ? (
                <div className="env-var-secret-row">
                  <span className="env-var-lock" aria-hidden="true">
                    <LockIcon className="icon-sm" />
                  </span>
                  <input
                    type="password"
                    className="env-var-secret-input"
                    aria-label={`${secretInputLabel} ${row.key || index + 1}`}
                    placeholder={secretPlaceholder}
                    autoComplete="off"
                    value={secretValue}
                    disabled={disabled}
                    onChange={(event) => onSecretInputChange(row.key, event.target.value)}
                  />
                  <button
                    type="button"
                    className="outline-button small-button env-var-secret-save"
                    disabled={secretActionsDisabled || secretValue === ''}
                    onClick={() => onSecretSave(row.key)}
                  >
                    {secretSaveLabel}
                  </button>
                  <button
                    type="button"
                    className="outline-button small-button env-var-secret-clear"
                    disabled={secretActionsDisabled || !configured}
                    onClick={() => onSecretClear(row.key)}
                  >
                    {secretClearLabel}
                  </button>
                  <span
                    className={
                      configured ? 'env-var-secret-status is-configured' : 'env-var-secret-status'
                    }
                  >
                    {configured ? secretConfiguredLabel : secretNotConfiguredLabel}
                  </span>
                </div>
              ) : (
                <div className="env-var-plain-row">
                  <input
                    type="text"
                    className="kv-value"
                    value={row.value ?? ''}
                    placeholder={valueLabel}
                    aria-label={`${valueLabel} ${index + 1}`}
                    disabled={disabled}
                    onChange={(event) => update(index, { value: event.target.value })}
                  />
                </div>
              )}
            </div>
          );
        })}
      </div>
      <div className="env-var-actions">
        <button
          type="button"
          className="outline-button"
          disabled={disabled}
          onClick={() =>
            onChange([
              ...rows,
              {
                key: '',
                enabled: true,
                valueKind: 'plain',
                value: '',
                secretRef: null,
                secretConfigured: false,
              },
            ])
          }
        >
          {addLabel}
        </button>
      </div>
    </div>
  );
}
