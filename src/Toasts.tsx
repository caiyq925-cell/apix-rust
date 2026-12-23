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
  reloadButtonRef: RefObject<HTMLButtonElement | null>;
  keepButtonRef: RefObject<HTMLButtonElement | null>;
  acceptButtonRef: RefObject<HTMLButtonElement | null>;
  envCancelButtonRef: RefObject<HTMLButtonElement | null>;
  envAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  authCancelButtonRef: RefObject<HTMLButtonElement | null>;
  authAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  treeCancelButtonRef: RefObject<HTMLButtonElement | null>;
  treeAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  exampleCancelButtonRef: RefObject<HTMLButtonElement | null>;
  exampleAcceptButtonRef: RefObject<HTMLButtonElement | null>;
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
    case 'exampleLoaded':
      return `${t('exampleLoaded')}: ${message.name}`;
    case 'fields':
    case 'confirm':
    case 'envDeleteConfirm':
    case 'authDeleteConfirm':
    case 'treeDeleteConfirm':
    case 'exampleDeleteConfirm':
    case 'exampleLoadConfirm':
    case 'exampleResponseConfirm':
      return '';
  }
}

const FIELD_ERROR_KEYS: Record<string, MessageKey> = {
  'Header conflicts with authentication': 'authHeaderConflict',
  'Secret variable was not found in this environment': 'environmentSecretVariableNotFound',
  'Only empty collections can be deleted': 'collectionDeleteNotEmpty',
  'The workspace must keep at least one collection': 'collectionDeleteLast',
  'Only empty folders can be deleted': 'folderDeleteNotEmpty',
  'targetIndex is out of bounds': 'treeIndexOutOfBounds',
  'Folder nesting depth must not exceed 8': 'treeDepthExceeded',
  'Name must not contain control characters': 'treeInvalidName',
  'Name must be 1-128 bytes after trimming whitespace': 'treeInvalidName',
  'A collection may contain at most 5000 nodes': 'treeNodeLimit',
  'Response status must be between 100 and 599': 'exampleResponseStatusInvalid',
  'Response body must be at most 262144 bytes': 'exampleResponseBodyTooLarge',
  'A request may have at most 200 saved examples': 'exampleLimitReached',
  'Example id must be ex- followed by 32 lowercase hexadecimal characters': 'exampleInvalidId',
  'At most 256 response headers are allowed': 'exampleResponseHeaderLimit',
  'Response headers must be at most 65536 bytes': 'exampleResponseHeadersTooLarge',
  'Response header names must use valid HTTP token characters': 'exampleResponseHeaderNameInvalid',
  'Response header values must not contain CR, LF or NUL': 'exampleResponseHeaderValueInvalid',
  'GraphQL variables must be a JSON object': 'graphqlVariablesInvalid',
  'GraphQL variables must be valid JSON': 'graphqlVariablesInvalid',
  'GraphQL query must not be empty': 'graphqlQueryRequired',
  'Binary body must be valid base64': 'binaryBodyInvalid',
  'Path parameter is missing an enabled value': 'pathParamMissingMessage',
  "Path parameter names must start with an ASCII letter or '_' and contain only ASCII letters, digits and '_'":
    'pathParamInvalidKey',
  'Path parameter names must be unique': 'pathParamInvalidKey',
  'Path parameter values must be at most 2048 bytes': 'pathParamValueTooLong',
  'At most 64 path parameter rows are allowed': 'pathParamLimitExceeded',
  'Multipart field names must be 1-128 bytes without control characters': 'multipartKeyInvalid',
  'Multipart file content must be valid base64': 'binaryBodyInvalid',
  'Multipart files must be at most 2097152 bytes': 'fileTooLarge',
  'Total multipart file content must be at most 4194304 bytes': 'multipartTotalTooLarge',
  'Multipart content type must be a valid media type': 'multipartContentTypeInvalid',
  'At most 32 multipart fields are allowed': 'multipartLimitExceeded',
  'Multipart file fields require a valid single file name': 'fileNameInvalid',
  'File name must be a single 1-255 byte name without path separators, control characters or Windows reserved names':
    'fileNameInvalid',
};

function fieldErrorText(message: string, t: (key: MessageKey) => string): string {
  const key = FIELD_ERROR_KEYS[message];
  return key === undefined ? message : t(key);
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
  reloadButtonRef: RefObject<HTMLButtonElement | null>;
  keepButtonRef: RefObject<HTMLButtonElement | null>;
  acceptButtonRef: RefObject<HTMLButtonElement | null>;
  envCancelButtonRef: RefObject<HTMLButtonElement | null>;
  envAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  authCancelButtonRef: RefObject<HTMLButtonElement | null>;
  authAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  treeCancelButtonRef: RefObject<HTMLButtonElement | null>;
  treeAcceptButtonRef: RefObject<HTMLButtonElement | null>;
  exampleCancelButtonRef: RefObject<HTMLButtonElement | null>;
  exampleAcceptButtonRef: RefObject<HTMLButtonElement | null>;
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
  reloadButtonRef,
  keepButtonRef,
  acceptButtonRef,
  envCancelButtonRef,
  envAcceptButtonRef,
  authCancelButtonRef,
  authAcceptButtonRef,
  treeCancelButtonRef,
  treeAcceptButtonRef,
  exampleCancelButtonRef,
  exampleAcceptButtonRef,
  reloadActionVisible,
}: ToastCardProps) {
  const [paused, setPaused] = useState(false);
  const cardRef = useRef<HTMLDivElement | null>(null);
  const envConfirm = toast.key === 'env-confirm';
  const authConfirm = toast.key === 'auth-confirm';
  const treeConfirm = toast.key === 'tree-confirm';
  const exampleConfirm = toast.key === 'example-confirm';
  const interactive =
    toast.key === 'confirm' || envConfirm || authConfirm || treeConfirm || exampleConfirm;
  const keepRef = treeConfirm
    ? treeCancelButtonRef
    : authConfirm
      ? authCancelButtonRef
      : envConfirm
        ? envCancelButtonRef
        : exampleConfirm
          ? exampleCancelButtonRef
          : keepButtonRef;
  const acceptRef = treeConfirm
    ? treeAcceptButtonRef
    : authConfirm
      ? authAcceptButtonRef
      : envConfirm
        ? envAcceptButtonRef
        : exampleConfirm
          ? exampleAcceptButtonRef
          : acceptButtonRef;
  const handleKeep = treeConfirm
    ? onTreeConfirmCancel
    : authConfirm
      ? onAuthConfirmCancel
      : envConfirm
        ? onEnvConfirmCancel
        : exampleConfirm
          ? onExampleConfirmCancel
          : onConfirmKeep;
  const handleAccept = treeConfirm
    ? onTreeConfirmAccept
    : authConfirm
      ? onAuthConfirmAccept
      : envConfirm
        ? onEnvConfirmAccept
        : exampleConfirm
          ? onExampleConfirmAccept
          : onConfirmAccept;
  const handleKeyDown = treeConfirm
    ? onTreeConfirmKeyDown
    : authConfirm
      ? onAuthConfirmKeyDown
      : envConfirm
        ? onEnvConfirmKeyDown
        : exampleConfirm
          ? onExampleConfirmKeyDown
          : onConfirmKeyDown;
  const keepLabel = treeConfirm
    ? t('requestDeleteCancel')
    : authConfirm
      ? t('authDeleteCancel')
      : envConfirm
        ? t('environmentDeleteCancel')
        : exampleConfirm
          ? toast.message.kind === 'exampleLoadConfirm'
            ? t('exampleLoadCancel')
            : toast.message.kind === 'exampleResponseConfirm'
              ? t('exampleResponseOverwriteCancel')
              : t('exampleDeleteCancel')
          : t('conflictKeepDraft');
  const acceptLabel = treeConfirm
    ? t('requestDeleteConfirm')
    : authConfirm
      ? t('authDeleteConfirm')
      : envConfirm
        ? t('environmentDeleteConfirm')
        : exampleConfirm
          ? toast.message.kind === 'exampleLoadConfirm'
            ? t('exampleLoadConfirm')
            : toast.message.kind === 'exampleResponseConfirm'
              ? t('exampleResponseOverwriteConfirm')
              : t('exampleDeleteConfirm')
          : t('conflictConfirmReload');
  const treePromptKey =
    toast.message.kind === 'treeDeleteConfirm' && toast.message.unsaved
      ? 'requestDeleteUnsavedPrompt'
      : 'requestDeletePrompt';
  const envDeletePromptKey =
    toast.message.kind === 'envDeleteConfirm' && toast.message.hasSecrets === true
      ? 'environmentDeleteSecretPrompt'
      : 'environmentDeletePrompt';
  const dialogLabel = treeConfirm
    ? t(treePromptKey)
    : authConfirm
      ? t('authDeletePrompt')
      : envConfirm
        ? t(envDeletePromptKey)
        : exampleConfirm
          ? toast.message.kind === 'exampleLoadConfirm'
            ? t('exampleLoadPrompt')
            : toast.message.kind === 'exampleResponseConfirm'
              ? t('exampleResponseOverwritePrompt')
              : t('exampleDeletePrompt')
          : t('conflictConfirmPrompt');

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
                {message.error.fieldErrors.map((issue) => (
                  <li key={`${issue.field}-${issue.message}`}>
                    {issue.field}: {fieldErrorText(issue.message, t)}
                  </li>
                ))}
              </ul>
            </>
          ) : message.kind === 'confirm' ? (
            <p className="toast-message">{t('conflictConfirmPrompt')}</p>
          ) : message.kind === 'envDeleteConfirm' ? (
            <>
              <p className="toast-message">{t(envDeletePromptKey)}</p>
              <p className="toast-field-list">{message.name}</p>
            </>
          ) : message.kind === 'authDeleteConfirm' ? (
            <>
              <p className="toast-message">{t('authDeletePrompt')}</p>
              <p className="toast-field-list">{message.name}</p>
            </>
          ) : message.kind === 'treeDeleteConfirm' ? (
            <>
              <p className="toast-message">{t(treePromptKey)}</p>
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
          ) : (
            <p className="toast-message">{messageText(message, t, errorText)}</p>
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
  reloadButtonRef,
  keepButtonRef,
  acceptButtonRef,
  envCancelButtonRef,
  envAcceptButtonRef,
  authCancelButtonRef,
  authAcceptButtonRef,
  treeCancelButtonRef,
  treeAcceptButtonRef,
  exampleCancelButtonRef,
  exampleAcceptButtonRef,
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
          reloadButtonRef={reloadButtonRef}
          keepButtonRef={keepButtonRef}
          acceptButtonRef={acceptButtonRef}
          envCancelButtonRef={envCancelButtonRef}
          envAcceptButtonRef={envAcceptButtonRef}
          authCancelButtonRef={authCancelButtonRef}
          authAcceptButtonRef={authAcceptButtonRef}
          treeCancelButtonRef={treeCancelButtonRef}
          treeAcceptButtonRef={treeAcceptButtonRef}
          exampleCancelButtonRef={exampleCancelButtonRef}
          exampleAcceptButtonRef={exampleAcceptButtonRef}
          reloadActionVisible={reloadActionVisible}
        />
      ))}
    </section>
  );
}
