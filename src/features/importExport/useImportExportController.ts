import {
  type ChangeEvent,
  type KeyboardEvent as ReactKeyboardEvent,
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react';
import { desktopClient } from '../../contract/client';
import type {
  ImportApplyResponse,
  ImportConflictPolicy,
  ImportFileInput,
  ImportKind,
  ImportPlanResponse,
  KeyValue,
  RequestDraft,
  RequestExportCurlResponse,
  WorkspaceOpenResponse,
} from '../../contract/generated';
import { triggerBlobDownload } from '../../responseFormat';
import type { ToastDraft, ToastKey, ToastMessage } from '../../toast';
import { readFileAsText, toApiError } from '../../workbench';
import { useVariablesConfirmation } from '../variables/useVariablesConfirmation';
import {
  buildImportPlanParams,
  deriveCurlFileName,
  initialSelectedItemIds,
  readImportFileInputs,
  updateVariableValue,
} from './importExportModel';

const IMPORT_DISCARD_MESSAGE: ToastMessage = { kind: 'importDiscardConfirm' };

interface Options {
  desktopReady: boolean;
  workspaceId: string | null;
  draft: RequestDraft;
  pushToast: (toast: ToastDraft) => void;
  dismissToastKey: (key: ToastKey) => void;
  onBeforeOpen: (trigger: HTMLElement | null, proceed: () => void) => void;
  onWorkspaceApplied: (view: WorkspaceOpenResponse) => void;
  onOpenImportedRequest: (
    view: WorkspaceOpenResponse,
    collectionId: string,
    requestId: string,
  ) => void;
}

async function copyTextToClipboard(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // fall through to the selection fallback
  }
  try {
    const textarea = document.createElement('textarea');
    textarea.value = text;
    textarea.setAttribute('readonly', '');
    textarea.style.position = 'fixed';
    textarea.style.opacity = '0';
    document.body.appendChild(textarea);
    textarea.select();
    const copied = typeof document.execCommand === 'function' && document.execCommand('copy');
    textarea.remove();
    return copied;
  } catch {
    return false;
  }
}

export function useImportExportController({
  desktopReady,
  workspaceId,
  draft,
  pushToast,
  dismissToastKey,
  onBeforeOpen,
  onWorkspaceApplied,
  onOpenImportedRequest,
}: Options) {
  const [panelOpen, setPanelOpen] = useState(false);
  const panelOpenRef = useRef(panelOpen);
  panelOpenRef.current = panelOpen;
  const panelButtonRef = useRef<HTMLButtonElement | null>(null);
  const panelCloseRef = useRef<HTMLButtonElement | null>(null);
  const panelWasOpenRef = useRef(false);
  const skipFocusRestoreRef = useRef(false);

  const [expectedKind, setExpectedKind] = useState<ImportKind>('auto');
  const [displayName, setDisplayName] = useState('');
  const [text, setText] = useState('');
  const [files, setFiles] = useState<ImportFileInput[]>([]);
  const [parsing, setParsing] = useState(false);
  const [plan, setPlan] = useState<ImportPlanResponse | null>(null);
  const [selectedIds, setSelectedIds] = useState<string[]>([]);
  const [collectionName, setCollectionName] = useState('');
  const [conflictPolicy, setConflictPolicy] = useState<ImportConflictPolicy>('skip');
  const [variables, setVariables] = useState<KeyValue[]>([]);
  const [applying, setApplying] = useState(false);
  const [discarding, setDiscarding] = useState(false);
  const [result, setResult] = useState<ImportApplyResponse | null>(null);
  const [exporting, setExporting] = useState(false);
  const [curlResult, setCurlResult] = useState<RequestExportCurlResponse | null>(null);
  const planRef = useRef<ImportPlanResponse | null>(null);
  planRef.current = plan;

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

  const previousWorkspaceRef = useRef(workspaceId);
  useEffect(() => {
    if (previousWorkspaceRef.current === workspaceId) return;
    previousWorkspaceRef.current = workspaceId;
    setPlan(null);
    setSelectedIds([]);
    setCollectionName('');
    setVariables([]);
    setResult(null);
    setCurlResult(null);
  }, [workspaceId]);

  const discardServerPlan = useCallback((planId: string | null) => {
    if (planId === null) return;
    void desktopClient.importPlanDiscard({ planId }).catch(() => undefined);
  }, []);

  const clearInputState = useCallback(() => {
    setText('');
    setFiles([]);
    setDisplayName('');
  }, []);

  const clearPlanState = useCallback(() => {
    setPlan(null);
    setSelectedIds([]);
    setCollectionName('');
    setConflictPolicy('skip');
    setVariables([]);
  }, []);

  const hasUnsavedDraft =
    plan !== null || text.trim().length > 0 || files.length > 0 || displayName.trim().length > 0;

  const closePanelNow = useCallback(() => {
    setPanelOpen(false);
  }, []);

  const discardEverything = useCallback(() => {
    discardServerPlan(planRef.current?.planId ?? null);
    clearPlanState();
    clearInputState();
  }, [clearInputState, clearPlanState, discardServerPlan]);

  const confirmation = useVariablesConfirmation({
    pushToast,
    dismissToastKey,
    toastKey: 'import-confirm',
    message: IMPORT_DISCARD_MESSAGE,
    onAccept: (pending) => {
      discardEverything();
      switch (pending.kind) {
        case 'close':
          closePanelNow();
          break;
        case 'external-panel':
          skipFocusRestoreRef.current = true;
          closePanelNow();
          pending.proceed();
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

  const togglePanel = (trigger: HTMLElement | null) => {
    if (panelOpen) {
      requestClosePanel();
      return;
    }
    onBeforeOpen(trigger, () => setPanelOpen(true));
  };

  const leaveForPanel = useCallback(
    (trigger: HTMLElement | null, then: () => void) => {
      if (panelOpenRef.current && hasUnsavedDraft) {
        confirmation.promptConfirm({ kind: 'external-panel', proceed: then }, trigger);
        return;
      }
      if (panelOpenRef.current) closePanelNow();
      then();
    },
    [closePanelNow, confirmation, hasUnsavedDraft],
  );

  const handlePanelKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Escape' && confirmation.pendingConfirm === null) {
      event.preventDefault();
      event.stopPropagation();
      requestClosePanel();
    }
  };

  const handleTextChange = (value: string) => {
    setText(value);
    if (value.length > 0 && files.length > 0) setFiles([]);
  };

  const handleFilesSelected = async (event: ChangeEvent<HTMLInputElement>, directory: boolean) => {
    const input = event.currentTarget;
    const list = input.files;
    if (list === null || list.length === 0) return;
    const read = await readImportFileInputs(list, readFileAsText, directory);
    input.value = '';
    if (read.tooLarge) {
      pushToast({
        key: 'import',
        tone: 'error',
        message: { kind: 'plain', key: 'importFileTooLarge' },
      });
      return;
    }
    setFiles(read.files);
    if (read.files.length > 0) setText('');
  };

  const clearInput = () => {
    clearInputState();
  };

  const parsePreview = async () => {
    if (!desktopReady || parsing) return;
    if (files.length === 0 && text.trim().length === 0) {
      pushToast({
        key: 'import',
        tone: 'error',
        message: { kind: 'plain', key: 'importInvalidError' },
      });
      return;
    }
    setParsing(true);
    try {
      const response = await desktopClient.importPlanCreate(
        buildImportPlanParams({ expectedKind, displayName, text, files }),
      );
      const previousPlanId = planRef.current?.planId ?? null;
      if (previousPlanId !== null && previousPlanId !== response.planId) {
        discardServerPlan(previousPlanId);
      }
      setPlan(response);
      setSelectedIds(initialSelectedItemIds(response));
      setCollectionName(response.collectionName);
      setVariables(response.collectionVariables.map((row) => ({ ...row })));
      setConflictPolicy('skip');
      setResult(null);
    } catch (error) {
      pushToast({
        key: 'import',
        tone: 'error',
        message: { kind: 'api', key: 'importParseFailed', error: toApiError(error) },
      });
    } finally {
      setParsing(false);
    }
  };

  const toggleItem = (itemId: string) => {
    setSelectedIds((previous) =>
      previous.includes(itemId) ? previous.filter((id) => id !== itemId) : [...previous, itemId],
    );
  };

  const changeVariable = (key: string, value: string) => {
    setVariables((previous) => updateVariableValue(previous, key, value));
  };

  const discardPlan = async () => {
    const current = planRef.current;
    if (!desktopReady || current === null || discarding) return;
    setDiscarding(true);
    try {
      await desktopClient.importPlanDiscard({ planId: current.planId });
      clearPlanState();
      pushToast({
        key: 'import',
        tone: 'success',
        message: { kind: 'plain', key: 'importDiscardSuccess' },
      });
    } catch (error) {
      const apiError = toApiError(error);
      if (apiError.code === 'IMPORT_PLAN_EXPIRED' || apiError.code === 'IMPORT_PLAN_NOT_FOUND') {
        clearPlanState();
      }
      pushToast({
        key: 'import',
        tone: 'error',
        message: { kind: 'api', key: 'importDiscardFailed', error: apiError },
      });
    } finally {
      setDiscarding(false);
    }
  };

  const applyImport = async () => {
    const current = planRef.current;
    if (!desktopReady || current === null || applying) return;
    if (selectedIds.length === 0) {
      pushToast({
        key: 'import',
        tone: 'error',
        message: { kind: 'plain', key: 'importSelectAtLeastOne' },
      });
      return;
    }
    setApplying(true);
    try {
      const orderedIds = current.items
        .map((item) => item.itemId)
        .filter((itemId) => selectedIds.includes(itemId));
      const response = await desktopClient.importApply({
        planId: current.planId,
        selectedItemIds: orderedIds,
        collectionName,
        conflictPolicy,
        ...(variables.length > 0 ? { variables: variables.map((row) => ({ ...row })) } : {}),
      });
      setResult(response);
      clearPlanState();
      clearInputState();
      onWorkspaceApplied(response.workspace);
      if (response.firstRequestId !== null) {
        onOpenImportedRequest(response.workspace, response.collectionId, response.firstRequestId);
      }
      pushToast({
        key: 'import',
        tone: 'success',
        message: { kind: 'plain', key: 'importApplySuccess' },
      });
    } catch (error) {
      pushToast({
        key: 'import',
        tone: 'error',
        message: { kind: 'api', key: 'importApplyFailed', error: toApiError(error) },
      });
    } finally {
      setApplying(false);
    }
  };

  const fetchCurl = async (download: boolean) => {
    if (!desktopReady || exporting) return;
    setExporting(true);
    try {
      const response = await desktopClient.requestExportCurl({ draft });
      setCurlResult(response);
      if (download) {
        triggerBlobDownload(
          new Blob([response.curl], { type: 'text/x-shellscript;charset=utf-8' }),
          deriveCurlFileName(draft),
        );
      } else {
        const copied = await copyTextToClipboard(response.curl);
        if (!copied) throw new Error('clipboard unavailable');
        pushToast({
          key: 'export',
          tone: 'success',
          message: { kind: 'plain', key: 'exportCopied' },
        });
      }
    } catch (error) {
      const apiError = toApiError(error);
      pushToast({
        key: 'export',
        tone: 'error',
        message: { kind: 'api', key: 'exportFailed', error: apiError },
      });
    } finally {
      setExporting(false);
    }
  };

  return {
    panelOpen,
    panelButtonRef,
    panelCloseRef,
    togglePanel,
    leaveForPanel,
    requestClosePanel,
    handlePanelKeyDown,
    confirming: confirmation.confirming,
    confirmCancelButtonRef: confirmation.confirmCancelButtonRef,
    confirmAcceptButtonRef: confirmation.confirmAcceptButtonRef,
    handleConfirmCancel: confirmation.cancel,
    handleConfirmAccept: confirmation.accept,
    handleConfirmDialogKeyDown: confirmation.handleDialogKeyDown,
    expectedKind,
    setExpectedKind,
    displayName,
    setDisplayName,
    text,
    handleTextChange,
    files,
    handleFilesSelected,
    clearInput,
    parsing,
    parsePreview,
    plan,
    selectedIds,
    toggleItem,
    collectionName,
    setCollectionName,
    conflictPolicy,
    setConflictPolicy,
    variables,
    changeVariable,
    applying,
    applyImport,
    discarding,
    discardPlan,
    result,
    exporting,
    curlResult,
    fetchCurl,
  };
}

export type ImportExportController = ReturnType<typeof useImportExportController>;
