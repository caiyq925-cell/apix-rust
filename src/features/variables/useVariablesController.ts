import {
  type KeyboardEvent as ReactKeyboardEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import type { RequestPlacement, WorkspaceOpenResponse } from '../../contract/generated';
import type { ToastDraft, ToastKey } from '../../toast';
import {
  deriveActiveCollectionId,
  EMPTY_COLLECTION_VARIABLES_STATE,
  type CollectionVariablesState,
} from './collectionScope';
import type { VariablesScope } from './model';
import { useCollectionVariables } from './useCollectionVariables';
import { useVariablesConfirmation } from './useVariablesConfirmation';
import { useGlobalsVariables } from './useGlobalsVariables';
import { useVariableGuards } from './useVariableGuards';

export type ExternalVariablesPanel =
  | 'environment'
  | 'auth'
  | 'example'
  | 'network'
  | 'importExport';

interface Options {
  desktopReady: boolean;
  workspace: WorkspaceOpenResponse | null;
  workspaceId: string | null;
  activeRequestId: string | null;
  pendingPlacement: RequestPlacement | null;
  selectedContext: { collectionId: string; folderId: string | null } | null;
  pushToast: (toast: ToastDraft) => void;
  dismissToastKey: (key: ToastKey) => void;
  onOpenEnvironmentPanel: () => void;
  onOpenAuthPanel: () => void;
  onOpenExamplePanel: () => void;
  onOpenNetworkPanel: () => void;
  onBeforeOpenPanel?: (trigger: HTMLElement | null, proceed: () => void) => void;
  onCloseOtherPanels: () => void;
}

export function useVariablesController({
  desktopReady,
  workspace,
  workspaceId,
  activeRequestId,
  pendingPlacement,
  selectedContext,
  pushToast,
  dismissToastKey,
  onOpenEnvironmentPanel,
  onOpenAuthPanel,
  onOpenExamplePanel,
  onOpenNetworkPanel,
  onBeforeOpenPanel,
  onCloseOtherPanels,
}: Options) {
  const [panelOpen, setPanelOpen] = useState(false);
  const [activeScope, setActiveScope] = useState<VariablesScope>('globals');
  const [temporaryVariables, setTemporaryVariablesState] = useState<
    import('../../contract/generated').KeyValue[]
  >([]);
  const panelButtonRef = useRef<HTMLButtonElement | null>(null);
  const panelCloseRef = useRef<HTMLButtonElement | null>(null);
  const panelWasOpenRef = useRef(false);
  const skipFocusRestoreRef = useRef(false);
  const lastWorkspaceIdRef = useRef<string | null>(null);

  const globals = useGlobalsVariables({ desktopReady, pushToast, dismissToastKey });
  const { load: loadGlobals, cancelPending: cancelGlobalsPending } = globals;
  const collections = workspace?.collections ?? [];
  const activeCollectionId = useMemo(
    () =>
      deriveActiveCollectionId(
        collections,
        activeRequestId,
        pendingPlacement?.collectionId ?? null,
        selectedContext?.collectionId ?? null,
      ),
    [collections, activeRequestId, pendingPlacement, selectedContext],
  );
  const activeCollectionName =
    collections.find((collection) => collection.id === activeCollectionId)?.name ?? null;
  const collection = useCollectionVariables({
    desktopReady,
    activeCollectionId,
    pushToast,
    dismissToastKey,
  });
  const { load: loadCollection, cancelPending: cancelCollectionPending } = collection;

  // Never show rows from a previously loaded collection under the new collection title while a
  // pending navigation/load is settling.
  const visibleCollectionState: CollectionVariablesState =
    collection.state.collectionId === activeCollectionId
      ? collection.state
      : activeCollectionId === null
        ? EMPTY_COLLECTION_VARIABLES_STATE
        : {
            collectionId: activeCollectionId,
            variables: [],
            savedVariables: [],
            revision: null,
            dirty: false,
            loading: true,
            saving: false,
            conflict: false,
          };

  useEffect(() => {
    if (!panelOpen) return;
    void loadGlobals(false);
  }, [loadGlobals, panelOpen]);

  useEffect(() => {
    if (!panelOpen) return;
    void loadCollection(activeCollectionId, false);
  }, [activeCollectionId, loadCollection, panelOpen]);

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

  useEffect(() => {
    if (
      workspaceId !== null &&
      lastWorkspaceIdRef.current !== null &&
      lastWorkspaceIdRef.current !== workspaceId
    ) {
      setTemporaryVariablesState([]);
    }
    lastWorkspaceIdRef.current = workspaceId;
  }, [workspaceId]);

  const hasUnsavedDraft = globals.state.dirty || collection.state.dirty;

  const discardAllDrafts = () => {
    globals.discard();
    collection.discard();
  };

  const closePanelNow = useCallback(() => {
    cancelGlobalsPending();
    cancelCollectionPending();
    setPanelOpen(false);
  }, [cancelCollectionPending, cancelGlobalsPending]);

  const confirmation = useVariablesConfirmation({
    pushToast,
    dismissToastKey,
    onAccept: (pending) => {
      discardAllDrafts();
      switch (pending.kind) {
        case 'close':
          closePanelNow();
          break;
        case 'scope':
          setActiveScope(pending.target);
          break;
        case 'external-panel':
          skipFocusRestoreRef.current = true;
          closePanelNow();
          pending.proceed();
          break;
        case 'discard-and-run':
          void pending.proceed();
          break;
      }
    },
  });
  const { promptConfirm } = confirmation;

  const requestClosePanel = () => {
    if (hasUnsavedDraft) {
      promptConfirm({ kind: 'close' }, panelCloseRef.current ?? panelButtonRef.current);
      return;
    }
    closePanelNow();
  };

  const handleScopeChange = (scope: VariablesScope, trigger: HTMLElement) => {
    if (scope === activeScope) return;
    if (hasUnsavedDraft) {
      promptConfirm({ kind: 'scope', target: scope }, trigger);
      return;
    }
    setActiveScope(scope);
  };

  const handlePanelKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Escape' && confirmation.pendingConfirm === null) {
      event.preventDefault();
      event.stopPropagation();
      requestClosePanel();
    }
  };

  const togglePanel = (trigger: HTMLElement | null) => {
    if (panelOpen) {
      if (hasUnsavedDraft) {
        promptConfirm({ kind: 'close' }, trigger ?? panelButtonRef.current);
        return;
      }
      closePanelNow();
      return;
    }
    const openNow = () => {
      onCloseOtherPanels();
      setActiveScope('globals');
      setPanelOpen(true);
    };
    if (onBeforeOpenPanel !== undefined) {
      onBeforeOpenPanel(trigger, openNow);
      return;
    }
    openNow();
  };

  const leaveForExternalPanel = useCallback(
    (_target: ExternalVariablesPanel, trigger: HTMLElement | null, then: () => void) => {
      if (panelOpen && hasUnsavedDraft) {
        promptConfirm({ kind: 'external-panel', proceed: then }, trigger);
        return;
      }
      if (panelOpen) closePanelNow();
      else {
        cancelGlobalsPending();
        cancelCollectionPending();
      }
      then();
    },
    [
      cancelCollectionPending,
      cancelGlobalsPending,
      closePanelNow,
      hasUnsavedDraft,
      panelOpen,
      promptConfirm,
    ],
  );

  const handleManageEnvironment = (trigger: HTMLElement) => {
    leaveForExternalPanel('environment', trigger, onOpenEnvironmentPanel);
  };

  const guards = useVariableGuards({
    panelOpen,
    collectionDirty: collection.state.dirty,
    globalsDirty: globals.state.dirty,
    activeCollectionId,
    collections,
    activeRequestId,
    pendingPlacementCollectionId: pendingPlacement?.collectionId ?? null,
    selectedCollectionId: selectedContext?.collectionId ?? null,
    promptConfirm: confirmation.promptConfirm,
  });

  const changeTemporaryVariables = useCallback(
    (rows: import('../../contract/generated').KeyValue[]) => {
      setTemporaryVariablesState(rows.map((row) => ({ ...row })));
    },
    [],
  );

  const clearTemporaryVariables = useCallback(() => setTemporaryVariablesState([]), []);

  const copyReference = useCallback(
    (reference: string) => {
      try {
        if (
          typeof navigator !== 'undefined' &&
          navigator.clipboard !== undefined &&
          typeof navigator.clipboard.writeText === 'function'
        ) {
          void navigator.clipboard
            .writeText(reference)
            .then(() => {
              pushToast({
                key: 'variables',
                tone: 'info',
                message: { kind: 'plain', key: 'variablesReferenceCopied' },
              });
            })
            .catch(() => undefined);
          return;
        }
      } catch {
        // Clipboard access is best effort; the reference stays visible and copyable.
      }
    },
    [pushToast],
  );

  const leaveForPanel = (
    target: ExternalVariablesPanel,
    trigger: HTMLElement | null,
    then?: () => void,
  ) => {
    const proceed =
      then ??
      (target === 'environment'
        ? onOpenEnvironmentPanel
        : target === 'auth'
          ? onOpenAuthPanel
          : target === 'network'
            ? onOpenNetworkPanel
            : onOpenExamplePanel);
    leaveForExternalPanel(target, trigger, proceed);
  };

  return {
    panelOpen,
    activeScope,
    panelButtonRef,
    panelCloseRef,
    togglePanel,
    requestClosePanel,
    handlePanelKeyDown,
    handleScopeChange,
    globals: {
      state: globals.state,
      change: globals.change,
      save: globals.save,
      revert: globals.revert,
      reload: globals.reload,
    },
    collection: {
      ...visibleCollectionState,
      collectionName: activeCollectionName,
      change: collection.change,
      save: collection.save,
      revert: collection.revert,
      reload: collection.reload,
    },
    activeCollectionId,
    activeCollectionName,
    collectionDirty: collection.state.dirty,
    temporaryVariables,
    changeTemporaryVariables,
    clearTemporaryVariables,
    copyReference,
    confirming: confirmation.confirming,
    confirmCancelButtonRef: confirmation.confirmCancelButtonRef,
    confirmAcceptButtonRef: confirmation.confirmAcceptButtonRef,
    handleConfirmCancel: confirmation.cancel,
    handleConfirmAccept: confirmation.accept,
    handleConfirmDialogKeyDown: confirmation.handleDialogKeyDown,
    leaveForPanel,
    handleManageEnvironment,
    ...guards,
  };
}

export type VariablesController = ReturnType<typeof useVariablesController>;
