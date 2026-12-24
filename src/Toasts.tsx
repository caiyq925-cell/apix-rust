import {
  type KeyboardEvent as ReactKeyboardEvent,
  type RefObject,
  useEffect,
  useRef,
  useState,
} from 'react';
import type { ApiError } from './contract/generated';
import type { MessageKey } from './i18n';
import { CloseIcon } from './icons';
import type { ToastItem, ToastKey } from './toast';
import { describeVariableField } from './features/variables/model';
import { resolveToastConfirmation } from './features/toast/confirmation';
import { fieldErrorText } from './features/toast/fieldErrors';
import { ToastIcon, toastMessageText } from './features/toast/toastContent';

interface ToastsProps {
  toasts: ToastItem[];
  t: (key: MessageKey) => string;
  errorText: (error: ApiError) => string;
  onDismiss: (key: ToastKey) => void;
  onReloadAction: () => void;
  onConfirmKeep: () => void;
  onConfirmAccept: () => void;
  onConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onTabConfirmKeep: () => void;
  onTabConfirmAccept: () => void;
  onTabConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onEnvConfirmCancel: () => void;
  onEnvConfirmAccept: () => void;
  onEnvConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onAuthConfirmCancel: () => void;
  onAuthConfirmAccept: () => void;
  onAuthConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onTreeConfirmCancel: () => void;
  onTreeConfirmAccept: () => void;
  onTreeConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onExampleConfirmCancel: () => void;
  onExampleConfirmAccept: () => void;
  onExampleConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onVariablesConfirmCancel: () => void;
  onVariablesConfirmAccept: () => void;
  onVariablesConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onNetworkConfirmCancel: () => void;
  onNetworkConfirmAccept: () => void;
  onNetworkConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onImportConfirmCancel: () => void;
  onImportConfirmAccept: () => void;
  onImportConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  reloadButtonRef: RefObject<HTMLButtonElement | null>;
  keepButtonRef: RefObject<HTMLButtonElement | null>;
  acceptButtonRef: RefObject<HTMLButtonElement | null>;
  tabCancelButtonRef: RefObject<HTMLButtonElement | null>;
  tabAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  envCancelButtonRef: RefObject<HTMLButtonElement | null>;
  envAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  authCancelButtonRef: RefObject<HTMLButtonElement | null>;
  authAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  treeCancelButtonRef: RefObject<HTMLButtonElement | null>;
  treeAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  exampleCancelButtonRef: RefObject<HTMLButtonElement | null>;
  exampleAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  variablesCancelButtonRef: RefObject<HTMLButtonElement | null>;
  variablesAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  networkCancelButtonRef: RefObject<HTMLButtonElement | null>;
  networkAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  importCancelButtonRef: RefObject<HTMLButtonElement | null>;
  importAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  reloadActionVisible: boolean;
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
  onTabConfirmKeep: () => void;
  onTabConfirmAccept: () => void;
  onTabConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onEnvConfirmCancel: () => void;
  onEnvConfirmAccept: () => void;
  onEnvConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onAuthConfirmCancel: () => void;
  onAuthConfirmAccept: () => void;
  onAuthConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onTreeConfirmCancel: () => void;
  onTreeConfirmAccept: () => void;
  onTreeConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onExampleConfirmCancel: () => void;
  onExampleConfirmAccept: () => void;
  onExampleConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onVariablesConfirmCancel: () => void;
  onVariablesConfirmAccept: () => void;
  onVariablesConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onNetworkConfirmCancel: () => void;
  onNetworkConfirmAccept: () => void;
  onNetworkConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  onImportConfirmCancel: () => void;
  onImportConfirmAccept: () => void;
  onImportConfirmKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  reloadButtonRef: RefObject<HTMLButtonElement | null>;
  keepButtonRef: RefObject<HTMLButtonElement | null>;
  acceptButtonRef: RefObject<HTMLButtonElement | null>;
  tabCancelButtonRef: RefObject<HTMLButtonElement | null>;
  tabAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  envCancelButtonRef: RefObject<HTMLButtonElement | null>;
  envAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  authCancelButtonRef: RefObject<HTMLButtonElement | null>;
  authAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  treeCancelButtonRef: RefObject<HTMLButtonElement | null>;
  treeAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  exampleCancelButtonRef: RefObject<HTMLButtonElement | null>;
  exampleAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  variablesCancelButtonRef: RefObject<HTMLButtonElement | null>;
  variablesAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  networkCancelButtonRef: RefObject<HTMLButtonElement | null>;
  networkAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  importCancelButtonRef: RefObject<HTMLButtonElement | null>;
  importAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  reloadActionVisible: boolean;
}

function ToastCard(props: ToastCardProps) {
  const { toast, t, errorText, onDismiss, onReloadAction, reloadButtonRef, reloadActionVisible } =
    props;
  const [paused, setPaused] = useState(false);
  const cardRef = useRef<HTMLDivElement | null>(null);
  const confirmation = resolveToastConfirmation(toast, t, props, props);
  const {
    interactive,
    keepRef,
    acceptRef,
    handleKeep,
    handleAccept,
    handleKeyDown,
    keepLabel,
    acceptLabel,
    dialogLabel,
  } = confirmation;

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
              <p className="toast-message">
                {t(
                  message.error.code === 'VARIABLE_UNRESOLVED'
                    ? 'variableUnresolved'
                    : message.error.fieldErrors.some(
                          (issue) => issue.message === 'Header conflicts with authentication',
                        )
                      ? 'authHeaderConflict'
                      : 'requestInvalidFields',
                )}
              </p>
              <ul className="toast-field-list">
                {message.error.fieldErrors.map((issue) => {
                  const showDescription =
                    message.error.code === 'VARIABLE_UNRESOLVED' ||
                    /^(variables|temporaryVariables)\[/.test(issue.field);
                  const description = showDescription
                    ? describeVariableField(issue.field, t)
                    : null;
                  return (
                    <li key={`${issue.field}-${issue.message}`}>
                      {issue.field}: {fieldErrorText(issue.message, t)}
                      {description !== null ? ` (${description})` : ''}
                    </li>
                  );
                })}
              </ul>
            </>
          ) : message.kind === 'confirm' ? (
            <p className="toast-message">{t('conflictConfirmPrompt')}</p>
          ) : message.kind === 'envDeleteConfirm' ? (
            <>
              <p className="toast-message">{dialogLabel}</p>
              <p className="toast-field-list">{message.name}</p>
            </>
          ) : message.kind === 'authDeleteConfirm' ? (
            <>
              <p className="toast-message">{t('authDeletePrompt')}</p>
              <p className="toast-field-list">{message.name}</p>
            </>
          ) : message.kind === 'treeDeleteConfirm' ? (
            <>
              <p className="toast-message">{dialogLabel}</p>
              <p className="toast-field-list">{message.name}</p>
            </>
          ) : message.kind === 'exampleDeleteConfirm' ? (
            <>
              <p className="toast-message">{t('exampleDeletePrompt')}</p>
              <p className="toast-field-list">{message.name}</p>
            </>
          ) : message.kind === 'exampleLoadConfirm' ? (
            <>
              <p className="toast-message">{t('exampleLoadPrompt')}</p>
              <p className="toast-field-list">{message.name}</p>
            </>
          ) : message.kind === 'exampleResponseConfirm' ? (
            <>
              <p className="toast-message">{t('exampleResponseOverwritePrompt')}</p>
              <p className="toast-field-list">{message.name}</p>
            </>
          ) : message.kind === 'tabCloseConfirm' || message.kind === 'tabRefreshConfirm' ? (
            <>
              <p className="toast-message">{dialogLabel}</p>
              {message.kind === 'tabCloseConfirm' ? (
                <p className="toast-field-list">{message.title}</p>
              ) : null}
            </>
          ) : message.kind === 'variablesDiscardConfirm' ? (
            <p className="toast-message">{t('variablesDraftDiscardPrompt')}</p>
          ) : message.kind === 'networkDiscardConfirm' ? (
            <p className="toast-message">{t('networkDraftDiscardPrompt')}</p>
          ) : message.kind === 'importDiscardConfirm' ? (
            <p className="toast-message">{t('importDraftDiscardPrompt')}</p>
          ) : (
            <p className="toast-message">{toastMessageText(message, t, errorText)}</p>
          )}
        </div>
        {interactive ? (
          <div className="toast-actions">
            <button
              type="button"
              className="outline-button small-button toast-confirm-keep"
              ref={keepRef}
              onClick={handleKeep}
            >
              {keepLabel}
            </button>
            <button
              type="button"
              className="outline-button small-button toast-danger-action toast-confirm-accept"
              ref={acceptRef}
              onClick={handleAccept}
            >
              {acceptLabel}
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
        aria-label={dialogLabel}
        data-toast-key={toast.key}
        data-toast-tone={toast.tone}
        onKeyDown={handleKeyDown}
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
  onTabConfirmKeep,
  onTabConfirmAccept,
  onTabConfirmKeyDown,
  onEnvConfirmCancel,
  onEnvConfirmAccept,
  onEnvConfirmKeyDown,
  onAuthConfirmCancel,
  onAuthConfirmAccept,
  onAuthConfirmKeyDown,
  onTreeConfirmCancel,
  onTreeConfirmAccept,
  onTreeConfirmKeyDown,
  onExampleConfirmCancel,
  onExampleConfirmAccept,
  onExampleConfirmKeyDown,
  onVariablesConfirmCancel,
  onVariablesConfirmAccept,
  onVariablesConfirmKeyDown,
  onNetworkConfirmCancel,
  onNetworkConfirmAccept,
  onNetworkConfirmKeyDown,
  onImportConfirmCancel,
  onImportConfirmAccept,
  onImportConfirmKeyDown,
  reloadButtonRef,
  keepButtonRef,
  acceptButtonRef,
  tabCancelButtonRef,
  tabAcceptButtonRef,
  envCancelButtonRef,
  envAcceptButtonRef,
  authCancelButtonRef,
  authAcceptButtonRef,
  treeCancelButtonRef,
  treeAcceptButtonRef,
  exampleCancelButtonRef,
  exampleAcceptButtonRef,
  variablesCancelButtonRef,
  variablesAcceptButtonRef,
  networkCancelButtonRef,
  networkAcceptButtonRef,
  importCancelButtonRef,
  importAcceptButtonRef,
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
          onTabConfirmKeep={onTabConfirmKeep}
          onTabConfirmAccept={onTabConfirmAccept}
          onTabConfirmKeyDown={onTabConfirmKeyDown}
          onEnvConfirmCancel={onEnvConfirmCancel}
          onEnvConfirmAccept={onEnvConfirmAccept}
          onEnvConfirmKeyDown={onEnvConfirmKeyDown}
          onAuthConfirmCancel={onAuthConfirmCancel}
          onAuthConfirmAccept={onAuthConfirmAccept}
          onAuthConfirmKeyDown={onAuthConfirmKeyDown}
          onTreeConfirmCancel={onTreeConfirmCancel}
          onTreeConfirmAccept={onTreeConfirmAccept}
          onTreeConfirmKeyDown={onTreeConfirmKeyDown}
          onExampleConfirmCancel={onExampleConfirmCancel}
          onExampleConfirmAccept={onExampleConfirmAccept}
          onExampleConfirmKeyDown={onExampleConfirmKeyDown}
          onVariablesConfirmCancel={onVariablesConfirmCancel}
          onVariablesConfirmAccept={onVariablesConfirmAccept}
          onVariablesConfirmKeyDown={onVariablesConfirmKeyDown}
          onNetworkConfirmCancel={onNetworkConfirmCancel}
          onNetworkConfirmAccept={onNetworkConfirmAccept}
          onNetworkConfirmKeyDown={onNetworkConfirmKeyDown}
          onImportConfirmCancel={onImportConfirmCancel}
          onImportConfirmAccept={onImportConfirmAccept}
          onImportConfirmKeyDown={onImportConfirmKeyDown}
          reloadButtonRef={reloadButtonRef}
          keepButtonRef={keepButtonRef}
          acceptButtonRef={acceptButtonRef}
          tabCancelButtonRef={tabCancelButtonRef}
          tabAcceptButtonRef={tabAcceptButtonRef}
          envCancelButtonRef={envCancelButtonRef}
          envAcceptButtonRef={envAcceptButtonRef}
          authCancelButtonRef={authCancelButtonRef}
          authAcceptButtonRef={authAcceptButtonRef}
          treeCancelButtonRef={treeCancelButtonRef}
          treeAcceptButtonRef={treeAcceptButtonRef}
          exampleCancelButtonRef={exampleCancelButtonRef}
          exampleAcceptButtonRef={exampleAcceptButtonRef}
          variablesCancelButtonRef={variablesCancelButtonRef}
          variablesAcceptButtonRef={variablesAcceptButtonRef}
          networkCancelButtonRef={networkCancelButtonRef}
          networkAcceptButtonRef={networkAcceptButtonRef}
          importCancelButtonRef={importCancelButtonRef}
          importAcceptButtonRef={importAcceptButtonRef}
          reloadActionVisible={reloadActionVisible}
        />
      ))}
    </section>
  );
}
