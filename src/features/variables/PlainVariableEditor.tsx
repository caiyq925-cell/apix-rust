import { type KeyboardEvent as ReactKeyboardEvent, useEffect, useRef, useState } from 'react';
import type { KeyValue } from '../../contract/generated';
import { CloseIcon } from '../../icons';

interface PlainVariableEditorProps {
  kind: string;
  rows: KeyValue[];
  onChange: (rows: KeyValue[]) => void;
  disabled: boolean;
  nameLabel: string;
  valueLabel: string;
  addLabel: string;
  removeLabel: string;
  enabledLabel: string;
}

export function PlainVariableEditor({
  kind,
  rows,
  onChange,
  disabled,
  nameLabel,
  valueLabel,
  addLabel,
  removeLabel,
  enabledLabel,
}: PlainVariableEditorProps) {
  const editorRef = useRef<HTMLDivElement | null>(null);
  const nextRowIdRef = useRef(0);
  const rowIdsRef = useRef<number[]>([]);
  while (rowIdsRef.current.length < rows.length) {
    nextRowIdRef.current += 1;
    rowIdsRef.current.push(nextRowIdRef.current);
  }
  if (rowIdsRef.current.length > rows.length) {
    rowIdsRef.current.length = rows.length;
  }
  const [focusRowIndex, setFocusRowIndex] = useState<number | null>(null);
  const update = (index: number, patch: Partial<KeyValue>) => {
    onChange(rows.map((row, rowIndex) => (rowIndex === index ? { ...row, ...patch } : row)));
  };
  const appendRow = () => {
    if (disabled) return;
    nextRowIdRef.current += 1;
    rowIdsRef.current.push(nextRowIdRef.current);
    setFocusRowIndex(rows.length);
    onChange([...rows, { key: '', value: '', enabled: true }]);
  };
  const removeRow = (index: number) => {
    rowIdsRef.current.splice(index, 1);
    onChange(rows.filter((_, rowIndex) => rowIndex !== index));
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
    if (inputs !== undefined && inputs !== null && focusRowIndex < inputs.length) {
      inputs[focusRowIndex].focus();
      setFocusRowIndex(null);
    }
  }, [focusRowIndex]);
  return (
    <div className="kv-editor variables-kv" data-kv-kind={kind} ref={editorRef}>
      <div className="kv-header" aria-hidden="true">
        <span className="kv-header-check" />
        <span className="kv-header-cell">{nameLabel}</span>
        <span className="kv-header-cell">{valueLabel}</span>
        <span className="kv-header-remove" />
      </div>
      <div className="kv-rows">
        {rows.map((row, index) => (
          <div className="kv-row" key={rowIdsRef.current[index]} data-kv-row={index}>
            <input
              type="checkbox"
              checked={row.enabled}
              disabled={disabled}
              aria-label={`${enabledLabel} ${index + 1}`}
              onChange={(event) => update(index, { enabled: event.target.checked })}
            />
            <input
              type="text"
              className="kv-key"
              value={row.key}
              title={row.key}
              placeholder={nameLabel}
              aria-label={`${nameLabel} ${index + 1}`}
              disabled={disabled}
              onChange={(event) => update(index, { key: event.target.value })}
              onKeyDown={handleCellKeyDown}
            />
            <input
              type="text"
              className="kv-value"
              value={row.value}
              title={row.value}
              placeholder={valueLabel}
              aria-label={`${valueLabel} ${index + 1}`}
              disabled={disabled}
              onChange={(event) => update(index, { value: event.target.value })}
              onKeyDown={handleCellKeyDown}
            />
            <button
              type="button"
              className="icon-button kv-remove"
              aria-label={`${removeLabel} ${index + 1}`}
              disabled={disabled}
              onClick={() => removeRow(index)}
            >
              <CloseIcon className="icon-sm" />
            </button>
          </div>
        ))}
        <button
          type="button"
          className="kv-add-row variables-add-row"
          disabled={disabled}
          onClick={appendRow}
        >
          <span className="kv-add-plus" aria-hidden="true">
            +
          </span>
          <span>{addLabel}</span>
        </button>
      </div>
    </div>
  );
}
