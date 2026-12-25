import { type FormEvent, useEffect, useRef, useState } from 'react';
import type { MessageKey } from '../../i18n';

interface Props {
  t: (key: MessageKey) => string;
  busy: boolean;
  onCancel: () => void;
  onCreate: (name: string) => void;
}

/** Name dialog for creating a DataModel in the current collection. */
export function DataModelCreateDialog({ t, busy, onCancel, onCreate }: Props) {
  const [name, setName] = useState('');
  const inputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    inputRef.current?.focus();
  }, []);

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const trimmed = name.trim();
    if (trimmed === '' || busy) return;
    onCreate(trimmed);
  };

  return (
    <div className="tree-dialog-backdrop">
      <div
        className="tree-dialog datamodel-create-dialog"
        role="dialog"
        aria-modal="true"
        aria-label={t('datamodelDialogNew')}
      >
        <form className="tree-dialog-form" onSubmit={submit}>
          <strong className="tree-dialog-title">{t('datamodelDialogNew')}</strong>
          <label className="tree-dialog-field">
            <span>{t('treeNameInput')}</span>
            <input
              ref={inputRef}
              type="text"
              aria-label={t('treeNameInput')}
              placeholder={t('treeNamePlaceholder')}
              value={name}
              maxLength={128}
              disabled={busy}
              onChange={(event) => setName(event.target.value)}
            />
          </label>
          <div className="tree-dialog-actions">
            <button
              type="button"
              className="outline-button small-button tree-dialog-cancel"
              disabled={busy}
              onClick={onCancel}
            >
              {t('treeCancel')}
            </button>
            <button
              type="submit"
              className="outline-button small-button tree-dialog-confirm"
              disabled={busy || name.trim() === ''}
            >
              {t('treeCreateAction')}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
