import {
  type KeyboardEvent as ReactKeyboardEvent,
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react';
import type { ToastDraft, ToastKey } from '../../toast';
import type { TabConfirmTarget } from './types';

interface Options {
  pushToast: (toast: ToastDraft) => void;
  dismissToastKey: (key: ToastKey) => void;
  onAccept: (target: TabConfirmTarget) => void;
  onCancel?: (target: TabConfirmTarget) => void;
}

/**
 * Single pending tab confirmation wired into the unified interactive Toast contract:
 * safe default focus on keep, Escape keeps, Tab cycles inside the two actions and cancel
 * restores focus to the triggering control.
 */
export function useTabConfirm({ pushToast, dismissToastKey, onAccept, onCancel }: Options) {
  const [pending, setPending] = useState<TabConfirmTarget | null>(null);
  const pendingRef = useRef<TabConfirmTarget | null>(null);
  const triggerRef = useRef<HTMLElement | null>(null);
  const keepRef = useRef<HTMLButtonElement | null>(null);
  const acceptRef = useRef<HTMLButtonElement | null>(null);
  const onAcceptRef = useRef(onAccept);
  onAcceptRef.current = onAccept;
  const onCancelRef = useRef(onCancel);
  onCancelRef.current = onCancel;

  const ask = useCallback(
    (target: TabConfirmTarget, trigger: HTMLElement | null) => {
      const previous = pendingRef.current;
      if (previous !== null) onCancelRef.current?.(previous);
      pendingRef.current = target;
      triggerRef.current = trigger;
      setPending(target);
      const message =
        target.kind === 'close-tab'
          ? {
              kind: 'tabCloseConfirm' as const,
              title: target.title,
              dirty: target.dirty,
              running: target.running,
            }
          : {
              kind: 'tabRefreshConfirm' as const,
              dirtyCount: target.dirtyCount,
              runningCount: target.runningCount,
            };
      pushToast({
        key: 'tab-confirm',
        tone: 'warning',
        message,
        interactive: true,
      });
    },
    [pushToast],
  );

  const cancel = useCallback(() => {
    const target = pendingRef.current;
    if (target === null) return;
    pendingRef.current = null;
    setPending(null);
    dismissToastKey('tab-confirm');
    const trigger = triggerRef.current;
    triggerRef.current = null;
    trigger?.focus();
    onCancelRef.current?.(target);
  }, [dismissToastKey]);

  const accept = useCallback(() => {
    const target = pendingRef.current;
    if (target === null) return;
    pendingRef.current = null;
    setPending(null);
    dismissToastKey('tab-confirm');
    triggerRef.current = null;
    onAcceptRef.current(target);
  }, [dismissToastKey]);

  useEffect(() => {
    if (pending === null) return;
    keepRef.current?.focus();
  }, [pending]);

  useEffect(() => {
    if (pending === null) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        cancel();
      }
    };
    document.addEventListener('keydown', handleKeyDown);
    return () => document.removeEventListener('keydown', handleKeyDown);
  }, [pending, cancel]);

  const handleKeyDown = useCallback((event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Tab') return;
    const keep = keepRef.current;
    const confirm = acceptRef.current;
    if (keep === null || confirm === null) return;
    event.preventDefault();
    if (document.activeElement === keep) confirm.focus();
    else keep.focus();
  }, []);

  return {
    pending,
    ask,
    cancel,
    accept,
    keepRef,
    acceptRef,
    handleKeyDown,
  };
}

export type TabConfirmController = ReturnType<typeof useTabConfirm>;
