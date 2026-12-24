import { type KeyboardEvent as ReactKeyboardEvent, useEffect, useRef, useState } from 'react';
import type { KeyValue } from '../contract/generated';
import { CloseIcon } from '../icons';

interface KeyValueEditorProps {
  rows: KeyValue[];
  onChange: (rows: KeyValue[]) => void;
  kind?: string;
  nameLabel: string;
  valueLabel: string;
  addLabel: string;
  removeLabel: string;
  enabledLabel: string;
}

export function KeyValueEditor({
  rows,
  onChange,
  kind,
  nameLabel,
  valueLabel,
  addLabel,
  removeLabel,
  enabledLabel,
}: KeyValueEditorProps) {
  const editorRef = useRef<HTMLDivElement | null>(null);
  const [focusRowIndex, setFocusRowIndex] = useState<number | null>(null);
  const update = (index: number, patch: Partial<KeyValue>) => {
    onChange(rows.map((row, rowIndex) => (rowIndex === index ? { ...row, ...patch } : row)));
  };
  const appendRow = () => {
    setFocusRowIndex(rows.length);
    onChange([...rows, { key: '', value: '', enabled: true }]);
  };
  const handleCellKeyDown = (event: ReactKeyboardEvent<HTMLInputElement>) => {
    if (event.key === 'Enter') {
      event.preventDefault();
      appendRow();
    }
  };
  useEffect(() => {
    if (focusRowIndex === null) return;
    const inputs = editorRef.current?.querySelectorAll<HTMLInputElement>('.kv-key');
    if (inputs && focusRowIndex < inputs.length) {
      inputs[focusRowIndex].focus();
      setFocusRowIndex(null);
    }
  }, [focusRowIndex]);
  return (
    <div className="kv-editor" data-kv-kind={kind} ref={editorRef}>
      <div className="kv-header" aria-hidden="true">
        <span className="kv-header-check" />
        <span className="kv-header-cell">{nameLabel}</span>
        <span className="kv-header-cell">{valueLabel}</span>
        <span className="kv-header-remove" />
      </div>
      <div className="kv-rows">
        {rows.map((row, index) => (
          <div className="kv-row" key={`${index}-${row.key}`} data-kv-row={index}>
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
              onChange={(event) => update(index, { key: event.target.value })}
              onKeyDown={handleCellKeyDown}
            />
            <input
              type="text"
              className="kv-value"
              value={row.value}
              placeholder={valueLabel}
              aria-label={`${valueLabel} ${index + 1}`}
              onChange={(event) => update(index, { value: event.target.value })}
              onKeyDown={handleCellKeyDown}
            />
            <button
              type="button"
              className="icon-button kv-remove"
              aria-label={`${removeLabel} ${index + 1}`}
              onClick={() => onChange(rows.filter((_, rowIndex) => rowIndex !== index))}
            >
              <CloseIcon className="icon-sm" />
            </button>
          </div>
        ))}
        <button type="button" className="kv-add-row" onClick={appendRow}>
          <span className="kv-add-plus" aria-hidden="true">
            +
          </span>
          <span>{addLabel}</span>
        </button>
      </div>
    </div>
  );
}
