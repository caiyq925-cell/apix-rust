import {
  type KeyboardEvent as ReactKeyboardEvent,
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react';
import type { ToastDraft, ToastKey, ToastMessage } from '../../toast';
import type { VariablesScope } from './model';

export type VariablesConfirmAction =
  | { kind: 'close' }
  | { kind: 'scope'; target: VariablesScope }
  | { kind: 'external-panel'; proceed: () => void }
  | { kind: 'discard-and-run'; proceed: () => void | Promise<void> };

interface Options {
  pushToast: (toast: ToastDraft) => void;
  dismissToastKey: (key: ToastKey) => void;
  onAccept: (action: VariablesConfirmAction) => void;
  toastKey?: ToastKey;
  message?: ToastMessage;
}

/** Shared safe-confirm state, focus trap and Escape handling for the variables panel. */
export function useVariablesConfirmation({
  pushToast,
  dismissToastKey,
  onAccept,
  toastKey = 'variables-confirm',
  message = { kind: 'variablesDiscardConfirm' },
}: Options) {
  const [pendingConfirm, setPendingConfirm] = useState<VariablesConfirmAction | null>(null);
  const confirmTriggerRef = useRef<HTMLElement | null>(null);
  const confirmWasOpenRef = useRef(false);
  const confirmCancelButtonRef = useRef<HTMLButtonElement | null>(null);
  const confirmAcceptButtonRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (pendingConfirm !== null) {
      confirmWasOpenRef.current = true;
      confirmCancelButtonRef.current?.focus();
      return;
    }
    if (confirmWasOpenRef.current) {
      confirmWasOpenRef.current = false;
      confirmTriggerRef.current?.focus();
    }
  }, [pendingConfirm]);

  const cancel = useCallback(() => {
    setPendingConfirm(null);
    dismissToastKey(toastKey);
  }, [dismissToastKey, toastKey]);

  useEffect(() => {
    if (pendingConfirm === null) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        cancel();
      }
    };
    document.addEventListener('keydown', handleKeyDown);
    return () => document.removeEventListener('keydown', handleKeyDown);
  }, [cancel, pendingConfirm]);

  const promptConfirm = useCallback(
    (action: VariablesConfirmAction, trigger: HTMLElement | null) => {
      confirmTriggerRef.current = trigger;
      setPendingConfirm(action);
      pushToast({
        key: toastKey,
        tone: 'warning',
        message,
        interactive: true,
      });
    },
    [message, pushToast, toastKey],
  );

  const accept = useCallback(() => {
    const pending = pendingConfirm;
    setPendingConfirm(null);
    dismissToastKey(toastKey);
    if (pending !== null) onAccept(pending);
  }, [dismissToastKey, onAccept, pendingConfirm, toastKey]);

  const handleDialogKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Tab') return;
    const cancelButton = confirmCancelButtonRef.current;
    const acceptButton = confirmAcceptButtonRef.current;
    if (cancelButton === null || acceptButton === null) return;
    event.preventDefault();
    if (document.activeElement === cancelButton) acceptButton.focus();
    else cancelButton.focus();
  };

  return {
    pendingConfirm,
    confirming: pendingConfirm !== null,
    confirmCancelButtonRef,
    confirmAcceptButtonRef,
    promptConfirm,
    cancel,
    accept,
    handleDialogKeyDown,
  };
}

export type VariablesConfirmation = ReturnType<typeof useVariablesConfirmation>;
