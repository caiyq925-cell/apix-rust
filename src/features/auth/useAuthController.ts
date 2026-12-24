import {
  type KeyboardEvent as ReactKeyboardEvent,
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react';
import { desktopClient } from '../../contract/client';
import type {
  AuthConfig,
  AuthCreateParams,
  AuthListResponse,
  AuthMode,
  AuthOAuth2BeginResponse,
  AuthUpdateParams,
  WorkspaceOpenResponse,
} from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import type { ToastDraft, ToastKey } from '../../toast';
import { toApiError } from '../../workbench';

export interface NodeAuthDialogState {
  collectionId: string;
  nodeKind: 'collection' | 'folder';
  nodeId: string | null;
  label: string;
}

export interface NodeAuthTarget {
  kind: 'collection' | 'folder';
  id: string;
  collectionId: string;
  name: string;
}

interface Options {
  desktopReady: boolean;
  workspace: WorkspaceOpenResponse | null;
  pushToast: (toast: ToastDraft) => void;
  dismissToastKey: (key: ToastKey) => void;
  onBeforeOpenPanel: (trigger: HTMLElement | null, proceed: () => void) => void;
  onPanelOpening: () => void;
  onWorkspaceUpdated: (view: WorkspaceOpenResponse) => void;
  onDraftAuthRefCleared: (authId: string) => void;
}

export function useAuthController({
  desktopReady,
  workspace,
  pushToast,
  dismissToastKey,
  onBeforeOpenPanel,
  onPanelOpening,
  onWorkspaceUpdated,
  onDraftAuthRefCleared,
}: Options) {
  const [configs, setConfigs] = useState<AuthConfig[]>([]);
  const [panelOpen, setPanelOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [secretInputs, setSecretInputs] = useState<Record<string, string>>({});
  const [pendingDeleteId, setPendingDeleteId] = useState<string | null>(null);
  const [nodeAuthDialog, setNodeAuthDialog] = useState<NodeAuthDialogState | null>(null);
  const busyRef = useRef(false);
  const seqRef = useRef(0);
  const confirmWasOpenRef = useRef(false);
  const nodeAuthTriggerRef = useRef<HTMLElement | null>(null);
  const manageButtonRef = useRef<HTMLButtonElement | null>(null);
  const createInputRef = useRef<HTMLInputElement | null>(null);
  const deleteTriggerRef = useRef<HTMLButtonElement | null>(null);
  const confirmCancelRef = useRef<HTMLButtonElement | null>(null);
  const confirmAcceptRef = useRef<HTMLButtonElement | null>(null);
  const workspaceRef = useRef(workspace);
  workspaceRef.current = workspace;
  const confirming = pendingDeleteId !== null;

  const applyAuthList = useCallback((list: AuthListResponse) => {
    seqRef.current += 1;
    setConfigs(list.authConfigs);
  }, []);

  const loadAuthList = useCallback(async (): Promise<void> => {
    const seq = ++seqRef.current;
    try {
      const list = await desktopClient.authList();
      if (seq !== seqRef.current) return;
      setConfigs(list.authConfigs);
      dismissToastKey('auth');
    } catch (error) {
      if (seq !== seqRef.current) return;
      pushToast({
        key: 'auth',
        tone: 'error',
        message: { kind: 'api', key: 'authLoadError', error: toApiError(error) },
      });
    }
  }, [dismissToastKey, pushToast]);

  useEffect(() => {
    if (panelOpen && configs.length === 0) createInputRef.current?.focus();
  }, [configs.length, panelOpen]);

  useEffect(() => {
    if (confirming) {
      confirmWasOpenRef.current = true;
      confirmCancelRef.current?.focus();
      return;
    }
    if (confirmWasOpenRef.current) {
      confirmWasOpenRef.current = false;
      const trigger = deleteTriggerRef.current;
      if (trigger?.isConnected) trigger.focus();
      else manageButtonRef.current?.focus();
    }
  }, [confirming]);

  useEffect(() => {
    if (!confirming) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        setPendingDeleteId(null);
        dismissToastKey('auth-confirm');
      }
    };
    document.addEventListener('keydown', handleKeyDown);
    return () => document.removeEventListener('keydown', handleKeyDown);
  }, [confirming, dismissToastKey]);

  const handleConfirmDialogKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Tab') return;
    const cancel = confirmCancelRef.current;
    const accept = confirmAcceptRef.current;
    if (cancel === null || accept === null) return;
    event.preventDefault();
    if (document.activeElement === cancel) accept.focus();
    else cancel.focus();
  };

  const togglePanel = (trigger?: HTMLElement) => {
    if (panelOpen) {
      setPanelOpen(false);
      return;
    }
    onBeforeOpenPanel(trigger ?? manageButtonRef.current, () => {
      onPanelOpening();
      setPanelOpen(true);
    });
  };

  const openExternal = () => {
    onPanelOpening();
    setPanelOpen(true);
  };

  const closePanel = () => setPanelOpen(false);

  const handlePanelKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Escape' && !confirming) setPanelOpen(false);
  };

  const startBusy = (): boolean => {
    if (!desktopReady || busyRef.current) return false;
    busyRef.current = true;
    setBusy(true);
    dismissToastKey('auth');
    return true;
  };

  const endBusy = () => {
    busyRef.current = false;
    setBusy(false);
  };

  const notifyFieldError = (key: string) => {
    pushToast({
      key: 'auth',
      tone: 'error',
      message: { kind: 'plain', key: key as MessageKey },
    });
  };

  const notifyPlain = (tone: 'success' | 'error' | 'info', key: MessageKey) => {
    pushToast({ key: 'auth', tone, message: { kind: 'plain', key } });
  };

  const pushFieldOrApiError = (
    error: unknown,
    fallbackKey:
      | 'authCreateFailed'
      | 'authSaveFailed'
      | 'authSecretSaveFailed'
      | 'authOAuth2BeginFailed'
      | 'authOAuth2CompleteFailed'
      | 'authOAuth2AcquireFailed'
      | 'authOAuth2RefreshFailedAction'
      | 'authOAuth2ClearFailed',
  ) => {
    const apiError = toApiError(error);
    if (apiError.fieldErrors.length > 0) {
      pushToast({ key: 'auth', tone: 'error', message: { kind: 'fields', error: apiError } });
    } else {
      pushToast({
        key: 'auth',
        tone: 'error',
        message: { kind: 'api', key: fallbackKey, error: apiError },
      });
    }
  };

  const createAuth = async (params: AuthCreateParams): Promise<boolean> => {
    if (!startBusy()) return false;
    try {
      const list = await desktopClient.authCreate(params);
      applyAuthList(list);
      pushToast({ key: 'auth', tone: 'success', message: { kind: 'plain', key: 'authCreated' } });
      return true;
    } catch (error) {
      pushFieldOrApiError(error, 'authCreateFailed');
      return false;
    } finally {
      endBusy();
    }
  };

  const updateAuth = async (params: AuthUpdateParams): Promise<boolean> => {
    if (!startBusy()) return false;
    try {
      const list = await desktopClient.authUpdate(params);
      applyAuthList(list);
      pushToast({ key: 'auth', tone: 'success', message: { kind: 'plain', key: 'authSaved' } });
      return true;
    } catch (error) {
      const apiError = toApiError(error);
      if (apiError.code === 'SAVE_CONFLICT') {
        pushToast({
          key: 'auth',
          tone: 'error',
          message: { kind: 'plain', key: 'authSaveConflict' },
        });
        void desktopClient
          .authList()
          .then((fresh) => applyAuthList(fresh))
          .catch(() => undefined);
      } else if (apiError.fieldErrors.length > 0) {
        pushToast({ key: 'auth', tone: 'error', message: { kind: 'fields', error: apiError } });
      } else {
        pushToast({
          key: 'auth',
          tone: 'error',
          message: { kind: 'api', key: 'authSaveFailed', error: apiError },
        });
      }
      return false;
    } finally {
      endBusy();
    }
  };

  const setSecret = async (authId: string, value: string): Promise<boolean> => {
    if (!startBusy()) return false;
    try {
      const list = await desktopClient.authSetSecret({ authId, value });
      applyAuthList(list);
      setSecretInputs((current) => {
        const next = { ...current };
        delete next[authId];
        return next;
      });
      pushToast({
        key: 'auth',
        tone: 'success',
        message: { kind: 'plain', key: 'authSecretSaved' },
      });
      return true;
    } catch (error) {
      pushFieldOrApiError(error, 'authSecretSaveFailed');
      return false;
    } finally {
      endBusy();
    }
  };

  const clearSecret = async (authId: string): Promise<boolean> => {
    if (!startBusy()) return false;
    try {
      const list = await desktopClient.authClearSecret({ authId });
      applyAuthList(list);
      setSecretInputs((current) => {
        const next = { ...current };
        delete next[authId];
        return next;
      });
      pushToast({
        key: 'auth',
        tone: 'success',
        message: { kind: 'plain', key: 'authSecretCleared' },
      });
      return true;
    } catch (error) {
      pushToast({
        key: 'auth',
        tone: 'error',
        message: { kind: 'api', key: 'authSecretClearFailed', error: toApiError(error) },
      });
      return false;
    } finally {
      endBusy();
    }
  };

  const requestDelete = (auth: AuthConfig, trigger: HTMLButtonElement) => {
    if (!desktopReady || busyRef.current) return;
    deleteTriggerRef.current = trigger;
    setPendingDeleteId(auth.id);
    pushToast({
      key: 'auth-confirm',
      tone: 'warning',
      message: { kind: 'authDeleteConfirm', name: auth.name },
      interactive: true,
    });
  };

  const cancelDelete = () => {
    setPendingDeleteId(null);
    dismissToastKey('auth-confirm');
  };

  const acceptDelete = () => {
    const authId = pendingDeleteId;
    setPendingDeleteId(null);
    dismissToastKey('auth-confirm');
    if (authId === null || !startBusy()) return;
    void (async () => {
      try {
        const list = await desktopClient.authDelete({ authId });
        applyAuthList(list);
        setSecretInputs((current) => {
          const next = { ...current };
          delete next[authId];
          return next;
        });
        onDraftAuthRefCleared(authId);
        pushToast({ key: 'auth', tone: 'success', message: { kind: 'plain', key: 'authDeleted' } });
      } catch (error) {
        pushToast({
          key: 'auth',
          tone: 'error',
          message: { kind: 'api', key: 'authDeleteFailed', error: toApiError(error) },
        });
      } finally {
        endBusy();
        manageButtonRef.current?.focus();
      }
    })();
  };

  const oauth2Begin = async (authId: string): Promise<AuthOAuth2BeginResponse | null> => {
    if (!startBusy()) return null;
    try {
      const result = await desktopClient.authOAuth2Begin({ authId });
      pushToast({
        key: 'auth',
        tone: 'success',
        message: { kind: 'plain', key: 'authOAuth2BeginSuccess' },
      });
      return result;
    } catch (error) {
      pushFieldOrApiError(error, 'authOAuth2BeginFailed');
      return null;
    } finally {
      endBusy();
    }
  };

  const refreshAfterOAuth2 = async (
    action: () => Promise<AuthListResponse>,
    successKey:
      | 'authOAuth2CompleteSuccess'
      | 'authOAuth2AcquireSuccess'
      | 'authOAuth2RefreshSuccess'
      | 'authOAuth2ClearSuccess',
    fallbackKey:
      | 'authOAuth2CompleteFailed'
      | 'authOAuth2AcquireFailed'
      | 'authOAuth2RefreshFailedAction'
      | 'authOAuth2ClearFailed',
  ): Promise<boolean> => {
    if (!startBusy()) return false;
    try {
      const list = await action();
      applyAuthList(list);
      pushToast({ key: 'auth', tone: 'success', message: { kind: 'plain', key: successKey } });
      return true;
    } catch (error) {
      pushFieldOrApiError(error, fallbackKey);
      return false;
    } finally {
      endBusy();
    }
  };

  const oauth2Complete = (authId: string, callbackUrl: string) =>
    refreshAfterOAuth2(
      () => desktopClient.authOAuth2Complete({ authId, callbackUrl }),
      'authOAuth2CompleteSuccess',
      'authOAuth2CompleteFailed',
    );
  const oauth2Acquire = (authId: string) =>
    refreshAfterOAuth2(
      () => desktopClient.authOAuth2Acquire({ authId }),
      'authOAuth2AcquireSuccess',
      'authOAuth2AcquireFailed',
    );
  const oauth2Refresh = (authId: string) =>
    refreshAfterOAuth2(
      () => desktopClient.authOAuth2Refresh({ authId }),
      'authOAuth2RefreshSuccess',
      'authOAuth2RefreshFailedAction',
    );
  const oauth2Clear = (authId: string) =>
    refreshAfterOAuth2(
      () => desktopClient.authOAuth2Clear({ authId }),
      'authOAuth2ClearSuccess',
      'authOAuth2ClearFailed',
    );

  const openNodeAuth = (target: NodeAuthTarget) => {
    nodeAuthTriggerRef.current =
      document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setNodeAuthDialog({
      collectionId: target.collectionId,
      nodeKind: target.kind,
      nodeId: target.kind === 'folder' ? target.id : null,
      label: target.name,
    });
  };

  const closeNodeAuth = () => {
    setNodeAuthDialog(null);
    const trigger = nodeAuthTriggerRef.current;
    nodeAuthTriggerRef.current = null;
    if (trigger?.isConnected) trigger.focus();
  };

  const saveNodeAuth = async (
    authMode: AuthMode,
    authRef: string | null,
  ): Promise<'saved' | 'conflict' | 'error'> => {
    const dialog = nodeAuthDialog;
    if (dialog === null || busyRef.current) return 'error';
    const collection = workspaceRef.current?.collections.find(
      (item) => item.id === dialog.collectionId,
    );
    busyRef.current = true;
    setBusy(true);
    try {
      const view = await desktopClient.treeAuthUpdate({
        collectionId: dialog.collectionId,
        nodeKind: dialog.nodeKind,
        nodeId: dialog.nodeId,
        authMode,
        authRef,
        baseRevision: collection?.revision ?? null,
      });
      onWorkspaceUpdated(view);
      setNodeAuthDialog(null);
      const trigger = nodeAuthTriggerRef.current;
      nodeAuthTriggerRef.current = null;
      if (trigger?.isConnected) trigger.focus();
      pushToast({
        key: 'tree',
        tone: 'success',
        message: { kind: 'plain', key: 'treeAuthSaved' },
      });
      return 'saved';
    } catch (error) {
      const apiError = toApiError(error);
      if (apiError.code === 'SAVE_CONFLICT') return 'conflict';
      if (apiError.fieldErrors.length > 0) {
        pushToast({ key: 'auth', tone: 'error', message: { kind: 'fields', error: apiError } });
      } else {
        pushToast({
          key: 'tree',
          tone: 'error',
          message: { kind: 'api', key: 'treeAuthSaveFailed', error: apiError },
        });
      }
      return 'error';
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  };

  const reloadNodeAuth = async (): Promise<WorkspaceOpenResponse | null> => {
    try {
      const view = await desktopClient.workspaceOpen();
      onWorkspaceUpdated(view);
      return view;
    } catch (error) {
      pushToast({
        key: 'tree',
        tone: 'error',
        message: { kind: 'api', key: 'loadFailed', error: toApiError(error) },
      });
      return null;
    }
  };

  return {
    configs,
    panelOpen,
    busy,
    confirming,
    secretInputs,
    setSecretInputs,
    nodeAuthDialog,
    manageButtonRef,
    createInputRef,
    confirmCancelRef,
    confirmAcceptRef,
    handleConfirmDialogKeyDown,
    applyAuthList,
    loadAuthList,
    togglePanel,
    openExternal,
    closePanel,
    handlePanelKeyDown,
    createAuth,
    updateAuth,
    setSecret,
    clearSecret,
    requestDelete,
    cancelDelete,
    acceptDelete,
    oauth2Begin,
    oauth2Complete,
    oauth2Acquire,
    oauth2Refresh,
    oauth2Clear,
    openNodeAuth,
    closeNodeAuth,
    saveNodeAuth,
    reloadNodeAuth,
    notifyFieldError,
    notifyPlain,
  };
}

export type AuthController = ReturnType<typeof useAuthController>;
