import { type KeyboardEvent as ReactKeyboardEvent, useEffect, useRef, useState } from 'react';
import type { MessageKey } from '../../i18n';
import { WarningIcon } from '../../icons';

interface Props {
  t: (key: MessageKey) => string;
  onReload: () => void;
}

/** D-013 two-step SAVE_CONFLICT confirm, local to ResponseMap so App.tsx stays unchanged. */
export function ResponseMapConflictToast({ t, onReload }: Props) {
  const [confirming, setConfirming] = useState(false);
  const reloadRef = useRef<HTMLButtonElement | null>(null);
  const keepRef = useRef<HTMLButtonElement | null>(null);
  const acceptRef = useRef<HTMLButtonElement | null>(null);
  const wasConfirmingRef = useRef(false);

  useEffect(() => {
    if (confirming) {
      wasConfirmingRef.current = true;
      keepRef.current?.focus();
      return;
    }
    if (wasConfirmingRef.current) {
      wasConfirmingRef.current = false;
      reloadRef.current?.focus();
    }
  }, [confirming]);

  useEffect(() => {
    if (!confirming) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      event.preventDefault();
      setConfirming(false);
    };
    document.addEventListener('keydown', onKeyDown);
    return () => document.removeEventListener('keydown', onKeyDown);
  }, [confirming]);

  const handleConfirmKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Tab') return;
    const keep = keepRef.current;
    const accept = acceptRef.current;
    if (keep === null || accept === null) return;
    event.preventDefault();
    if (document.activeElement === keep) accept.focus();
    else keep.focus();
  };

  if (!confirming) {
    return (
      <div className="response-map-conflict-region">
        <div
          className="toast toast-error response-map-conflict-toast"
          role="alert"
          data-toast-key="response-map-conflict"
        >
          <span className="toast-icon" aria-hidden="true">
            <WarningIcon className="icon-md" />
          </span>
          <div className="toast-main">
            <p className="toast-message">{t('responseMapSaveConflict')}</p>
            <div className="toast-actions">
              <button
                type="button"
                ref={reloadRef}
                className="outline-button small-button toast-reload-button"
                onClick={() => setConfirming(true)}
              >
                {t('conflictReload')}
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="response-map-conflict-region">
      <div
        className="toast toast-warning toast-confirm response-map-conflict-toast"
        role="alertdialog"
        aria-modal="true"
        aria-label={t('conflictConfirmPrompt')}
        data-toast-key="response-map-conflict-confirm"
        onKeyDown={handleConfirmKeyDown}
      >
        <span className="toast-icon" aria-hidden="true">
          <WarningIcon className="icon-md" />
        </span>
        <div className="toast-main">
          <p className="toast-message">{t('conflictConfirmPrompt')}</p>
          <div className="toast-actions">
            <button
              type="button"
              ref={keepRef}
              className="outline-button small-button toast-confirm-keep"
              onClick={() => setConfirming(false)}
            >
              {t('conflictKeepDraft')}
            </button>
            <button
              type="button"
              ref={acceptRef}
              className="outline-button small-button toast-danger-action toast-confirm-accept"
              onClick={() => {
                setConfirming(false);
                onReload();
              }}
            >
              {t('conflictConfirmReload')}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
