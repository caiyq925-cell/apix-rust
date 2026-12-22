import {
  type KeyboardEvent as ReactKeyboardEvent,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from 'react';
import type { ApiError } from './contract/generated';
import type { MessageKey } from './i18n';
import { CloseIcon, ErrorIcon, InfoIcon, SuccessIcon, WarningIcon } from './icons';
import type { ToastItem, ToastKey, ToastMessage, ToastTone } from './toast';

interface ToastsProps {
  toasts: ToastItem[];
  t: (key: MessageKey) => string;
  errorText: (error: ApiError) => string;
  onDismiss: (key: ToastKey) => void;
  onReloadAction: () => void;
  onConfirmKeep: () => void;
  onConfirmAccept: () => void;
  onConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  reloadButtonRef: RefObject<HTMLButtonElement | null>;
  keepButtonRef: RefObject<HTMLButtonElement | null>;
  acceptButtonRef: RefObject<HTMLButtonElement | null>;
  reloadActionVisible: boolean;
}

function ToastIcon({ tone }: { tone: ToastTone }) {
  switch (tone) {
    case 'success':
      return <SuccessIcon className="icon-md" />;
    case 'error':
      return <ErrorIcon className="icon-md" />;
    case 'warning':
      return <WarningIcon className="icon-md" />;
    case 'info':
      return <InfoIcon className="icon-md" />;
  }
}

function messageText(
  message: ToastMessage,
  t: (key: MessageKey) => string,
  errorText: (error: ApiError) => string,
): string {
  switch (message.kind) {
    case 'plain':
      return t(message.key);
    case 'api': {
      const prefix = message.key === undefined ? '' : `${t(message.key)}: `;
      const code = message.showCode === true ? ` (${message.error.code})` : '';
      return `${prefix}${errorText(message.error)}${code}`;
    }
    case 'historyPage':
      return `${t('historyPagePrefix')} ${message.returned}/${message.total} ${t('bytes')}`;
    case 'fields':
    case 'confirm':
      return '';
  }
}

interface ToastCardProps {
  toast: ToastItem;
  t: (key: MessageKey) => string;
  errorText: (error: ApiError) => string;
  onDismiss: (key: ToastKey) => void;
  onReloadAction: () => void;
  onConfirmKeep: () => void;
  onConfirmAccept: () => void;
  onConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  reloadButtonRef: RefObject<HTMLButtonElement | null>;
  keepButtonRef: RefObject<HTMLButtonElement | null>;
  acceptButtonRef: RefObject<HTMLButtonElement | null>;
  reloadActionVisible: boolean;
}

function ToastCard({
  toast,
  t,
  errorText,
  onDismiss,
  onReloadAction,
  onConfirmKeep,
  onConfirmAccept,
  onConfirmKeyDown,
  reloadButtonRef,
  keepButtonRef,
  acceptButtonRef,
  reloadActionVisible,
}: ToastCardProps) {
  const [paused, setPaused] = useState(false);
  const cardRef = useRef<HTMLDivElement | null>(null);
  const interactive = toast.key === 'confirm';

  // Auto-dismiss is driven by timers only (no polling); hover/focus inside the toast pauses it.
  useEffect(() => {
    if (interactive || toast.autoDismissMs === null || paused) return;
    const timer = window.setTimeout(() => onDismiss(toast.key), toast.autoDismissMs);
    return () => window.clearTimeout(timer);
  }, [interactive, onDismiss, paused, toast]);

  // Hover/focus pause listeners are attached imperatively so the toast keeps its live-region
  // semantics without becoming an interactive element.
  useEffect(() => {
    const node = cardRef.current;
    if (node === null || interactive) return;
    const pause = () => setPaused(true);
    const resume = () => setPaused(false);
    const onFocusOut = (event: FocusEvent) => {
      const next = event.relatedTarget;
      if (!(next instanceof Node) || !node.contains(next)) setPaused(false);
    };
    node.addEventListener('mouseenter', pause);
    node.addEventListener('mouseleave', resume);
    node.addEventListener('focusin', pause);
    node.addEventListener('focusout', onFocusOut);
    return () => {
      node.removeEventListener('mouseenter', pause);
      node.removeEventListener('mouseleave', resume);
      node.removeEventListener('focusin', pause);
      node.removeEventListener('focusout', onFocusOut);
    };
  }, [interactive]);

  const className = `toast toast-${toast.tone}${interactive ? ' toast-confirm' : ''}`;
  const message = toast.message;
  const content = (
    <>
      <span className="toast-icon" aria-hidden="true">
        <ToastIcon tone={toast.tone} />
      </span>
      <div className="toast-main">
        <div className="toast-scroll">
          {message.kind === 'fields' ? (
            <>
              <p className="toast-message">{t('requestInvalidFields')}</p>
              <ul className="toast-field-list">
                {message.error.fieldErrors.map((issue) => (
                  <li key={`${issue.field}-${issue.message}`}>
                    {issue.field}: {issue.message}
                  </li>
                ))}
              </ul>
            </>
          ) : message.kind === 'confirm' ? (
            <p className="toast-message">{t('conflictConfirmPrompt')}</p>
          ) : (
            <p className="toast-message">{messageText(message, t, errorText)}</p>
          )}
        </div>
        {interactive ? (
          <div className="toast-actions">
            <button
              type="button"
              className="outline-button small-button toast-confirm-keep"
              ref={keepButtonRef}
              onClick={onConfirmKeep}
            >
              {t('conflictKeepDraft')}
            </button>
            <button
              type="button"
              className="outline-button small-button toast-danger-action toast-confirm-accept"
              ref={acceptButtonRef}
              onClick={onConfirmAccept}
            >
              {t('conflictConfirmReload')}
            </button>
          </div>
        ) : null}
        {toast.action === 'reload' && reloadActionVisible ? (
          <div className="toast-actions">
            <button
              type="button"
              className="outline-button small-button toast-reload-button"
              ref={reloadButtonRef}
              onClick={onReloadAction}
            >
              {t('conflictReload')}
            </button>
          </div>
        ) : null}
      </div>
      {interactive ? null : (
        <button
          type="button"
          className="icon-button toast-close"
          aria-label={t('toastDismiss')}
          title={t('toastDismiss')}
          onClick={() => onDismiss(toast.key)}
        >
          <CloseIcon className="icon-md" />
        </button>
      )}
    </>
  );

  if (interactive) {
    return (
      <div
        ref={cardRef}
        className={className}
        role="alertdialog"
        aria-modal="true"
        aria-label={t('conflictConfirmPrompt')}
        data-toast-key={toast.key}
        data-toast-tone={toast.tone}
        onKeyDown={onConfirmKeyDown}
      >
        {content}
      </div>
    );
  }

  return (
    <div
      ref={cardRef}
      className={className}
      role={toast.tone === 'error' ? 'alert' : 'status'}
      data-toast-key={toast.key}
      data-toast-tone={toast.tone}
    >
      {content}
    </div>
  );
}

export function Toasts({
  toasts,
  t,
  errorText,
  onDismiss,
  onReloadAction,
  onConfirmKeep,
  onConfirmAccept,
  onConfirmKeyDown,
  reloadButtonRef,
  keepButtonRef,
  acceptButtonRef,
  reloadActionVisible,
}: ToastsProps) {
  return (
    <section className="toast-region" aria-label={t('toastRegion')} aria-live="polite">
      {toasts.map((toast) => (
        <ToastCard
          key={toast.key}
          toast={toast}
          t={t}
          errorText={errorText}
          onDismiss={onDismiss}
          onReloadAction={onReloadAction}
          onConfirmKeep={onConfirmKeep}
          onConfirmAccept={onConfirmAccept}
          onConfirmKeyDown={onConfirmKeyDown}
          reloadButtonRef={reloadButtonRef}
          keepButtonRef={keepButtonRef}
          acceptButtonRef={acceptButtonRef}
          reloadActionVisible={reloadActionVisible}
        />
      ))}
    </section>
  );
}
