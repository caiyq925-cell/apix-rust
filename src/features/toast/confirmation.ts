import type { KeyboardEvent as ReactKeyboardEvent, RefObject } from 'react';
import type { MessageKey } from '../../i18n';
import type { ToastItem, ToastKey } from '../../toast';

export interface ToastConfirmCallbacks {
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
}

export interface ToastConfirmRefs {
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
}

export interface ToastConfirmation {
  interactive: boolean;
  keepRef: RefObject<HTMLButtonElement | null>;
  acceptRef: RefObject<HTMLButtonElement | null>;
  handleKeep: () => void;
  handleAccept: () => void;
  handleKeyDown: (event: ReactKeyboardEvent<HTMLDivElement>) => void;
  keepLabel: string;
  acceptLabel: string;
  dialogLabel: string;
}

const INTERACTIVE_KEYS: ToastKey[] = [
  'confirm',
  'tab-confirm',
  'env-confirm',
  'auth-confirm',
  'tree-confirm',
  'example-confirm',
  'variables-confirm',
  'network-confirm',
  'import-confirm',
];

export function isInteractiveToastKey(key: ToastKey): boolean {
  return INTERACTIVE_KEYS.includes(key);
}

function tKey(key: MessageKey, t: (key: MessageKey) => string): string {
  return t(key);
}

export function resolveToastConfirmation(
  toast: ToastItem,
  t: (key: MessageKey) => string,
  callbacks: ToastConfirmCallbacks,
  refs: ToastConfirmRefs,
): ToastConfirmation {
  const key = toast.key;
  const interactive = isInteractiveToastKey(key);
  const keepRefs: Partial<Record<ToastKey, RefObject<HTMLButtonElement | null>>> = {
    confirm: refs.keepButtonRef,
    'tab-confirm': refs.tabCancelButtonRef,
    'env-confirm': refs.envCancelButtonRef,
    'auth-confirm': refs.authCancelButtonRef,
    'tree-confirm': refs.treeCancelButtonRef,
    'example-confirm': refs.exampleCancelButtonRef,
    'variables-confirm': refs.variablesCancelButtonRef,
    'network-confirm': refs.networkCancelButtonRef,
    'import-confirm': refs.importCancelButtonRef,
  };
  const acceptRefs: Partial<Record<ToastKey, RefObject<HTMLButtonElement | null>>> = {
    confirm: refs.acceptButtonRef,
    'tab-confirm': refs.tabAcceptButtonRef,
    'env-confirm': refs.envAcceptButtonRef,
    'auth-confirm': refs.authAcceptButtonRef,
    'tree-confirm': refs.treeAcceptButtonRef,
    'example-confirm': refs.exampleAcceptButtonRef,
    'variables-confirm': refs.variablesAcceptButtonRef,
    'network-confirm': refs.networkAcceptButtonRef,
    'import-confirm': refs.importAcceptButtonRef,
  };
  const keepHandlers: Partial<Record<ToastKey, () => void>> = {
    confirm: callbacks.onConfirmKeep,
    'tab-confirm': callbacks.onTabConfirmKeep,
    'env-confirm': callbacks.onEnvConfirmCancel,
    'auth-confirm': callbacks.onAuthConfirmCancel,
    'tree-confirm': callbacks.onTreeConfirmCancel,
    'example-confirm': callbacks.onExampleConfirmCancel,
    'variables-confirm': callbacks.onVariablesConfirmCancel,
    'network-confirm': callbacks.onNetworkConfirmCancel,
    'import-confirm': callbacks.onImportConfirmCancel,
  };
  const acceptHandlers: Partial<Record<ToastKey, () => void>> = {
    confirm: callbacks.onConfirmAccept,
    'tab-confirm': callbacks.onTabConfirmAccept,
    'env-confirm': callbacks.onEnvConfirmAccept,
    'auth-confirm': callbacks.onAuthConfirmAccept,
    'tree-confirm': callbacks.onTreeConfirmAccept,
    'example-confirm': callbacks.onExampleConfirmAccept,
    'variables-confirm': callbacks.onVariablesConfirmAccept,
    'network-confirm': callbacks.onNetworkConfirmAccept,
    'import-confirm': callbacks.onImportConfirmAccept,
  };
  const keyDownHandlers: Partial<
    Record<ToastKey, (event: ReactKeyboardEvent<HTMLDivElement>) => void>
  > = {
    confirm: callbacks.onConfirmKeyDown,
    'tab-confirm': callbacks.onTabConfirmKeyDown,
    'env-confirm': callbacks.onEnvConfirmKeyDown,
    'auth-confirm': callbacks.onAuthConfirmKeyDown,
    'tree-confirm': callbacks.onTreeConfirmKeyDown,
    'example-confirm': callbacks.onExampleConfirmKeyDown,
    'variables-confirm': callbacks.onVariablesConfirmKeyDown,
    'network-confirm': callbacks.onNetworkConfirmKeyDown,
    'import-confirm': callbacks.onImportConfirmKeyDown,
  };
  const keepRef = keepRefs[key] ?? refs.keepButtonRef;
  const acceptRef = acceptRefs[key] ?? refs.acceptButtonRef;
  const handleKeep = keepHandlers[key] ?? callbacks.onConfirmKeep;
  const handleAccept = acceptHandlers[key] ?? callbacks.onConfirmAccept;
  const handleKeyDown = keyDownHandlers[key] ?? callbacks.onConfirmKeyDown;
  const messageKind = toast.message.kind;
  const keepLabel =
    key === 'tab-confirm'
      ? messageKind === 'tabRefreshConfirm'
        ? tKey('tabRefreshKeep', t)
        : tKey('tabCloseKeep', t)
      : key === 'import-confirm'
        ? tKey('importKeepDraft', t)
        : key === 'network-confirm'
          ? tKey('networkKeepDraft', t)
          : key === 'variables-confirm'
            ? tKey('variablesKeepDraft', t)
            : key === 'tree-confirm'
              ? tKey('requestDeleteCancel', t)
              : key === 'auth-confirm'
                ? tKey('authDeleteCancel', t)
                : key === 'env-confirm'
                  ? tKey('environmentDeleteCancel', t)
                  : key === 'example-confirm'
                    ? messageKind === 'exampleLoadConfirm'
                      ? tKey('exampleLoadCancel', t)
                      : messageKind === 'exampleResponseConfirm'
                        ? tKey('exampleResponseOverwriteCancel', t)
                        : tKey('exampleDeleteCancel', t)
                    : tKey('conflictKeepDraft', t);
  const acceptLabel =
    key === 'tab-confirm'
      ? messageKind === 'tabRefreshConfirm'
        ? tKey('tabRefreshConfirm', t)
        : tKey('tabCloseConfirm', t)
      : key === 'import-confirm'
        ? tKey('importDiscardDraft', t)
        : key === 'network-confirm'
          ? tKey('networkDiscardDraft', t)
          : key === 'variables-confirm'
            ? tKey('variablesDiscardDraft', t)
            : key === 'tree-confirm'
              ? tKey('requestDeleteConfirm', t)
              : key === 'auth-confirm'
                ? tKey('authDeleteConfirm', t)
                : key === 'env-confirm'
                  ? tKey('environmentDeleteConfirm', t)
                  : key === 'example-confirm'
                    ? messageKind === 'exampleLoadConfirm'
                      ? tKey('exampleLoadConfirm', t)
                      : messageKind === 'exampleResponseConfirm'
                        ? tKey('exampleResponseOverwriteConfirm', t)
                        : tKey('exampleDeleteConfirm', t)
                    : tKey('conflictConfirmReload', t);
  const treePromptKey =
    toast.message.kind === 'treeDeleteConfirm' && toast.message.unsaved
      ? 'requestDeleteUnsavedPrompt'
      : 'requestDeletePrompt';
  const envPromptKey =
    toast.message.kind === 'envDeleteConfirm' && toast.message.hasSecrets === true
      ? 'environmentDeleteSecretPrompt'
      : 'environmentDeletePrompt';
  const dialogLabel =
    key === 'tab-confirm'
      ? messageKind === 'tabRefreshConfirm'
        ? tKey('tabRefreshDiscardPrompt', t)
        : messageKind === 'tabCloseConfirm' && toast.message.kind === 'tabCloseConfirm'
          ? toast.message.dirty && toast.message.running
            ? tKey('tabCloseDirtyRunningPrompt', t)
            : toast.message.running
              ? tKey('tabCloseRunningPrompt', t)
              : tKey('tabCloseDirtyPrompt', t)
          : tKey('tabCloseDirtyPrompt', t)
      : key === 'import-confirm'
        ? tKey('importDraftDiscardPrompt', t)
        : key === 'network-confirm'
          ? tKey('networkDraftDiscardPrompt', t)
          : key === 'variables-confirm'
            ? tKey('variablesDraftDiscardPrompt', t)
            : key === 'tree-confirm'
              ? tKey(treePromptKey, t)
              : key === 'auth-confirm'
                ? tKey('authDeletePrompt', t)
                : key === 'env-confirm'
                  ? tKey(envPromptKey, t)
                  : key === 'example-confirm'
                    ? messageKind === 'exampleLoadConfirm'
                      ? tKey('exampleLoadPrompt', t)
                      : messageKind === 'exampleResponseConfirm'
                        ? tKey('exampleResponseOverwritePrompt', t)
                        : tKey('exampleDeletePrompt', t)
                    : tKey('conflictConfirmPrompt', t);
  return {
    interactive,
    keepRef,
    acceptRef,
    handleKeep,
    handleAccept,
    handleKeyDown,
    keepLabel,
    acceptLabel,
    dialogLabel,
  };
}
