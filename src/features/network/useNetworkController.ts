import {
  type KeyboardEvent as ReactKeyboardEvent,
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react';
import type { ToastDraft, ToastKey, ToastMessage } from '../../toast';
import { useVariablesConfirmation } from '../variables/useVariablesConfirmation';
import { useNetworkStore } from './useNetworkStore';

const NETWORK_CONFIRM_MESSAGE: ToastMessage = { kind: 'networkDiscardConfirm' };

interface Options {
  desktopReady: boolean;
  workspaceId: string | null;
  pushToast: (toast: ToastDraft) => void;
  dismissToastKey: (key: ToastKey) => void;
  onBeforeOpen: (trigger: HTMLElement | null, proceed: () => void) => void;
}

export function useNetworkController({
  desktopReady,
  workspaceId,
  pushToast,
  dismissToastKey,
  onBeforeOpen,
}: Options) {
  const store = useNetworkStore({ desktopReady, workspaceId, pushToast, dismissToastKey });
  const { load, dirty, discardDraft } = store;
  const [panelOpen, setPanelOpen] = useState(false);
  const panelOpenRef = useRef(panelOpen);
  panelOpenRef.current = panelOpen;
  const panelButtonRef = useRef<HTMLButtonElement | null>(null);
  const panelCloseRef = useRef<HTMLButtonElement | null>(null);
  const panelWasOpenRef = useRef(false);
  const skipFocusRestoreRef = useRef(false);
  useEffect(() => {
    if (panelOpen) {
      panelWasOpenRef.current = true;
      panelCloseRef.current?.focus();
      return;
    }
    if (panelWasOpenRef.current) {
      panelWasOpenRef.current = false;
      if (skipFocusRestoreRef.current) {
        skipFocusRestoreRef.current = false;
      } else {
        panelButtonRef.current?.focus();
      }
    }
  }, [panelOpen]);

  const hasUnsavedDraft = dirty;

  const closePanelNow = useCallback(() => {
    setPanelOpen(false);
  }, []);

  const confirmation = useVariablesConfirmation({
    pushToast,
    dismissToastKey,
    toastKey: 'network-confirm',
    message: NETWORK_CONFIRM_MESSAGE,
    onAccept: (pending) => {
      discardDraft();
      switch (pending.kind) {
        case 'close':
          closePanelNow();
          break;
        case 'external-panel':
          skipFocusRestoreRef.current = true;
          closePanelNow();
          pending.proceed();
          break;
        case 'discard-and-run':
          void pending.proceed();
          break;
        default:
          break;
      }
    },
  });

  const requestClosePanel = () => {
    if (hasUnsavedDraft) {
      confirmation.promptConfirm(
        { kind: 'close' },
        panelCloseRef.current ?? panelButtonRef.current,
      );
      return;
    }
    closePanelNow();
  };

  const openPanelDirect = useCallback(() => {
    setPanelOpen(true);
    void load(false);
  }, [load]);

  const togglePanel = (trigger: HTMLElement | null) => {
    if (panelOpen) {
      if (hasUnsavedDraft) {
        confirmation.promptConfirm({ kind: 'close' }, trigger ?? panelButtonRef.current);
        return;
      }
      closePanelNow();
      return;
    }
    onBeforeOpen(trigger, () => {
      setPanelOpen(true);
      void load(false);
    });
  };

  const handlePanelKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Escape' && confirmation.pendingConfirm === null) {
      event.preventDefault();
      event.stopPropagation();
      requestClosePanel();
    }
  };

  const leaveForPanel = useCallback(
    (trigger: HTMLElement | null, then: () => void) => {
      if (panelOpenRef.current && dirty) {
        confirmation.promptConfirm({ kind: 'external-panel', proceed: then }, trigger);
        return;
      }
      if (panelOpenRef.current) closePanelNow();
      then();
    },
    [closePanelNow, confirmation, dirty],
  );

  const guardWorkspaceRefresh = useCallback(
    (trigger: HTMLElement | null, proceed: () => void | Promise<void>): Promise<void> => {
      if (panelOpenRef.current && dirty) {
        confirmation.promptConfirm({ kind: 'discard-and-run', proceed }, trigger);
        return Promise.resolve();
      }
      return Promise.resolve(proceed());
    },
    [confirmation, dirty],
  );

  return {
    ...store,
    panelOpen,
    panelButtonRef,
    panelCloseRef,
    togglePanel,
    openPanelDirect,
    requestClosePanel,
    handlePanelKeyDown,
    leaveForPanel,
    guardWorkspaceRefresh,
    confirming: confirmation.confirming,
    confirmCancelButtonRef: confirmation.confirmCancelButtonRef,
    confirmAcceptButtonRef: confirmation.confirmAcceptButtonRef,
    handleConfirmCancel: confirmation.cancel,
    handleConfirmAccept: confirmation.accept,
    handleConfirmDialogKeyDown: confirmation.handleDialogKeyDown,
  };
}

export type NetworkController = ReturnType<typeof useNetworkController>;
