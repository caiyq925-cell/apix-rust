import { type KeyboardEvent as ReactKeyboardEvent, useEffect, useRef } from 'react';
import { WarningIcon } from '../../icons';

interface Props {
  dialogLabel: string;
  name: string;
  cancelLabel: string;
  confirmLabel: string;
  onCancel: () => void;
  onConfirm: () => void;
}

/**
 * Feature-local confirmation card reusing the 06 Toast visual classes and safe focus contract
 * (default-cancel focus, Tab cycle, Escape cancel, focus returned to the trigger on close).
 */
export function EndpointConfirmToast({
  dialogLabel,
  name,
  cancelLabel,
  confirmLabel,
  onCancel,
  onConfirm,
}: Props) {
  const cancelRef = useRef<HTMLButtonElement | null>(null);
  const acceptRef = useRef<HTMLButtonElement | null>(null);
  const triggerRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    triggerRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    cancelRef.current?.focus();
    return () => {
      triggerRef.current?.focus();
    };
  }, []);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      event.preventDefault();
      onCancel();
    };
    document.addEventListener('keydown', onKeyDown);
    return () => document.removeEventListener('keydown', onKeyDown);
  }, [onCancel]);

  const handleKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Tab') return;
    const cancel = cancelRef.current;
    const accept = acceptRef.current;
    if (cancel === null || accept === null) return;
    event.preventDefault();
    if (document.activeElement === cancel) accept.focus();
    else cancel.focus();
  };

  return (
    <div className="endpoint-confirm-region">
      <div
        className="toast toast-warning toast-confirm endpoint-confirm-toast"
        role="alertdialog"
        aria-modal="true"
        aria-label={dialogLabel}
        data-toast-key="endpoint-confirm"
        onKeyDown={handleKeyDown}
      >
        <span className="toast-icon" aria-hidden="true">
          <WarningIcon className="icon-md" />
        </span>
        <div className="toast-main">
          <div className="toast-scroll">
            <p className="toast-message">{dialogLabel}</p>
            <p className="toast-field-list">{name}</p>
          </div>
          <div className="toast-actions">
            <button
              type="button"
              ref={cancelRef}
              className="outline-button small-button toast-confirm-keep endpoint-confirm-cancel"
              onClick={onCancel}
            >
              {cancelLabel}
            </button>
            <button
              type="button"
              ref={acceptRef}
              className="outline-button small-button toast-danger-action toast-confirm-accept endpoint-confirm-accept"
              onClick={onConfirm}
            >
              {confirmLabel}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
