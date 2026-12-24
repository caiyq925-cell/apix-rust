import {
  type CSSProperties,
  type FormEvent as ReactFormEvent,
  type KeyboardEvent as ReactKeyboardEvent,
  type MouseEvent as ReactMouseEvent,
  type ReactNode,
  type PointerEvent as ReactPointerEvent,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import {
  type ActiveModule,
  type CachedBodyDraft,
  clampSplitRatio,
  type EditorTab,
  type EnvironmentDraftState,
  EXAMPLE_DETAIL_FALLBACK_BATCH,
  type ExampleConfirmState,
  type ExampleDetail,
  type ExampleDialogState,
  type ExampleResponseView,
  type HealthState,
  type HistoryDetail,
  type IndependentBodyKind,
  isIndependentBodyKind,
  loadSplitRatio,
  MAX_SPLIT_RATIO,
  MIN_SPLIT_RATIO,
  persistSplitRatio,
  type RenameTarget,
  type RequestLoadSource,
  type ResponseTab,
  type Theme,
  type TreeConfirmTarget,
  type TreeDialogState,
  type TreeMenuState,
  type TreeSelection,
} from './appModel';
import { KeyValueEditor } from './components/KeyValueEditor';
import { desktopClient } from './contract/client';
import {
  type ApiError,
  BODY_PAGE_MAX_BYTES,
  type BodySlice,
  type CollectionNode,
  type CollectionSummary,
  type EnvironmentListResponse,
  type ExecutionEvent,
  type HistoryItem,
  IPC_CONTRACT_VERSION,
  type KeyValue,
  MAX_BINARY_BODY_BYTES,
  MAX_GRAPHQL_OPERATION_NAME_BYTES,
  MAX_GRAPHQL_VARIABLES_BYTES,
  MAX_MULTIPART_FIELDS,
  MAX_MULTIPART_FILE_BYTES,
  MAX_MULTIPART_KEY_BYTES,
  MAX_MULTIPART_TEXT_BYTES,
  MAX_MULTIPART_TOTAL_FILE_BYTES,
  MAX_PATH_PARAM_VALUE_BYTES,
  MAX_PATH_PARAMS,
  type MultipartField,
  type MultipartFieldKind,
  type RequestDraft,
  type RequestNetwork,
  type RequestPlacement,
  type SavedExampleListResponse,
  type SavedExampleResponse,
  type SavedExampleSummary,
  WORKSPACE_FORMAT_VERSION,
  type WorkspaceOpenResponse,
} from './contract/generated';
import { formatByteSize, httpReason } from './displayFormat';
import {
  collectDescendantFolderIds,
  collectFolderPaths,
  collectRequestIdsFromTree,
  type FolderNode,
  findFolderAncestorIds,
  findFolderInNodes,
  flattenVisibleTree,
  loadCollapsedTree,
  locateNode,
  requestFullTitle,
  requestRowText,
  TREE_COLLAPSED_STORAGE_KEY,
  treeCollectionKey,
  treeFolderKey,
  treeRequestKey,
  type VisibleTreeItem,
} from './features/collections/treeModel';
import { AuthPanel } from './features/auth/AuthPanel';
import { NodeAuthDialog } from './features/auth/NodeAuthDialog';
import { RequestAuthControl } from './features/auth/RequestAuthControl';
import { RequestAuthStatus } from './features/auth/RequestAuthStatus';
import { type AuthController, useAuthController } from './features/auth/useAuthController';
import { EnvironmentVariableEditor } from './features/environment/EnvironmentVariableEditor';
import { ImportExportArea } from './features/importExport/ImportExportArea';
import {
  type ImportExportController,
  useImportExportController,
} from './features/importExport/useImportExportController';
import { importedRequestLocation } from './features/importExport/importExportModel';
import { NetworkArea } from './features/network/NetworkArea';
import { NetworkRequestTab } from './features/network/NetworkRequestTab';
import { applyRequestNetworkOverride } from './features/network/networkModel';
import {
  type NetworkController,
  useNetworkController,
} from './features/network/useNetworkController';
import { apiErrorText } from './features/toast/errorMapping';
import { useUnresolvedFocus } from './features/variables/useUnresolvedFocus';
import { useVariablesController } from './features/variables/useVariablesController';
import { VariablesArea } from './features/variables/VariablesArea';
import { type Language, type MessageKey, translate } from './i18n';
import {
  ChevronIcon,
  CloseIcon,
  FolderIcon,
  HistoryIcon,
  MoreIcon,
  PlusIcon,
  RefreshIcon,
  RequestsIcon,
  SaveIcon,
} from './icons';
import { chipToneForHistory, chipToneForState, toneForHttpStatus } from './presentation';
import {
  deriveDownloadFileName,
  findSearchMatches,
  formatJsonText,
  htmlPreviewSrcDoc,
  isHtmlContentType,
  isJsonContentType,
  jsonSegments,
  looksLikeJsonBody,
  type ResponseView,
  responseContentType,
  type SearchMatch,
  triggerBlobDownload,
} from './responseFormat';
import { Toasts } from './Toasts';
import {
  dismissToast,
  dismissToasts,
  type ToastDraft,
  type ToastItem,
  type ToastKey,
  toastLifetime,
  upsertToast,
} from './toast';
import {
  applyCancelError,
  applyCancelIntent,
  applyCancelResult,
  applyExecuteRejection,
  applyExecuteResponse,
  applyExecutionEvent,
  type BulkHeaderIssue,
  base64DecodedByteLength,
  beginCancelRequest,
  blankDraft,
  buildRequestExecuteParams,
  canAcceptNewExecution,
  decodeBase64Text,
  defaultResponseExampleName,
  draftFromDefinition,
  draftFromExample,
  type ExecutionState,
  exampleCopyName,
  exampleResponseFromExecution,
  isTerminalPhase,
  MAX_RESPONSE_DOWNLOAD_BYTES,
  newExecutionState,
  newMultipartField,
  normalizeTimeoutInput,
  parseBulkHeaders,
  readFileAsBase64,
  resolvePathPlaceholders,
  savedExampleRequestFromDraft,
  serializeBulkHeaders,
  toApiError,
  withTemporaryVariables,
} from './workbench';
import './styles.css';
export function App() {
  const [language, setLanguage] = useState<Language>('zh');
  const [theme, setTheme] = useState<Theme>('dark');
  const [health, setHealth] = useState<HealthState>({ state: 'checking' });
  const [workspace, setWorkspace] = useState<WorkspaceOpenResponse | null>(null);
  const [workspaceLoading, setWorkspaceLoading] = useState(true);
  const [environmentList, setEnvironmentList] = useState<EnvironmentListResponse>({
    environments: [],
    activeEnvironmentId: null,
  });
  const [environmentPanelOpen, setEnvironmentPanelOpen] = useState(false);
  const [environmentDraft, setEnvironmentDraft] = useState<EnvironmentDraftState | null>(null);
  const [environmentDirty, setEnvironmentDirty] = useState(false);
  const [environmentSaving, setEnvironmentSaving] = useState(false);
  const [environmentSwitching, setEnvironmentSwitching] = useState(false);
  const [newEnvironmentName, setNewEnvironmentName] = useState('');
  const [environmentSecretInputs, setEnvironmentSecretInputs] = useState<Record<string, string>>(
    {},
  );
  const [environmentSecretBusy, setEnvironmentSecretBusy] = useState(false);
  const environmentSecretBusyRef = useRef(false);
  const [collapsedTree, setCollapsedTree] = useState<Set<string>>(loadCollapsedTree);
  const [selectedContext, setSelectedContext] = useState<TreeSelection | null>(null);
  const [treeMenu, setTreeMenu] = useState<TreeMenuState | null>(null);
  const [renameTarget, setRenameTarget] = useState<RenameTarget | null>(null);
  const [renameValue, setRenameValue] = useState('');
  const [treeDialog, setTreeDialog] = useState<TreeDialogState | null>(null);
  const [treeDialogName, setTreeDialogName] = useState('');
  const [treeMoveTargetId, setTreeMoveTargetId] = useState('');
  const [pendingPlacement, setPendingPlacement] = useState<RequestPlacement | null>(null);
  const [treeFocusedKey, setTreeFocusedKey] = useState<string | null>(null);
  const [pendingTreeFocusKey, setPendingTreeFocusKey] = useState<string | null>(null);
  const [treeConfirmTarget, setTreeConfirmTarget] = useState<TreeConfirmTarget | null>(null);
  const [treeBusy, setTreeBusy] = useState(false);
  const [draft, setDraft] = useState<RequestDraft>(blankDraft);
  const [activeRequestId, setActiveRequestId] = useState<string | null>(null);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [editorTab, setEditorTab] = useState<EditorTab>('headers');
  const [responseTab, setResponseTab] = useState<ResponseTab>('body');
  const [splitRatio, setSplitRatio] = useState<number>(loadSplitRatio);
  const [responseView, setResponseView] = useState<ResponseView>('raw');
  const [execution, setExecution] = useState<ExecutionState | null>(null);
  const [history, setHistory] = useState<HistoryItem[]>([]);
  const [historyCursor, setHistoryCursor] = useState<string | null>(null);
  const [historyLoading, setHistoryLoading] = useState(false);
  const [historyDetail, setHistoryDetail] = useState<HistoryDetail | null>(null);
  const [activeModule, setActiveModule] = useState<ActiveModule>('request');
  const [toasts, setToasts] = useState<ToastItem[]>([]);
  const startedRef = useRef(false);
  const refreshedExecutionRef = useRef<string | null>(null);
  const executionRef = useRef<ExecutionState | null>(null);
  const contentRef = useRef<HTMLElement | null>(null);
  const runCounterRef = useRef(0);
  const savingRef = useRef(false);
  const draftContextRef = useRef(0);
  const draftContentVersionRef = useRef(0);
  const loadSeqRef = useRef(0);
  const workspaceSeqRef = useRef(0);
  const toastSeqRef = useRef(0);
  const conflictReloadButtonRef = useRef<HTMLButtonElement | null>(null);
  const conflictKeepButtonRef = useRef<HTMLButtonElement | null>(null);
  const conflictConfirmButtonRef = useRef<HTMLButtonElement | null>(null);
  const conflictWasOpenRef = useRef(false);
  const environmentSeqRef = useRef(0);
  const environmentContentVersionRef = useRef(0);
  const environmentSavingRef = useRef(false);
  const environmentConfirmWasOpenRef = useRef(false);
  const envDeleteButtonRef = useRef<HTMLButtonElement | null>(null);
  const envConfirmCancelButtonRef = useRef<HTMLButtonElement | null>(null);
  const envConfirmAcceptButtonRef = useRef<HTMLButtonElement | null>(null);
  const envCreateInputRef = useRef<HTMLInputElement | null>(null);
  const authRef = useRef<AuthController | null>(null);
  const draftRef = useRef(draft);
  draftRef.current = draft;
  const variablesRef = useRef<ReturnType<typeof useVariablesController> | null>(null);
  const historyAnnouncementsRef = useRef<Set<string>>(new Set());
  const treeItemRefs = useRef<Map<string, HTMLDivElement>>(new Map());
  const renameInputRef = useRef<HTMLInputElement | null>(null);
  const treeDialogInputRef = useRef<HTMLInputElement | null>(null);
  const treeDialogSelectRef = useRef<HTMLSelectElement | null>(null);
  const treeDeleteTriggerRef = useRef<HTMLElement | null>(null);
  const treeConfirmWasOpenRef = useRef(false);
  const treeConfirmCancelButtonRef = useRef<HTMLButtonElement | null>(null);
  const treeConfirmAcceptButtonRef = useRef<HTMLButtonElement | null>(null);
  const treeBusyRef = useRef(false);
  const [exampleList, setExampleList] = useState<SavedExampleListResponse | null>(null);
  const [exampleDetails, setExampleDetails] = useState<Record<string, ExampleDetail>>({});
  const [examplePanelOpen, setExamplePanelOpen] = useState(false);
  const [exampleLoading, setExampleLoading] = useState(false);
  const [exampleBusy, setExampleBusy] = useState(false);
  const [exampleDialog, setExampleDialog] = useState<ExampleDialogState | null>(null);
  const [exampleDialogName, setExampleDialogName] = useState('');
  const [exampleDialogInvalid, setExampleDialogInvalid] = useState(false);
  const [pendingExampleConfirm, setPendingExampleConfirm] = useState<ExampleConfirmState | null>(
    null,
  );
  const [exampleResponseView, setExampleResponseView] = useState<ExampleResponseView | null>(null);
  const exampleSeqRef = useRef(0);
  const exampleBusyRef = useRef(false);
  const activeRequestIdRef = useRef<string | null>(null);
  const examplePanelWasOpenRef = useRef(false);
  const exampleShouldRestoreFocusRef = useRef(false);
  const examplePanelButtonRef = useRef<HTMLButtonElement | null>(null);
  const examplePanelCloseRef = useRef<HTMLButtonElement | null>(null);
  const exampleDialogWasOpenRef = useRef(false);
  const exampleDialogInputRef = useRef<HTMLInputElement | null>(null);
  const exampleDialogTriggerRef = useRef<HTMLElement | null>(null);
  const exampleConfirmWasOpenRef = useRef(false);
  const exampleConfirmTriggerRef = useRef<HTMLElement | null>(null);
  const exampleConfirmCancelButtonRef = useRef<HTMLButtonElement | null>(null);
  const exampleConfirmAcceptButtonRef = useRef<HTMLButtonElement | null>(null);
  const examplePanelRef = useRef<HTMLDivElement | null>(null);
  const exampleRowRefs = useRef<Map<string, HTMLElement>>(new Map());
  const exampleDetailRequestsRef = useRef<Map<string, number>>(new Map());
  const examplePanelOpenRef = useRef(false);
  const [bulkHeadersOpen, setBulkHeadersOpen] = useState(false);
  const [bulkHeadersText, setBulkHeadersText] = useState('');
  const [bulkHeadersErrors, setBulkHeadersErrors] = useState<BulkHeaderIssue[]>([]);
  const bulkHeadersTriggerRef = useRef<HTMLButtonElement | null>(null);
  const bulkHeadersInputRef = useRef<HTMLTextAreaElement | null>(null);
  const bulkHeadersWasOpenRef = useRef(false);
  const [showPreview, setShowPreview] = useState(false);
  const [bodySearch, setBodySearch] = useState('');
  const [bodySearchIndex, setBodySearchIndex] = useState(0);
  const [bodyFilter, setBodyFilter] = useState('');
  const [wrapBody, setWrapBody] = useState(false);
  const bodyDraftCacheRef = useRef<Partial<Record<IndependentBodyKind, CachedBodyDraft>>>({});
  const currentSearchMarkRef = useRef<HTMLElement | null>(null);
  const [downloadBusy, setDownloadBusy] = useState(false);
  const downloadBusyRef = useRef(false);
  activeRequestIdRef.current = activeRequestId;
  examplePanelOpenRef.current = examplePanelOpen;
  const t = (key: MessageKey) => translate(language, key);
  const desktopReady = health.state === 'ready';
  const executionRunning = execution !== null && !isTerminalPhase(execution.phase);
  const confirming = toasts.some((toast) => toast.key === 'confirm');
  const envConfirming = toasts.some((toast) => toast.key === 'env-confirm');
  const treeConfirming = toasts.some((toast) => toast.key === 'tree-confirm');
  const exampleConfirming = toasts.some((toast) => toast.key === 'example-confirm');
  const hasReloadAction = toasts.some((toast) => toast.key === 'save' && toast.action === 'reload');
  const reloadActionVisible = hasReloadAction && draft.id !== null && !confirming;
  const { detected, missing } = resolvePathPlaceholders(draft.url, draft.pathParams);
  const responseIdentityKey =
    exampleResponseView !== null
      ? `example:${exampleResponseView.exampleId}:${exampleResponseView.response.body}`
      : historyDetail !== null
        ? `history:${historyDetail.item.executionId}:${historyDetail.bodyText}:${historyDetail.loading}`
        : execution !== null
          ? `execution:${execution.executionId ?? execution.runId}:${execution.preview}:${execution.phase}`
          : 'idle';
  const pushToast = useCallback((draftToast: ToastDraft) => {
    const nonce = ++toastSeqRef.current;
    const item: ToastItem = {
      ...draftToast,
      nonce,
      autoDismissMs: draftToast.interactive === true ? null : toastLifetime(draftToast.tone),
    };
    setToasts((previous) => upsertToast(previous, item));
  }, []);
  const dismissToastKey = useCallback((key: ToastKey) => {
    setToasts((previous) => dismissToast(previous, key));
  }, []);
  const dismissToastKeys = useCallback((keys: ToastKey[]) => {
    setToasts((previous) => dismissToasts(previous, keys));
  }, []);
  const focusUnresolvedVariableField = useUnresolvedFocus({
    editorTab,
    setEditorTab,
  });
  const networkRef = useRef<NetworkController | null>(null);
  const importExportRef = useRef<ImportExportController | null>(null);
  const variables = useVariablesController({
    desktopReady,
    workspace,
    workspaceId: workspace?.workspaceId ?? null,
    activeRequestId,
    pendingPlacement,
    selectedContext,
    pushToast,
    dismissToastKey,
    onOpenEnvironmentPanel: () => {
      const open = () => {
        importExportRef.current?.leaveForPanel(null, () => {
          authRef.current?.closePanel();
          setExamplePanelOpen(false);
          setEnvironmentPanelOpen(true);
        });
      };
      const network = networkRef.current;
      if (network?.panelOpen) network.leaveForPanel(null, open);
      else open();
    },
    onOpenAuthPanel: () => {
      const open = () => {
        importExportRef.current?.leaveForPanel(null, () => authRef.current?.openExternal());
      };
      const network = networkRef.current;
      if (network?.panelOpen) network.leaveForPanel(null, open);
      else open();
    },
    onOpenExamplePanel: () => {
      const open = () => {
        importExportRef.current?.leaveForPanel(null, () => {
          setEnvironmentPanelOpen(false);
          authRef.current?.closePanel();
          exampleShouldRestoreFocusRef.current = false;
          setExamplePanelOpen(true);
          if (activeRequestId !== null) void loadExamplesForRequest(activeRequestId);
        });
      };
      const network = networkRef.current;
      if (network?.panelOpen) network.leaveForPanel(null, open);
      else open();
    },
    onOpenNetworkPanel: () => {
      importExportRef.current?.leaveForPanel(null, () => {
        setEnvironmentPanelOpen(false);
        authRef.current?.closePanel();
        setExamplePanelOpen(false);
        networkRef.current?.openPanelDirect();
      });
    },
    onBeforeOpenPanel: (trigger, proceed) => {
      const network = networkRef.current;
      const leave = () => {
        if (network?.panelOpen) network.leaveForPanel(trigger, proceed);
        else proceed();
      };
      importExportRef.current?.leaveForPanel(trigger, leave);
    },
    onCloseOtherPanels: () => {
      setEnvironmentPanelOpen(false);
      authRef.current?.closePanel();
      setExamplePanelOpen(false);
    },
  });
  variablesRef.current = variables;
  const network = useNetworkController({
    desktopReady,
    workspaceId: workspace?.workspaceId ?? null,
    pushToast,
    dismissToastKey,
    onBeforeOpen: (trigger, proceed) => {
      importExportRef.current?.leaveForPanel(trigger, () => {
        variables.leaveForPanel('network', trigger, () => {
          setEnvironmentPanelOpen(false);
          authRef.current?.closePanel();
          setExamplePanelOpen(false);
          proceed();
        });
      });
    },
  });
  networkRef.current = network;
  const networkRefreshCookies = network.refreshCookies;
  const networkEnsureLoaded = network.ensureLoaded;
  const executionPhase = execution?.phase ?? null;
  useEffect(() => {
    if (!desktopReady || executionPhase === null) return;
    if (!isTerminalPhase(executionPhase)) return;
    void networkRefreshCookies(false);
  }, [desktopReady, executionPhase, networkRefreshCookies]);
  useEffect(() => {
    if (editorTab === 'network' && desktopReady) networkEnsureLoaded();
  }, [desktopReady, editorTab, networkEnsureLoaded]);
  const { clearTemporaryVariables, guardRequestById } = variables;
  const { activeCollectionId, temporaryVariables } = variables;
  const applyWorkspaceView = useCallback((view: WorkspaceOpenResponse) => {
    // Direct mutation responses are newer than any in-flight read-only refresh.
    workspaceSeqRef.current += 1;
    setWorkspace(view);
  }, []);
  const auth = useAuthController({
    desktopReady,
    workspace,
    pushToast,
    dismissToastKey,
    onBeforeOpenPanel: (trigger, proceed) => {
      const network = networkRef.current;
      const leaveVariables = () => {
        const currentVariables = variablesRef.current;
        if (currentVariables) currentVariables.leaveForPanel('auth', trigger, proceed);
        else proceed();
      };
      const leaveNetwork = () => {
        if (network?.panelOpen) network.leaveForPanel(trigger, leaveVariables);
        else leaveVariables();
      };
      importExportRef.current?.leaveForPanel(trigger, leaveNetwork);
    },
    onPanelOpening: () => {
      setEnvironmentPanelOpen(false);
      setExamplePanelOpen(false);
    },
    onWorkspaceUpdated: applyWorkspaceView,
    onDraftAuthRefCleared: (authId) => {
      if (draftRef.current.authRef !== authId) return;
      draftContentVersionRef.current += 1;
      setDraft((current) => ({ ...current, authRef: null, authMode: 'none' }));
      setDirty(true);
      dismissToastKey('confirm');
      dismissToastKeys(['field', 'request']);
    },
  });
  authRef.current = auth;
  const authLoadList = auth.loadAuthList;
  const showTreeError = useCallback(
    (error: unknown, fallbackKey: MessageKey) => {
      const apiError = toApiError(error);
      if (apiError.code === 'SAVE_CONFLICT') {
        pushToast({
          key: 'tree',
          tone: 'error',
          message: { kind: 'plain', key: 'treeConflict' },
        });
        return;
      }
      if (apiError.code === 'STORAGE_ERROR') {
        pushToast({
          key: 'tree',
          tone: 'error',
          message: { kind: 'plain', key: 'treeStorageError' },
        });
        return;
      }
      if (apiError.fieldErrors.length > 0) {
        pushToast({
          key: 'tree',
          tone: 'error',
          message: { kind: 'fields', error: apiError },
        });
        return;
      }
      pushToast({
        key: 'tree',
        tone: 'error',
        message: { kind: 'api', key: fallbackKey, error: apiError },
      });
    },
    [pushToast],
  );
  const showExampleError = useCallback(
    (error: unknown, fallbackKey: MessageKey) => {
      const apiError = toApiError(error);
      if (apiError.code === 'SAVE_CONFLICT') {
        pushToast({
          key: 'example',
          tone: 'error',
          message: { kind: 'plain', key: 'exampleSaveConflict' },
        });
        return;
      }
      if (apiError.code === 'STORAGE_ERROR') {
        pushToast({
          key: 'example',
          tone: 'error',
          message: { kind: 'plain', key: 'exampleStorageError' },
        });
        return;
      }
      if (apiError.fieldErrors.length > 0) {
        pushToast({
          key: 'example',
          tone: 'error',
          message: { kind: 'fields', error: apiError },
        });
        focusUnresolvedVariableField(apiError);
        return;
      }
      pushToast({
        key: 'example',
        tone: 'error',
        message: { kind: 'api', key: fallbackKey, error: apiError },
      });
    },
    [focusUnresolvedVariableField, pushToast],
  );
  const ensureExampleDetail = useCallback(
    async (requestId: string, summary: SavedExampleSummary) => {
      if (activeRequestIdRef.current !== requestId || !examplePanelOpenRef.current) return;
      const key = `${requestId}:${summary.id}:${summary.revision}`;
      const seq = exampleSeqRef.current;
      if (exampleDetailRequestsRef.current.get(key) === seq) return;
      exampleDetailRequestsRef.current.set(key, seq);
      try {
        const full = await desktopClient.exampleLoad({ requestId, exampleId: summary.id });
        if (seq !== exampleSeqRef.current) return;
        if (full === undefined || full === null || full.revision !== summary.revision) {
          if (exampleDetailRequestsRef.current.get(key) === seq) {
            exampleDetailRequestsRef.current.delete(key);
          }
          return;
        }
        setExampleDetails((previous) => ({
          ...previous,
          [full.id]: { revision: full.revision, request: full.request },
        }));
      } catch {
        // Row keeps the fallback summary; a later refresh/open can retry.
        if (exampleDetailRequestsRef.current.get(key) === seq) {
          exampleDetailRequestsRef.current.delete(key);
        }
      }
    },
    [],
  );
  const loadExamplesForRequest = useCallback(
    async (requestId: string): Promise<SavedExampleListResponse | null> => {
      const seq = ++exampleSeqRef.current;
      setExampleLoading(true);
      try {
        const list = await desktopClient.exampleList({ requestId });
        if (seq !== exampleSeqRef.current) return null;
        if (list === undefined || list === null || list.requestId !== requestId) return null;
        setExampleList(list);
        return list;
      } catch (error) {
        if (seq !== exampleSeqRef.current) return null;
        showExampleError(error, 'exampleListLoadError');
        return null;
      } finally {
        if (seq === exampleSeqRef.current) setExampleLoading(false);
      }
    },
    [showExampleError],
  );
  const applyExampleListResponse = useCallback(
    (_requestId: string, list: SavedExampleListResponse) => {
      exampleSeqRef.current += 1;
      setExampleList(list);
    },
    [],
  );

  const refreshWorkspaceView = useCallback(
    async (announce: boolean): Promise<WorkspaceOpenResponse | null> => {
      const seq = ++workspaceSeqRef.current;
      try {
        const view = await desktopClient.workspaceOpen();
        if (seq !== workspaceSeqRef.current) return null;
        setWorkspace(view);
        clearTemporaryVariables();
        dismissToastKey('workspace');
        if (announce) {
          pushToast({
            key: 'tree',
            tone: 'success',
            message: { kind: 'plain', key: 'workspaceRefreshed' },
          });
        }
        return view;
      } catch (error) {
        if (seq === workspaceSeqRef.current) {
          showTreeError(error, 'loadFailed');
        }
        return null;
      }
    },
    [clearTemporaryVariables, dismissToastKey, pushToast, showTreeError],
  );

  const setExecutionState = (next: ExecutionState | null) => {
    executionRef.current = next;
    setExecution(next);
  };

  const updateExecution = (
    updater: (current: ExecutionState | null) => ExecutionState | null,
  ): ExecutionState | null => {
    const current = executionRef.current;
    const next = updater(current);
    if (next !== current) {
      executionRef.current = next;
      setExecution(next);
    }
    return next;
  };

  const startCancel = (runId: number, executionId: string) => {
    const current = executionRef.current;
    if (current === null || current.runId !== runId || current.executionId !== executionId) {
      return;
    }
    const started = beginCancelRequest(current);
    if (started === current) return;
    setExecutionState(started);
    void (async () => {
      try {
        const response = await desktopClient.requestCancel({ executionId });
        updateExecution((previous) =>
          previous !== null && previous.runId === runId
            ? applyCancelResult(previous, executionId, response.outcome)
            : previous,
        );
      } catch (error) {
        updateExecution((previous) => {
          if (previous === null || previous.runId !== runId) return previous;
          return applyCancelError(previous, executionId);
        });
        if (executionRef.current !== null && executionRef.current.runId === runId) {
          pushToast({
            key: 'request',
            tone: 'error',
            message: { kind: 'api', error: toApiError(error) },
          });
        }
      }
    })();
  };

  const errorText = (error: ApiError): string => apiErrorText(error, t);

  const historyStatusLabel = (
    status: HistoryItem['status'],
    errorCode: HistoryItem['errorCode'] = null,
  ): string => {
    if (errorCode === 'TLS_ERROR') {
      return t('tlsFailedShort');
    }
    switch (status) {
      case 'success':
        return t('historyStatusSuccess');
      case 'httpError':
        return t('historyStatusHttpError');
      case 'transportFailed':
        return t('historyStatusTransportFailed');
      case 'cancelled':
        return t('historyStatusCancelled');
    }
  };

  const phaseLabel = (phase: ExecutionState['phase']): string => {
    switch (phase) {
      case 'starting':
      case 'running':
        return t('statusRunning');
      case 'cancelling':
        return t('statusCancelling');
      case 'completed':
        return t('statusCompleted');
      case 'failed':
        return t('statusFailed');
      case 'cancelled':
        return t('statusCancelled');
    }
  };

  const loadHistory = useCallback(
    async (cursor: string | null, append: boolean): Promise<boolean> => {
      setHistoryLoading(true);
      try {
        const page = await desktopClient.historyList({ cursor, limit: 20 });
        setHistory((previous) => (append ? [...previous, ...page.items] : page.items));
        setHistoryCursor(page.nextCursor);
        dismissToastKey('history');
        return true;
      } catch (error) {
        pushToast({
          key: 'history',
          tone: 'error',
          message: { kind: 'api', key: 'historyLoadError', error: toApiError(error) },
        });
        return false;
      } finally {
        setHistoryLoading(false);
      }
    },
    [dismissToastKey, pushToast],
  );

  const loadRequestByIdNow = useCallback(
    async (id: string, source: RequestLoadSource = 'selection') => {
      const seq = ++loadSeqRef.current;
      dismissToastKey('confirm');
      try {
        const definition = await desktopClient.requestLoad({ requestId: id });
        if (seq !== loadSeqRef.current) return;
        draftContextRef.current += 1;
        draftContentVersionRef.current += 1;
        bodyDraftCacheRef.current = {};
        setDraft(draftFromDefinition(definition));
        setActiveRequestId(definition.id);
        setPendingPlacement(null);
        setDirty(false);
        dismissToastKeys([
          'save',
          'field',
          'request',
          'execute',
          'response-cancelled',
          'response-truncated',
          'response-binary',
          'response-format',
          'reload',
          'history-detail',
          'history-page',
          'history-binary',
          'history-truncated',
          'history-headers',
          'example-confirm',
        ]);
        // R-015: keep the sidebar summary in sync with the loaded definition (same guards as
        // the draft update above, so a stale load never rewrites the list).
        setWorkspace((current) => {
          if (current === null) return current;
          return {
            ...current,
            requests: current.requests.map((request) =>
              request.id === definition.id
                ? {
                    ...request,
                    name: definition.name ?? undefined,
                    method: definition.method,
                    url: definition.url,
                    revision: definition.revision,
                  }
                : request,
            ),
          };
        });
        executionRef.current = null;
        setExecution(null);
        setHistoryDetail(null);
        setExampleResponseView(null);
        setPendingExampleConfirm(null);
        setResponseView('raw');
        if (source === 'reload') {
          pushToast({
            key: 'reload',
            tone: 'success',
            message: { kind: 'plain', key: 'reloadedLatest' },
          });
        }
      } catch (error) {
        if (seq !== loadSeqRef.current) return;
        const apiError = toApiError(error);
        if (apiError.fieldErrors.length > 0) {
          pushToast({ key: 'field', tone: 'error', message: { kind: 'fields', error: apiError } });
        } else {
          pushToast({
            key: 'reload',
            tone: 'error',
            message: {
              kind: 'api',
              key: source === 'reload' ? 'reloadFailed' : 'loadFailed',
              error: apiError,
            },
          });
        }
      }
    },
    [dismissToastKey, dismissToastKeys, pushToast],
  );

  const loadRequestById = useCallback(
    (id: string, source: RequestLoadSource = 'selection', trigger: HTMLElement | null = null) =>
      guardRequestById(id, trigger, () => loadRequestByIdNow(id, source)),
    [guardRequestById, loadRequestByIdNow],
  );
  const importExport = useImportExportController({
    desktopReady,
    workspaceId: workspace?.workspaceId ?? null,
    draft,
    pushToast,
    dismissToastKey,
    onBeforeOpen: (trigger, proceed) => {
      network.leaveForPanel(trigger, () => {
        variables.leaveForPanel('importExport', trigger, () => {
          setEnvironmentPanelOpen(false);
          authRef.current?.closePanel();
          setExamplePanelOpen(false);
          proceed();
        });
      });
    },
    onWorkspaceApplied: applyWorkspaceView,
    onOpenImportedRequest: (view, collectionId, requestId) => {
      const location = importedRequestLocation(view, collectionId, requestId);
      setCollapsedTree((previous) => {
        const next = new Set(previous);
        next.delete(location.collectionKey);
        for (const folderId of location.folderIds) next.delete(treeFolderKey(folderId));
        return next;
      });
      guardRequestById(requestId, null, () => {
        setSelectedContext({ collectionId, folderId: location.folderId });
        return loadRequestByIdNow(requestId, 'selection');
      });
    },
  });
  importExportRef.current = importExport;

  const navigateRequest = (
    requestId: string,
    context: TreeSelection,
    trigger: HTMLElement | null,
  ) => {
    void guardRequestById(requestId, trigger, () => {
      setTreeMenu(null);
      setSelectedContext(context);
      return loadRequestByIdNow(requestId);
    });
  };

  const applyEnvironmentList = useCallback((list: EnvironmentListResponse) => {
    environmentContentVersionRef.current += 1;
    setEnvironmentSecretInputs({});
    const active = list.environments.find((env) => env.id === list.activeEnvironmentId) ?? null;
    if (active === null) {
      setEnvironmentDraft(null);
      setEnvironmentDirty(false);
      return;
    }
    setEnvironmentDraft({
      environmentId: active.id,
      name: active.name,
      variables: active.variables.map((variable) => ({ ...variable })),
      baseRevision: active.revision,
    });
    setEnvironmentDirty(false);
  }, []);

  const activeSavedEnvironment =
    environmentList.environments.find((env) => env.id === environmentList.activeEnvironmentId) ??
    null;
  const secretConfiguredByKey = useMemo(() => {
    const configured: Record<string, boolean> = {};
    if (activeSavedEnvironment === null) return configured;
    for (const variable of activeSavedEnvironment.variables) {
      if (variable.valueKind === 'secret') {
        configured[variable.key] = configured[variable.key] === true || variable.secretConfigured;
      }
    }
    return configured;
  }, [activeSavedEnvironment]);

  const loadEnvironments = useCallback(async (): Promise<void> => {
    const seq = ++environmentSeqRef.current;
    try {
      const list = await desktopClient.environmentList();
      if (seq !== environmentSeqRef.current) return;
      setEnvironmentList(list);
      applyEnvironmentList(list);
      dismissToastKey('environment');
    } catch (error) {
      if (seq !== environmentSeqRef.current) return;
      pushToast({
        key: 'environment',
        tone: 'error',
        message: { kind: 'api', key: 'environmentLoadError', error: toApiError(error) },
      });
    }
  }, [applyEnvironmentList, dismissToastKey, pushToast]);

  const loadInitialWorkspace = useCallback(async () => {
    setWorkspaceLoading(true);
    const seq = ++workspaceSeqRef.current;
    try {
      const view = await desktopClient.workspaceOpen();
      if (seq !== workspaceSeqRef.current) return;
      setWorkspace(view);
      clearTemporaryVariables();
      dismissToastKey('workspace');
      await loadEnvironments();
      if (seq !== workspaceSeqRef.current) return;
      await authLoadList();
      if (seq !== workspaceSeqRef.current) return;
      await loadHistory(null, false);
      if (seq !== workspaceSeqRef.current) return;
      if (view.requests.length > 0) {
        await loadRequestById(view.requests[0].id, 'initial');
      } else {
        loadSeqRef.current += 1;
        draftContextRef.current += 1;
        draftContentVersionRef.current += 1;
        bodyDraftCacheRef.current = {};
        setDraft(blankDraft());
        setActiveRequestId(null);
        setDirty(false);
      }
    } catch (error) {
      if (seq === workspaceSeqRef.current) {
        pushToast({
          key: 'workspace',
          tone: 'error',
          message: { kind: 'api', key: 'workspaceError', error: toApiError(error) },
        });
      }
    } finally {
      // A stale refresh must never clear the loading flag owned by a newer request.
      if (seq === workspaceSeqRef.current) {
        setWorkspaceLoading(false);
      }
    }
  }, [
    clearTemporaryVariables,
    dismissToastKey,
    authLoadList,
    loadEnvironments,
    loadHistory,
    loadRequestById,
    pushToast,
  ]);

  const checkHealth = useCallback(async () => {
    if (!('__TAURI_INTERNALS__' in window)) {
      setHealth({ state: 'unavailable' });
      return false;
    }
    setHealth({ state: 'checking' });
    try {
      const result = await desktopClient.healthCheck();
      if (result.status === 'ready' && result.contractVersion === IPC_CONTRACT_VERSION) {
        setHealth({ state: 'ready', value: result });
        return true;
      }
      setHealth({ state: 'failed' });
      return false;
    } catch {
      setHealth({ state: 'failed' });
      return false;
    }
  }, []);

  useEffect(() => {
    if (startedRef.current) return;
    startedRef.current = true;
    const run = async () => {
      const ok = await checkHealth();
      if (ok) {
        await loadInitialWorkspace();
      } else {
        setWorkspaceLoading(false);
      }
    };
    void run();
  }, [checkHealth, loadInitialWorkspace]);

  useEffect(() => {
    if (
      execution === null ||
      !isTerminalPhase(execution.phase) ||
      execution.executionId === null ||
      refreshedExecutionRef.current === execution.executionId
    ) {
      return;
    }
    refreshedExecutionRef.current = execution.executionId;
    void loadHistory(null, false);
  }, [execution, loadHistory]);

  // Opening history headers announces the M0 limitation once per history entry (06 §2).
  useEffect(() => {
    if (responseTab !== 'headers' || historyDetail === null || historyDetail.loading) return;
    const markKey = `${historyDetail.item.executionId}:headers`;
    if (historyAnnouncementsRef.current.has(markKey)) return;
    historyAnnouncementsRef.current.add(markKey);
    pushToast({
      key: 'history-headers',
      tone: 'info',
      message: { kind: 'plain', key: 'historyResponseHeadersNote' },
    });
  }, [historyDetail, pushToast, responseTab]);

  // C1-2/D-013: the interactive confirm toast focuses the safe option when it opens and
  // returns focus to the "reload latest" trigger inside the conflict toast when it closes.
  useEffect(() => {
    if (confirming) {
      conflictWasOpenRef.current = true;
      conflictKeepButtonRef.current?.focus();
      return;
    }
    if (conflictWasOpenRef.current) {
      conflictWasOpenRef.current = false;
      conflictReloadButtonRef.current?.focus();
    }
  }, [confirming]);

  useEffect(() => {
    if (!confirming) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        dismissToastKey('confirm');
      }
    };
    document.addEventListener('keydown', handleKeyDown);
    return () => document.removeEventListener('keydown', handleKeyDown);
  }, [confirming, dismissToastKey]);

  const handleConflictDialogKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Tab') return;
    const keep = conflictKeepButtonRef.current;
    const confirm = conflictConfirmButtonRef.current;
    if (keep === null || confirm === null) return;
    // Two focusable controls: Tab/Shift+Tab cycle between them and never leave the toast.
    event.preventDefault();
    if (document.activeElement === keep) {
      confirm.focus();
    } else {
      keep.focus();
    }
  };

  useEffect(() => {
    if (environmentPanelOpen && environmentList.environments.length === 0) {
      envCreateInputRef.current?.focus();
    }
  }, [environmentList.environments.length, environmentPanelOpen]);

  // Delete-environment confirmation uses the same safe-default focus contract as the conflict
  // confirm: force opens on "cancel" and returns focus to the delete button when it closes.
  useEffect(() => {
    if (envConfirming) {
      environmentConfirmWasOpenRef.current = true;
      envConfirmCancelButtonRef.current?.focus();
      return;
    }
    if (environmentConfirmWasOpenRef.current) {
      environmentConfirmWasOpenRef.current = false;
      envDeleteButtonRef.current?.focus();
    }
  }, [envConfirming]);

  useEffect(() => {
    if (!envConfirming) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        dismissToastKey('env-confirm');
      }
    };
    document.addEventListener('keydown', handleKeyDown);
    return () => document.removeEventListener('keydown', handleKeyDown);
  }, [dismissToastKey, envConfirming]);

  const handleEnvConfirmDialogKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Tab') return;
    const cancel = envConfirmCancelButtonRef.current;
    const accept = envConfirmAcceptButtonRef.current;
    if (cancel === null || accept === null) return;
    event.preventDefault();
    if (document.activeElement === cancel) {
      accept.focus();
    } else {
      cancel.focus();
    }
  };

  const handleEnvironmentPanelKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Escape' && !envConfirming) {
      setEnvironmentPanelOpen(false);
    }
  };

  useEffect(() => {
    try {
      if (typeof window === 'undefined') return;
      window.localStorage.setItem(TREE_COLLAPSED_STORAGE_KEY, JSON.stringify([...collapsedTree]));
    } catch {
      // Local tree expansion state is best-effort; the server is never written.
    }
  }, [collapsedTree]);

  useEffect(() => {
    if (renameTarget !== null) {
      renameInputRef.current?.focus();
      renameInputRef.current?.select();
    }
  }, [renameTarget]);

  useEffect(() => {
    if (treeDialog === null) return;
    if (treeDialog.kind === 'move') {
      treeDialogSelectRef.current?.focus();
    } else {
      treeDialogInputRef.current?.focus();
    }
  }, [treeDialog]);

  useEffect(() => {
    if (pendingTreeFocusKey === null) return;
    const element = treeItemRefs.current.get(pendingTreeFocusKey);
    if (element !== undefined) {
      element.focus();
      setTreeFocusedKey(pendingTreeFocusKey);
      setPendingTreeFocusKey(null);
    }
  }, [pendingTreeFocusKey]);

  // Delete-request confirmation uses the 06 safe-default focus contract: cancel receives focus,
  // Tab/Shift+Tab cycle, Escape cancels, and focus returns to the trigger afterward.
  useEffect(() => {
    if (treeConfirming) {
      treeConfirmWasOpenRef.current = true;
      treeConfirmCancelButtonRef.current?.focus();
      return;
    }
    if (treeConfirmWasOpenRef.current) {
      treeConfirmWasOpenRef.current = false;
      treeDeleteTriggerRef.current?.focus();
    }
  }, [treeConfirming]);

  useEffect(() => {
    if (!treeConfirming) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        setTreeConfirmTarget(null);
        dismissToastKey('tree-confirm');
      }
    };
    document.addEventListener('keydown', handleKeyDown);
    return () => document.removeEventListener('keydown', handleKeyDown);
  }, [dismissToastKey, treeConfirming]);

  const handleTreeConfirmDialogKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Tab') return;
    const cancel = treeConfirmCancelButtonRef.current;
    const accept = treeConfirmAcceptButtonRef.current;
    if (cancel === null || accept === null) return;
    event.preventDefault();
    if (document.activeElement === cancel) {
      accept.focus();
    } else {
      cancel.focus();
    }
  };

  // Examples list follows the active saved request; sequence guards discard stale responses.
  useEffect(() => {
    if (activeRequestId === null || !desktopReady) {
      exampleSeqRef.current += 1;
      setExampleList(null);
      setExampleDetails({});
      exampleDetailRequestsRef.current = new Map();
      setExampleLoading(false);
      return;
    }
    setExampleList(null);
    setExampleDetails({});
    exampleDetailRequestsRef.current = new Map();
    void loadExamplesForRequest(activeRequestId);
  }, [activeRequestId, desktopReady, loadExamplesForRequest]);

  // Only rows that are actually visible (IntersectionObserver) request full detail. When the
  // panel is closed no example_load calls happen; environments without IntersectionObserver
  // load a bounded first batch instead of all up to 200 examples.
  useEffect(() => {
    if (!examplePanelOpen || activeRequestId === null || exampleList === null) return;
    if (exampleList.requestId !== activeRequestId) return;
    const examples = exampleList.examples;
    const root = examplePanelRef.current;
    if (typeof IntersectionObserver !== 'undefined' && root !== null) {
      const observer = new IntersectionObserver(
        (entries) => {
          for (const entry of entries) {
            if (!entry.isIntersecting) continue;
            const id = (entry.target as HTMLElement).dataset.exampleId;
            const summary = examples.find((item) => item.id === id);
            if (summary !== undefined) {
              observer.unobserve(entry.target);
              void ensureExampleDetail(activeRequestId, summary);
            }
          }
        },
        { root, rootMargin: '80px', threshold: 0 },
      );
      for (const summary of examples) {
        const row = exampleRowRefs.current.get(summary.id);
        if (row !== undefined) observer.observe(row);
      }
      return () => observer.disconnect();
    }
    for (const summary of examples.slice(0, EXAMPLE_DETAIL_FALLBACK_BATCH)) {
      void ensureExampleDetail(activeRequestId, summary);
    }
    return undefined;
  }, [activeRequestId, ensureExampleDetail, exampleList, examplePanelOpen]);

  useEffect(() => {
    if (examplePanelOpen) {
      examplePanelWasOpenRef.current = true;
      examplePanelCloseRef.current?.focus();
      return;
    }
    if (exampleShouldRestoreFocusRef.current) {
      exampleShouldRestoreFocusRef.current = false;
      examplePanelButtonRef.current?.focus();
    }
  }, [examplePanelOpen]);

  useEffect(() => {
    if (exampleDialog !== null) {
      exampleDialogWasOpenRef.current = true;
      exampleDialogInputRef.current?.focus();
      exampleDialogInputRef.current?.select();
      return;
    }
    if (exampleDialogWasOpenRef.current) {
      exampleDialogWasOpenRef.current = false;
      exampleDialogTriggerRef.current?.focus();
    }
  }, [exampleDialog]);

  useEffect(() => {
    if (exampleConfirming) {
      exampleConfirmWasOpenRef.current = true;
      exampleConfirmCancelButtonRef.current?.focus();
      return;
    }
    if (exampleConfirmWasOpenRef.current) {
      exampleConfirmWasOpenRef.current = false;
      exampleConfirmTriggerRef.current?.focus();
    }
  }, [exampleConfirming]);

  useEffect(() => {
    if (!exampleConfirming) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        setPendingExampleConfirm(null);
        dismissToastKey('example-confirm');
      }
    };
    document.addEventListener('keydown', handleKeyDown);
    return () => document.removeEventListener('keydown', handleKeyDown);
  }, [dismissToastKey, exampleConfirming]);

  const handleExampleConfirmDialogKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Tab') return;
    const cancel = exampleConfirmCancelButtonRef.current;
    const accept = exampleConfirmAcceptButtonRef.current;
    if (cancel === null || accept === null) return;
    event.preventDefault();
    if (document.activeElement === cancel) {
      accept.focus();
    } else {
      cancel.focus();
    }
  };

  useEffect(() => {
    void responseIdentityKey;
    setShowPreview(false);
    setBodySearch('');
    setBodySearchIndex(0);
    setBodyFilter('');
  }, [responseIdentityKey]);

  useEffect(() => {
    if (bulkHeadersOpen) {
      bulkHeadersWasOpenRef.current = true;
      bulkHeadersInputRef.current?.focus();
      return;
    }
    if (bulkHeadersWasOpenRef.current) {
      bulkHeadersWasOpenRef.current = false;
      bulkHeadersTriggerRef.current?.focus();
    }
  }, [bulkHeadersOpen]);

  const updateDraft = (update: (current: RequestDraft) => RequestDraft) => {
    draftContentVersionRef.current += 1;
    setDraft((current) => update(current));
    setDirty(true);
    dismissToastKey('confirm');
    dismissToastKeys(['field', 'request']);
  };

  const handleBodyKindChange = (nextKind: RequestDraft['bodyKind']) => {
    if (draft.bodyKind === nextKind) return;
    if (isIndependentBodyKind(draft.bodyKind)) {
      bodyDraftCacheRef.current[draft.bodyKind] = {
        body: draft.body,
        fileName: draft.bodyKind === 'binary' ? draft.bodyFileName : null,
      };
    }
    let nextBody = '';
    let nextFileName: string | null = null;
    if (isIndependentBodyKind(nextKind)) {
      const cached = bodyDraftCacheRef.current[nextKind];
      nextBody = cached?.body ?? '';
      nextFileName = nextKind === 'binary' ? (cached?.fileName ?? null) : null;
    }
    updateDraft((current) => ({
      ...current,
      bodyKind: nextKind,
      body: nextBody,
      bodyFileName: nextFileName,
    }));
  };

  const handleRequestVariablesChange = (rows: KeyValue[]) => {
    updateDraft((current) => ({ ...current, variables: rows.map((row) => ({ ...row })) }));
  };

  const handleRequestNetworkChange = (next: RequestNetwork | undefined) => {
    updateDraft((current) => applyRequestNetworkOverride(current, next));
  };

  const handleEnvironmentToggle = (openOnly: boolean, trigger: HTMLElement) => {
    const nextOpen = openOnly ? true : !environmentPanelOpen;
    if (nextOpen) {
      importExportRef.current?.leaveForPanel(trigger, () => {
        network.leaveForPanel(trigger, () => {
          variables.leaveForPanel('environment', trigger, () => {
            authRef.current?.closePanel();
            setExamplePanelOpen(false);
            setEnvironmentPanelOpen(true);
          });
        });
      });
      return;
    }
    authRef.current?.closePanel();
    setExamplePanelOpen(false);
    setEnvironmentPanelOpen(false);
  };

  const handleRetryHealth = async () => {
    const wasReady = health.state === 'ready';
    const ok = await checkHealth();
    if (ok && !wasReady) {
      pushToast({
        key: 'health',
        tone: 'success',
        message: { kind: 'plain', key: 'healthRecovered' },
      });
    }
    if (ok && workspace === null) {
      await loadInitialWorkspace();
    }
  };

  const handleRefreshHistory = async () => {
    const ok = await loadHistory(null, false);
    if (ok) {
      pushToast({
        key: 'history',
        tone: 'success',
        message: { kind: 'plain', key: 'historyRefreshed' },
      });
    }
  };

  const resetBlankDraft = (placement: RequestPlacement | null) => {
    loadSeqRef.current += 1;
    draftContextRef.current += 1;
    draftContentVersionRef.current += 1;
    bodyDraftCacheRef.current = {};
    setDraft(blankDraft());
    setActiveRequestId(null);
    setDirty(false);
    setPendingPlacement(placement);
    dismissToastKeys([
      'save',
      'field',
      'request',
      'execute',
      'response-cancelled',
      'response-truncated',
      'response-binary',
      'response-format',
      'confirm',
      'reload',
      'history-detail',
      'history-page',
      'history-binary',
      'history-truncated',
      'history-headers',
      'example-confirm',
    ]);
    executionRef.current = null;
    setExecution(null);
    setHistoryDetail(null);
    setExampleResponseView(null);
    setPendingExampleConfirm(null);
    setEditorTab('headers');
    setResponseTab('body');
    setResponseView('raw');
  };

  const expandTreeKeys = (keys: string[]) => {
    setCollapsedTree((previous) => {
      if (!keys.some((key) => previous.has(key))) return previous;
      const next = new Set(previous);
      for (const key of keys) next.delete(key);
      return next;
    });
  };

  const expandContext = (collectionId: string, folderId: string | null) => {
    const keys = [treeCollectionKey(collectionId)];
    if (folderId !== null && workspace !== null) {
      const collection = workspace.collections.find((item) => item.id === collectionId);
      if (collection !== undefined) {
        const ancestors = findFolderAncestorIds(collection.nodes, folderId);
        if (ancestors !== null) {
          keys.push(...ancestors.map((id) => treeFolderKey(id)));
        }
      }
    }
    expandTreeKeys(keys);
  };

  const toggleTreeKey = (key: string) => {
    setCollapsedTree((previous) => {
      const next = new Set(previous);
      if (next.has(key)) next.delete(key);
      else next.add(key);
      return next;
    });
  };

  const selectTreeContext = (
    context: TreeSelection,
    trigger: HTMLElement | null,
    toggleKey: string,
  ) => {
    void variables.guardSelectedCollectionChange(context.collectionId, trigger, () => {
      setTreeMenu(null);
      setSelectedContext(context);
      toggleTreeKey(toggleKey);
    });
  };

  const runTreeAction = async (action: () => Promise<void>, fallbackKey: MessageKey) => {
    if (treeBusyRef.current) return;
    treeBusyRef.current = true;
    setTreeBusy(true);
    try {
      await action();
    } catch (error) {
      showTreeError(error, fallbackKey);
    } finally {
      treeBusyRef.current = false;
      setTreeBusy(false);
    }
  };

  const handleTreeRefresh = async (trigger: HTMLElement | null = null) => {
    if (treeBusyRef.current) return;
    await variables.guardWorkspaceRefresh(trigger, () =>
      network.guardWorkspaceRefresh(trigger, async () => {
        if (treeBusyRef.current) return;
        treeBusyRef.current = true;
        setTreeBusy(true);
        try {
          await refreshWorkspaceView(true);
        } finally {
          treeBusyRef.current = false;
          setTreeBusy(false);
        }
      }),
    );
  };

  const handleNewRequest = (
    contextOverride?: TreeSelection,
    trigger: HTMLElement | null = null,
  ) => {
    const context = contextOverride ?? selectedContext;
    const collection =
      context !== null && workspace !== null
        ? workspace.collections.find((item) => item.id === context.collectionId)
        : undefined;
    const placement: RequestPlacement | null =
      collection !== undefined && context !== null
        ? {
            collectionId: collection.id,
            parentFolderId: context.folderId,
            index: null,
            baseRevision: collection.revision,
          }
        : null;
    const targetCollectionId = placement?.collectionId ?? workspace?.collections[0]?.id ?? null;
    void variables.guardCollectionChange(targetCollectionId, trigger, () => {
      if (placement !== null && context !== null) {
        setSelectedContext(context);
        expandContext(context.collectionId, context.folderId);
      }
      setTreeMenu(null);
      resetBlankDraft(placement);
    });
  };

  const beginNewCollection = () => {
    setTreeMenu(null);
    setTreeDialogName('');
    setTreeDialog({ kind: 'new-collection' });
  };

  const beginNewFolder = (collectionId: string, parentFolderId: string | null) => {
    setTreeMenu(null);
    setTreeDialogName('');
    setTreeDialog({ kind: 'new-folder', collectionId, parentFolderId });
  };

  const beginMoveDialog = (menu: TreeMenuState) => {
    setTreeMenu(null);
    setTreeDialog({
      kind: 'move',
      collectionId: menu.collectionId,
      nodeKind: menu.kind === 'folder' ? 'folder' : 'request',
      nodeId: menu.id,
      label: menu.name,
    });
    setTreeMoveTargetId('');
  };

  const beginRename = (target: RenameTarget) => {
    setTreeMenu(null);
    setRenameTarget(target);
    setRenameValue(target.name);
  };

  const targetFocusKey = (target: RenameTarget): string => {
    if (target.kind === 'collection') return treeCollectionKey(target.id);
    if (target.kind === 'folder') return treeFolderKey(target.id);
    return treeRequestKey(target.id);
  };

  const cancelRename = () => {
    const target = renameTarget;
    setRenameTarget(null);
    if (target !== null) setPendingTreeFocusKey(targetFocusKey(target));
  };

  const submitRename = async (event: ReactFormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const target = renameTarget;
    if (target === null || workspace === null) return;
    const trimmed = renameValue.trim();
    if (target.kind !== 'request' && trimmed === '') {
      pushToast({
        key: 'tree',
        tone: 'error',
        message: { kind: 'plain', key: 'treeInvalidName' },
      });
      return;
    }
    const collection = workspace.collections.find((item) => item.id === target.collectionId);
    if (target.kind === 'collection') {
      const collectionTarget = workspace.collections.find((item) => item.id === target.id);
      if (collectionTarget === undefined) return;
      await runTreeAction(async () => {
        const view = await desktopClient.collectionUpdate({
          collectionId: target.id,
          name: trimmed,
          baseRevision: collectionTarget.revision,
        });
        applyWorkspaceView(view);
        setRenameTarget(null);
        setPendingTreeFocusKey(treeCollectionKey(target.id));
        pushToast({
          key: 'tree',
          tone: 'success',
          message: { kind: 'plain', key: 'collectionRenamed' },
        });
      }, 'collectionRenameFailed');
      return;
    }
    if (collection === undefined) return;
    if (target.kind === 'folder') {
      await runTreeAction(async () => {
        const view = await desktopClient.folderUpdate({
          collectionId: target.collectionId,
          folderId: target.id,
          name: trimmed,
          baseRevision: collection.revision,
        });
        applyWorkspaceView(view);
        setRenameTarget(null);
        setPendingTreeFocusKey(treeFolderKey(target.id));
        pushToast({
          key: 'tree',
          tone: 'success',
          message: { kind: 'plain', key: 'folderRenamed' },
        });
      }, 'folderRenameFailed');
      return;
    }
    const wasActive = activeRequestId === target.id;
    const dirtyAtStart = dirty;
    const contextAtStart = draftContextRef.current;
    const contentVersionAtStart = draftContentVersionRef.current;
    await runTreeAction(async () => {
      const loaded = await desktopClient.requestLoad({ requestId: target.id });
      const nextName = trimmed === '' ? undefined : trimmed;
      const saved = await desktopClient.requestSave(
        withTemporaryVariables(temporaryVariables, {
          draft: { ...draftFromDefinition(loaded), name: nextName },
        }),
      );
      if (wasActive && draftContextRef.current === contextAtStart) {
        if (!dirtyAtStart && draftContentVersionRef.current === contentVersionAtStart) {
          draftContentVersionRef.current += 1;
          setDraft(draftFromDefinition(saved));
          setDirty(false);
        } else {
          // Dirty at start or edited while the rename was in flight: the unsaved draft is the
          // source of truth for request content. Only advance its name and baseRevision.
          setDraft((current) => ({
            ...current,
            name: saved.name ?? undefined,
            baseRevision: saved.revision,
          }));
        }
        setActiveRequestId(saved.id);
      }
      try {
        const refreshSeq = ++workspaceSeqRef.current;
        const view = await desktopClient.workspaceOpen();
        if (refreshSeq === workspaceSeqRef.current) setWorkspace(view);
      } catch {
        setWorkspace((current) => {
          if (current === null) return current;
          return {
            ...current,
            requests: current.requests.map((request) =>
              request.id === saved.id
                ? {
                    ...request,
                    name: saved.name ?? undefined,
                    method: saved.method,
                    url: saved.url,
                    revision: saved.revision,
                  }
                : request,
            ),
          };
        });
      }
      setRenameTarget(null);
      setPendingTreeFocusKey(treeRequestKey(saved.id));
      pushToast({
        key: 'tree',
        tone: 'success',
        message: { kind: 'plain', key: 'requestRenamed' },
      });
    }, 'requestRenameFailed');
  };

  const submitTreeDialog = async (event: ReactFormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const dialog = treeDialog;
    if (dialog === null || workspace === null) return;
    if (dialog.kind === 'new-collection') {
      const name = treeDialogName.trim();
      if (name === '') return;
      const trigger = treeDialogInputRef.current;
      await variables.guardNewCollectionChange(trigger, () =>
        runTreeAction(async () => {
          const view = await desktopClient.collectionCreate({ name });
          applyWorkspaceView(view);
          const created =
            [...view.collections].reverse().find((collection) => collection.name === name) ??
            view.collections[view.collections.length - 1];
          setTreeDialog(null);
          if (created !== undefined) {
            expandTreeKeys([treeCollectionKey(created.id)]);
            setSelectedContext({ collectionId: created.id, folderId: null });
          }
          pushToast({
            key: 'tree',
            tone: 'success',
            message: { kind: 'plain', key: 'collectionCreated' },
          });
        }, 'collectionCreateFailed'),
      );
      return;
    }
    if (dialog.kind === 'new-folder') {
      const name = treeDialogName.trim();
      if (name === '') return;
      const collection = workspace.collections.find((item) => item.id === dialog.collectionId);
      if (collection === undefined) return;
      const trigger = treeDialogInputRef.current;
      await variables.guardSelectedCollectionChange(dialog.collectionId, trigger, () =>
        runTreeAction(async () => {
          const view = await desktopClient.folderCreate({
            collectionId: dialog.collectionId,
            parentFolderId: dialog.parentFolderId,
            name,
            baseRevision: collection.revision,
          });
          applyWorkspaceView(view);
          setTreeDialog(null);
          expandContext(dialog.collectionId, dialog.parentFolderId);
          setSelectedContext({
            collectionId: dialog.collectionId,
            folderId: dialog.parentFolderId,
          });
          pushToast({
            key: 'tree',
            tone: 'success',
            message: { kind: 'plain', key: 'folderCreated' },
          });
        }, 'folderCreateFailed'),
      );
      return;
    }
    const collection = workspace.collections.find((item) => item.id === dialog.collectionId);
    if (collection === undefined) return;
    const location = locateNode(collection, dialog.nodeKind, dialog.nodeId);
    if (location === null) return;
    const targetFolderId = treeMoveTargetId === '' ? null : treeMoveTargetId;
    const targetFolder =
      targetFolderId === null ? null : findFolderInNodes(collection.nodes, targetFolderId);
    // Backend `tree_move` removes the node before validating/inserting at `targetIndex`.
    // Moving within the same parent (including root) therefore appends at siblingCount - 1.
    const targetIndex =
      location.parentFolderId === targetFolderId
        ? location.siblingCount - 1
        : targetFolderId === null
          ? collection.nodes.length
          : (targetFolder?.children.length ?? 0);
    const moveTrigger = treeDialogSelectRef.current;
    await variables.guardSelectedCollectionChange(dialog.collectionId, moveTrigger, () =>
      runTreeAction(async () => {
        const view = await desktopClient.treeMove({
          collectionId: dialog.collectionId,
          nodeKind: dialog.nodeKind,
          nodeId: dialog.nodeId,
          targetParentFolderId: targetFolderId,
          targetIndex,
          baseRevision: collection.revision,
        });
        applyWorkspaceView(view);
        setTreeDialog(null);
        expandContext(dialog.collectionId, targetFolderId);
        setSelectedContext({ collectionId: dialog.collectionId, folderId: targetFolderId });
        pushToast({
          key: 'tree',
          tone: 'success',
          message: { kind: 'plain', key: 'treeMoved' },
        });
      }, 'treeMoveFailed'),
    );
  };

  const handleTreeMoveStep = async (menu: TreeMenuState, direction: 'up' | 'down') => {
    setTreeMenu(null);
    if (workspace === null) return;
    const collection = workspace.collections.find((item) => item.id === menu.collectionId);
    if (collection === undefined) return;
    const nodeKind = menu.kind === 'folder' ? 'folder' : 'request';
    const location = locateNode(collection, nodeKind, menu.id);
    if (location === null) return;
    if (direction === 'up' ? location.index <= 0 : location.index >= location.siblingCount - 1) {
      return;
    }
    const targetIndex = direction === 'up' ? location.index - 1 : location.index + 1;
    await runTreeAction(async () => {
      const view = await desktopClient.treeMove({
        collectionId: collection.id,
        nodeKind,
        nodeId: menu.id,
        targetParentFolderId: location.parentFolderId,
        targetIndex,
        baseRevision: collection.revision,
      });
      applyWorkspaceView(view);
      setPendingTreeFocusKey(
        menu.kind === 'folder' ? treeFolderKey(menu.id) : treeRequestKey(menu.id),
      );
      pushToast({
        key: 'tree',
        tone: 'success',
        message: { kind: 'plain', key: 'treeMoved' },
      });
    }, 'treeMoveFailed');
  };

  const handleTreeDelete = async (menu: TreeMenuState) => {
    setTreeMenu(null);
    if (workspace === null) return;
    const collection = workspace.collections.find((item) => item.id === menu.collectionId);
    if (collection === undefined) return;
    if (menu.kind === 'collection') {
      if (collection.nodes.length > 0) {
        pushToast({
          key: 'tree',
          tone: 'error',
          message: { kind: 'plain', key: 'collectionDeleteNotEmpty' },
        });
        return;
      }
      if (workspace.collections.length <= 1) {
        pushToast({
          key: 'tree',
          tone: 'error',
          message: { kind: 'plain', key: 'collectionDeleteLast' },
        });
        return;
      }
      const deleteTrigger = treeItemRefs.current.get(treeCollectionKey(collection.id)) ?? null;
      await variables.guardCollectionDelete(collection.id, deleteTrigger, () =>
        runTreeAction(async () => {
          const view = await desktopClient.collectionDelete({ collectionId: collection.id });
          applyWorkspaceView(view);
          setPendingPlacement((current) =>
            current !== null && current.collectionId === collection.id ? null : current,
          );
          setSelectedContext((current) =>
            current !== null && current.collectionId === collection.id ? null : current,
          );
          pushToast({
            key: 'tree',
            tone: 'success',
            message: { kind: 'plain', key: 'collectionDeleted' },
          });
        }, 'collectionDeleteFailed'),
      );
      return;
    }
    if (menu.kind === 'folder') {
      const folder = findFolderInNodes(collection.nodes, menu.id);
      if (folder === null) return;
      if (folder.children.length > 0) {
        pushToast({
          key: 'tree',
          tone: 'error',
          message: { kind: 'plain', key: 'folderDeleteNotEmpty' },
        });
        return;
      }
      await runTreeAction(async () => {
        const view = await desktopClient.folderDelete({
          collectionId: collection.id,
          folderId: folder.id,
          baseRevision: collection.revision,
        });
        applyWorkspaceView(view);
        setSelectedContext((current) =>
          current !== null && current.folderId === folder.id
            ? { collectionId: collection.id, folderId: null }
            : current,
        );
        pushToast({
          key: 'tree',
          tone: 'success',
          message: { kind: 'plain', key: 'folderDeleted' },
        });
      }, 'folderDeleteFailed');
      return;
    }
    const request = workspace.requests.find((item) => item.id === menu.id);
    const displayName = request !== undefined ? requestFullTitle(request) : menu.name;
    const unsaved = activeRequestId === menu.id && dirty;
    treeDeleteTriggerRef.current = treeItemRefs.current.get(treeRequestKey(menu.id)) ?? null;
    setTreeConfirmTarget({
      collectionId: collection.id,
      requestId: menu.id,
      name: displayName,
      unsaved,
    });
    pushToast({
      key: 'tree-confirm',
      tone: 'warning',
      message: { kind: 'treeDeleteConfirm', name: displayName, unsaved },
      interactive: true,
    });
  };

  const handleTreeConfirmCancel = () => {
    setTreeConfirmTarget(null);
    dismissToastKey('tree-confirm');
  };

  const handleTreeConfirmAccept = () => {
    const target = treeConfirmTarget;
    setTreeConfirmTarget(null);
    dismissToastKey('tree-confirm');
    if (target === null || workspace === null) return;
    const order = workspace.collections.flatMap((collection) =>
      collectRequestIdsFromTree(collection.nodes),
    );
    const deletedIndex = order.indexOf(target.requestId);
    const candidate =
      deletedIndex >= 0
        ? (order.slice(deletedIndex + 1).find((id) => id !== target.requestId) ?? null)
        : null;
    const wasActive = activeRequestId === target.requestId;
    void variables.guardActiveRequestDelete(
      target.requestId,
      candidate,
      treeDeleteTriggerRef.current,
      () =>
        runTreeAction(async () => {
          const view = await desktopClient.requestDelete({ requestId: target.requestId });
          applyWorkspaceView(view);
          if (wasActive) {
            if (candidate !== null && view.requests.some((request) => request.id === candidate)) {
              await loadRequestByIdNow(candidate);
            } else {
              setSelectedContext({ collectionId: target.collectionId, folderId: null });
              resetBlankDraft(null);
            }
          }
          pushToast({
            key: 'tree',
            tone: 'success',
            message: { kind: 'plain', key: 'requestDeleted' },
          });
        }, 'requestDeleteFailed'),
    );
  };

  const closeExamplePanel = () => {
    exampleShouldRestoreFocusRef.current = true;
    setExamplePanelOpen(false);
    setExampleDialog(null);
    setExampleDialogInvalid(false);
    setPendingExampleConfirm(null);
    dismissToastKey('example-confirm');
  };

  const toggleExamplePanel = (trigger?: HTMLElement) => {
    if (examplePanelOpen) {
      closeExamplePanel();
      return;
    }
    const exampleTrigger = trigger ?? examplePanelButtonRef.current;
    importExportRef.current?.leaveForPanel(exampleTrigger, () => {
      network.leaveForPanel(exampleTrigger, () => {
        variables.leaveForPanel('example', exampleTrigger, () => {
          setEnvironmentPanelOpen(false);
          authRef.current?.closePanel();
          exampleShouldRestoreFocusRef.current = false;
          setExamplePanelOpen(true);
          if (activeRequestId !== null) {
            void loadExamplesForRequest(activeRequestId);
          }
        });
      });
    });
  };

  const handleExamplePanelKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Escape' && !exampleConfirming && exampleDialog === null) {
      event.preventDefault();
      closeExamplePanel();
    }
  };

  const beginCreateExample = (event: ReactMouseEvent<HTMLButtonElement>) => {
    if (!desktopReady || activeRequestId === null || exampleBusyRef.current) return;
    exampleDialogTriggerRef.current = event.currentTarget;
    setExampleDialog({ kind: 'create' });
    setExampleDialogName('');
    setExampleDialogInvalid(false);
    dismissToastKey('example');
  };

  const beginRenameExample = (
    event: ReactMouseEvent<HTMLButtonElement>,
    summary: SavedExampleSummary,
  ) => {
    if (!desktopReady || exampleBusyRef.current) return;
    exampleDialogTriggerRef.current = event.currentTarget;
    setExampleDialog({ kind: 'rename', example: summary });
    setExampleDialogName(summary.name);
    setExampleDialogInvalid(false);
    dismissToastKey('example');
  };

  const closeExampleDialog = () => {
    if (exampleBusyRef.current) return;
    setExampleDialog(null);
    setExampleDialogInvalid(false);
  };

  const responseSavedToastKey = (response: SavedExampleResponse): MessageKey =>
    response.bodyTruncated && response.bodyInvalidUtf8
      ? 'exampleResponseTruncatedAndInvalidSaved'
      : response.bodyTruncated
        ? 'exampleResponseTruncatedSaved'
        : response.bodyInvalidUtf8
          ? 'exampleResponseInvalidUtf8Saved'
          : 'exampleResponseSaved';

  const submitExampleDialog = async (event: ReactFormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const dialog = exampleDialog;
    const requestId = activeRequestId;
    if (dialog === null || requestId === null || !desktopReady || exampleBusyRef.current) return;
    const name = exampleDialogName.trim();
    if (name === '') {
      setExampleDialogInvalid(true);
      pushToast({
        key: 'example',
        tone: 'error',
        message: { kind: 'plain', key: 'exampleNameRequired' },
      });
      return;
    }
    exampleBusyRef.current = true;
    setExampleBusy(true);
    setExampleDialogInvalid(false);
    dismissToastKey('example');
    try {
      if (dialog.kind === 'create' || dialog.kind === 'createWithResponse') {
        const responseSnapshot =
          dialog.kind === 'createWithResponse'
            ? (() => {
                const current = executionRef.current;
                if (
                  current === null ||
                  current.phase !== 'completed' ||
                  current.httpStatus === null
                ) {
                  return null;
                }
                return exampleResponseFromExecution(current);
              })()
            : null;
        if (dialog.kind === 'createWithResponse' && responseSnapshot === null) {
          throw {
            code: 'INVALID_INPUT',
            message: 'Completed response required',
            retryable: false,
            fieldErrors: [],
            details: null,
          };
        }
        const saved = await desktopClient.exampleSave(
          withTemporaryVariables(temporaryVariables, {
            draft: {
              id: null,
              requestId,
              name,
              request: savedExampleRequestFromDraft(draft),
              response: responseSnapshot,
              baseRevision: null,
            },
          }),
        );
        if (activeRequestIdRef.current !== requestId) return;
        setExampleDialog(null);
        await loadExamplesForRequest(requestId);
        if (dialog.kind === 'createWithResponse' && saved.response !== null) {
          pushToast({
            key: 'example',
            tone: 'success',
            message: { kind: 'plain', key: responseSavedToastKey(saved.response) },
          });
        } else {
          pushToast({
            key: 'example',
            tone: 'success',
            message: { kind: 'plain', key: 'exampleCreated' },
          });
        }
      } else {
        const loaded = await desktopClient.exampleLoad({
          requestId,
          exampleId: dialog.example.id,
        });
        const saved = await desktopClient.exampleSave(
          withTemporaryVariables(temporaryVariables, {
            draft: {
              id: loaded.id,
              requestId,
              name,
              request: loaded.request,
              response: loaded.response,
              baseRevision: loaded.revision,
            },
          }),
        );
        if (activeRequestIdRef.current !== requestId) return;
        setExampleDialog(null);
        setExampleResponseView((current) =>
          current !== null && current.exampleId === saved.id
            ? { ...current, name: saved.name }
            : current,
        );
        await loadExamplesForRequest(requestId);
        pushToast({
          key: 'example',
          tone: 'success',
          message: { kind: 'plain', key: 'exampleRenamed' },
        });
      }
    } catch (error) {
      if (activeRequestIdRef.current !== requestId) return;
      const apiError = toApiError(error);
      setExampleDialogInvalid(true);
      showExampleError(
        error,
        dialog.kind === 'rename' ? 'exampleRenameFailed' : 'exampleCreateFailed',
      );
      if (apiError.code === 'SAVE_CONFLICT' || apiError.code === 'EXAMPLE_NOT_FOUND') {
        void loadExamplesForRequest(requestId);
      }
    } finally {
      exampleBusyRef.current = false;
      setExampleBusy(false);
    }
  };

  const performLoadExample = async (summary: SavedExampleSummary, requestId: string) => {
    if (!desktopReady || exampleBusyRef.current) return;
    exampleBusyRef.current = true;
    setExampleBusy(true);
    dismissToastKey('example');
    try {
      const loaded = await desktopClient.exampleLoad({ requestId, exampleId: summary.id });
      if (activeRequestIdRef.current !== requestId) return;
      draftContentVersionRef.current += 1;
      bodyDraftCacheRef.current = {};
      setDraft((current) => draftFromExample(loaded.request, current, requestId));
      setDirty(true);
      setActiveRequestId(requestId);
      setResponseView('raw');
      executionRef.current = null;
      setExecution(null);
      setHistoryDetail(null);
      setExampleResponseView(
        loaded.response !== null
          ? {
              requestId,
              exampleId: loaded.id,
              name: loaded.name,
              response: loaded.response,
            }
          : null,
      );
      setExampleDetails((previous) => ({
        ...previous,
        [loaded.id]: { revision: loaded.revision, request: loaded.request },
      }));
      pushToast({
        key: 'example',
        tone: 'success',
        message: { kind: 'exampleLoaded', name: loaded.name },
      });
    } catch (error) {
      if (activeRequestIdRef.current !== requestId) return;
      showExampleError(error, 'exampleLoadFailed');
      if (toApiError(error).code === 'EXAMPLE_NOT_FOUND') {
        void loadExamplesForRequest(requestId);
      }
    } finally {
      exampleBusyRef.current = false;
      setExampleBusy(false);
    }
  };

  const performDeleteExample = async (summary: SavedExampleSummary, requestId: string) => {
    if (!desktopReady || exampleBusyRef.current) return;
    exampleBusyRef.current = true;
    setExampleBusy(true);
    dismissToastKey('example');
    try {
      const list = await desktopClient.exampleDelete({ requestId, exampleId: summary.id });
      if (activeRequestIdRef.current !== requestId) return;
      if (list.requestId === requestId) {
        applyExampleListResponse(requestId, list);
      } else {
        void loadExamplesForRequest(requestId);
      }
      setExampleResponseView((current) =>
        current !== null && current.exampleId === summary.id ? null : current,
      );
      pushToast({
        key: 'example',
        tone: 'success',
        message: { kind: 'plain', key: 'exampleDeleted' },
      });
    } catch (error) {
      if (activeRequestIdRef.current !== requestId) return;
      showExampleError(error, 'exampleDeleteFailed');
      const code = toApiError(error).code;
      if (code === 'EXAMPLE_NOT_FOUND' || code === 'SAVE_CONFLICT') {
        void loadExamplesForRequest(requestId);
      }
    } finally {
      exampleBusyRef.current = false;
      setExampleBusy(false);
    }
  };

  const performSaveResponse = async (summary: SavedExampleSummary, requestId: string) => {
    const current = executionRef.current;
    if (
      current === null ||
      current.phase !== 'completed' ||
      current.httpStatus === null ||
      historyDetail !== null ||
      exampleResponseView !== null
    ) {
      pushToast({
        key: 'example',
        tone: 'error',
        message: { kind: 'plain', key: 'exampleResponseNeedsCompleted' },
      });
      return;
    }
    if (!desktopReady || exampleBusyRef.current) return;
    const snapshot = exampleResponseFromExecution(current);
    exampleBusyRef.current = true;
    setExampleBusy(true);
    dismissToastKey('example');
    try {
      const loaded = await desktopClient.exampleLoad({ requestId, exampleId: summary.id });
      if (activeRequestIdRef.current !== requestId) return;
      const saved = await desktopClient.exampleSave(
        withTemporaryVariables(temporaryVariables, {
          draft: {
            id: loaded.id,
            requestId,
            name: loaded.name,
            request: loaded.request,
            response: snapshot,
            baseRevision: loaded.revision,
          },
        }),
      );
      if (activeRequestIdRef.current !== requestId) return;
      setExampleResponseView((view) =>
        view !== null && view.exampleId === saved.id && saved.response !== null
          ? { ...view, name: saved.name, response: saved.response }
          : view,
      );
      await loadExamplesForRequest(requestId);
      pushToast({
        key: 'example',
        tone: 'success',
        message: { kind: 'plain', key: responseSavedToastKey(snapshot) },
      });
    } catch (error) {
      if (activeRequestIdRef.current !== requestId) return;
      showExampleError(error, 'exampleResponseSaveFailed');
      const code = toApiError(error).code;
      if (code === 'SAVE_CONFLICT' || code === 'EXAMPLE_NOT_FOUND') {
        void loadExamplesForRequest(requestId);
      }
    } finally {
      exampleBusyRef.current = false;
      setExampleBusy(false);
    }
  };

  const handleCopyExample = async (
    event: ReactMouseEvent<HTMLButtonElement>,
    summary: SavedExampleSummary,
  ) => {
    void event;
    const requestId = activeRequestId;
    if (requestId === null || !desktopReady || exampleBusyRef.current) return;
    exampleBusyRef.current = true;
    setExampleBusy(true);
    dismissToastKey('example');
    try {
      const loaded = await desktopClient.exampleLoad({ requestId, exampleId: summary.id });
      if (activeRequestIdRef.current !== requestId) return;
      await desktopClient.exampleSave(
        withTemporaryVariables(temporaryVariables, {
          draft: {
            id: null,
            requestId,
            name: exampleCopyName(loaded.name, t('exampleCopySuffix')),
            request: loaded.request,
            response: loaded.response,
            baseRevision: null,
          },
        }),
      );
      if (activeRequestIdRef.current !== requestId) return;
      await loadExamplesForRequest(requestId);
      pushToast({
        key: 'example',
        tone: 'success',
        message: { kind: 'plain', key: 'exampleCopied' },
      });
    } catch (error) {
      if (activeRequestIdRef.current !== requestId) return;
      showExampleError(error, 'exampleCopyFailed');
      const code = toApiError(error).code;
      if (code === 'EXAMPLE_NOT_FOUND' || code === 'SAVE_CONFLICT') {
        void loadExamplesForRequest(requestId);
      }
    } finally {
      exampleBusyRef.current = false;
      setExampleBusy(false);
    }
  };

  const requestSaveResponseDisabled = () => {
    if (execution === null || execution.phase !== 'completed' || execution.httpStatus === null) {
      return true;
    }
    if (historyDetail !== null || exampleResponseView !== null) return true;
    return false;
  };

  const handleLoadExampleClick = (
    event: ReactMouseEvent<HTMLButtonElement>,
    summary: SavedExampleSummary,
  ) => {
    const requestId = activeRequestId;
    if (requestId === null || !desktopReady || exampleBusyRef.current) return;
    if (dirty) {
      exampleConfirmTriggerRef.current = event.currentTarget;
      setPendingExampleConfirm({ kind: 'load', example: summary, requestId });
      pushToast({
        key: 'example-confirm',
        tone: 'warning',
        message: { kind: 'exampleLoadConfirm', name: summary.name },
        interactive: true,
      });
      return;
    }
    void performLoadExample(summary, requestId);
  };

  const handleDeleteExampleClick = (
    event: ReactMouseEvent<HTMLButtonElement>,
    summary: SavedExampleSummary,
  ) => {
    const requestId = activeRequestId;
    if (requestId === null || !desktopReady || exampleBusyRef.current) return;
    exampleConfirmTriggerRef.current = event.currentTarget;
    setPendingExampleConfirm({ kind: 'delete', example: summary, requestId });
    pushToast({
      key: 'example-confirm',
      tone: 'warning',
      message: { kind: 'exampleDeleteConfirm', name: summary.name },
      interactive: true,
    });
  };

  const handleSaveResponseClick = (
    event: ReactMouseEvent<HTMLButtonElement>,
    summary: SavedExampleSummary,
  ) => {
    const requestId = activeRequestId;
    if (requestId === null || !desktopReady || exampleBusyRef.current) return;
    if (requestSaveResponseDisabled()) return;
    if (summary.responseStatus !== null) {
      exampleConfirmTriggerRef.current = event.currentTarget;
      setPendingExampleConfirm({ kind: 'overwriteResponse', example: summary, requestId });
      pushToast({
        key: 'example-confirm',
        tone: 'warning',
        message: { kind: 'exampleResponseConfirm', name: summary.name },
        interactive: true,
      });
      return;
    }
    void performSaveResponse(summary, requestId);
  };

  const handleExampleConfirmCancel = () => {
    setPendingExampleConfirm(null);
    dismissToastKey('example-confirm');
  };

  const handleExampleConfirmAccept = () => {
    const pending = pendingExampleConfirm;
    setPendingExampleConfirm(null);
    dismissToastKey('example-confirm');
    if (pending === null || !desktopReady) return;
    if (activeRequestIdRef.current !== pending.requestId) return;
    if (pending.kind === 'delete') {
      void performDeleteExample(pending.example, pending.requestId);
    } else if (pending.kind === 'load') {
      void performLoadExample(pending.example, pending.requestId);
    } else {
      void performSaveResponse(pending.example, pending.requestId);
    }
  };

  const openBulkHeaders = (event: ReactMouseEvent<HTMLButtonElement>) => {
    if (!desktopReady) return;
    bulkHeadersTriggerRef.current = event.currentTarget;
    setBulkHeadersText(serializeBulkHeaders(draft.headers));
    setBulkHeadersErrors([]);
    setBulkHeadersOpen(true);
  };

  const closeBulkHeaders = () => {
    setBulkHeadersOpen(false);
    setBulkHeadersErrors([]);
  };

  const applyBulkHeaders = () => {
    const parsed = parseBulkHeaders(bulkHeadersText);
    if (parsed.errors.length > 0) {
      setBulkHeadersErrors(parsed.errors);
      return;
    }
    updateDraft((current) => ({ ...current, headers: parsed.headers }));
    setBulkHeadersOpen(false);
    setBulkHeadersErrors([]);
  };

  const bulkHeaderErrorLabel = (issue: BulkHeaderIssue): string => {
    const reason =
      issue.kind === 'missingColon'
        ? t('bulkHeadersErrorMissingColon')
        : issue.kind === 'emptyKey'
          ? t('bulkHeadersErrorEmptyKey')
          : issue.kind === 'controlChars'
            ? t('bulkHeadersErrorControlChars')
            : t('bulkHeadersErrorTooManyRows');
    return language === 'zh' ? `第 ${issue.line} 行：${reason}` : `Line ${issue.line}: ${reason}`;
  };

  const handlePathParamRowsChange = (rows: KeyValue[]) => {
    if (rows.length > MAX_PATH_PARAMS) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'plain', key: 'pathParamLimitExceeded' },
      });
      return;
    }
    const encoder = new TextEncoder();
    if (rows.some((row) => encoder.encode(row.value).length > MAX_PATH_PARAM_VALUE_BYTES)) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'plain', key: 'pathParamValueTooLong' },
      });
      return;
    }
    updateDraft((current) => ({ ...current, pathParams: rows }));
  };

  const addMissingPathParams = () => {
    if (detected.every((name) => draft.pathParams.some((row) => row.key === name && row.enabled))) {
      return;
    }
    const nextRows = draft.pathParams.map((row) => ({ ...row }));
    for (const name of detected) {
      const existing = nextRows.find((row) => row.key === name);
      if (existing !== undefined) {
        existing.enabled = true;
      } else {
        nextRows.push({ key: name, value: '', enabled: true });
      }
    }
    if (nextRows.length > MAX_PATH_PARAMS) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'plain', key: 'pathParamLimitExceeded' },
      });
      return;
    }
    updateDraft((current) => ({ ...current, pathParams: nextRows }));
  };

  const handleBinaryFileSelect = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    try {
      event.target.value = '';
    } catch {
      // Some environments disallow resetting file inputs directly.
    }
    if (!file) return;
    if (file.size > MAX_BINARY_BODY_BYTES) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'plain', key: 'fileTooLarge' },
      });
      return;
    }
    try {
      const value = await readFileAsBase64(file);
      updateDraft((current) => ({ ...current, body: value, bodyFileName: file.name }));
    } catch (error) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'api', key: 'loadFailed', error: toApiError(error) },
      });
    }
  };

  const clearBinaryFile = () => {
    updateDraft((current) => ({ ...current, body: '', bodyFileName: null }));
  };

  const updateMultipartRow = (index: number, patch: Partial<MultipartField>) => {
    updateDraft((current) => ({
      ...current,
      multipartFields: current.multipartFields.map((field, rowIndex) =>
        rowIndex === index ? { ...field, ...patch } : field,
      ),
    }));
  };

  const addMultipartField = (kind: MultipartFieldKind) => {
    if (draft.multipartFields.length >= MAX_MULTIPART_FIELDS) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'plain', key: 'multipartLimitExceeded' },
      });
      return;
    }
    updateDraft((current) => ({
      ...current,
      multipartFields: [...current.multipartFields, newMultipartField(kind)],
    }));
  };

  const removeMultipartField = (index: number) => {
    updateDraft((current) => ({
      ...current,
      multipartFields: current.multipartFields.filter((_, rowIndex) => rowIndex !== index),
    }));
  };

  const handleMultipartKeyChange = (index: number, value: string) => {
    if (new TextEncoder().encode(value).length > MAX_MULTIPART_KEY_BYTES) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'plain', key: 'multipartKeyInvalid' },
      });
      return;
    }
    updateMultipartRow(index, { key: value });
  };

  const handleMultipartTextChange = (index: number, value: string) => {
    if (new TextEncoder().encode(value).length > MAX_MULTIPART_TEXT_BYTES) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'plain', key: 'multipartTextTooLarge' },
      });
      return;
    }
    updateMultipartRow(index, { value });
  };

  const handleMultipartKindChange = (index: number, kind: MultipartFieldKind) => {
    updateMultipartRow(index, {
      kind,
      value: '',
      fileName: null,
      contentType: null,
    });
  };

  const multipartFileTotalExcluding = (excludedIndex: number): number =>
    draft.multipartFields.reduce((sum, field, index) => {
      if (index === excludedIndex || field.kind !== 'file') return sum;
      return sum + base64DecodedByteLength(field.value);
    }, 0);

  const handleMultipartFileSelect = async (
    event: React.ChangeEvent<HTMLInputElement>,
    index: number,
  ) => {
    const file = event.target.files?.[0];
    try {
      event.target.value = '';
    } catch {
      // Some environments disallow resetting file inputs directly.
    }
    if (!file) return;
    if (file.size > MAX_MULTIPART_FILE_BYTES) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'plain', key: 'fileTooLarge' },
      });
      return;
    }
    if (multipartFileTotalExcluding(index) + file.size > MAX_MULTIPART_TOTAL_FILE_BYTES) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'plain', key: 'multipartTotalTooLarge' },
      });
      return;
    }
    try {
      const value = await readFileAsBase64(file);
      updateMultipartRow(index, {
        value,
        fileName: file.name,
        contentType: file.type === '' ? null : file.type,
      });
    } catch (error) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'api', key: 'loadFailed', error: toApiError(error) },
      });
    }
  };

  const clearMultipartFile = (index: number) => {
    updateMultipartRow(index, { value: '', fileName: null, contentType: null });
  };

  const handleGraphqlVariablesChange = (value: string) => {
    if (new TextEncoder().encode(value).length > MAX_GRAPHQL_VARIABLES_BYTES) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'plain', key: 'graphqlVariablesTooLarge' },
      });
      return;
    }
    updateDraft((current) => ({ ...current, graphqlVariables: value }));
  };

  const handleGraphqlOperationNameChange = (value: string) => {
    if (new TextEncoder().encode(value).length > MAX_GRAPHQL_OPERATION_NAME_BYTES) {
      pushToast({
        key: 'request',
        tone: 'error',
        message: { kind: 'plain', key: 'graphqlOperationNameTooLong' },
      });
      return;
    }
    updateDraft((current) => ({
      ...current,
      graphqlOperationName: value === '' ? null : value,
    }));
  };

  const downloadDisabledReasonKey = (): MessageKey | null => {
    if (exampleResponseView !== null) return null;
    if (historyDetail !== null) {
      if (historyDetail.loading || historyDetail.error !== null || !historyDetail.item.hasBody) {
        return 'downloadDisabledReason';
      }
      const total = Number(historyDetail.item.bodySizeBytes);
      if (Number.isFinite(total) && total > MAX_RESPONSE_DOWNLOAD_BYTES) {
        return 'downloadTooLargeReason';
      }
      return null;
    }
    if (execution === null) return 'downloadDisabledReason';
    if (
      execution.phase === 'starting' ||
      execution.phase === 'running' ||
      execution.phase === 'cancelling'
    ) {
      return 'downloadRunningReason';
    }
    if (execution.phase === 'failed' || execution.executionId === null) {
      return 'downloadDisabledReason';
    }
    const totalRaw = execution.bodySizeBytes ?? execution.receivedBytes;
    const total = Number(totalRaw);
    if (!Number.isFinite(total)) return 'downloadDisabledReason';
    if (total > MAX_RESPONSE_DOWNLOAD_BYTES) return 'downloadTooLargeReason';
    return null;
  };

  const handleDownloadResponse = async () => {
    if (downloadBusyRef.current) return;
    if (downloadDisabledReasonKey() !== null) return;
    downloadBusyRef.current = true;
    setDownloadBusy(true);
    try {
      if (exampleResponseView !== null) {
        const response = exampleResponseView.response;
        const disposition =
          response.headers.find((header) => header.key.toLowerCase() === 'content-disposition')
            ?.value ?? null;
        const fileName = deriveDownloadFileName({
          contentDisposition: disposition,
          url: draft.url,
          status: response.status,
        });
        triggerBlobDownload(
          new Blob([response.body], { type: 'text/plain;charset=utf-8' }),
          fileName,
        );
        pushToast({
          key: 'response-download',
          tone: 'info',
          message: {
            kind: 'plain',
            key: response.bodyTruncated
              ? 'downloadExamplePreviewTruncatedToast'
              : 'downloadExamplePreviewToast',
          },
        });
        return;
      }
      const executionId =
        historyDetail !== null ? historyDetail.item.executionId : execution?.executionId;
      if (executionId === null || executionId === undefined) return;
      const chunks: Uint8Array[] = [];
      let offset = 0n;
      let eof = false;
      while (!eof) {
        const slice = await desktopClient.executionReadBody({
          executionId,
          offset: offset.toString(),
          length: String(BODY_PAGE_MAX_BYTES),
        });
        const binary = atob(slice.dataBase64);
        const bytes = new Uint8Array(binary.length);
        for (let index = 0; index < binary.length; index += 1) {
          bytes[index] = binary.charCodeAt(index);
        }
        chunks.push(bytes);
        offset += BigInt(slice.returnedBytes);
        if (offset > BigInt(MAX_RESPONSE_DOWNLOAD_BYTES)) {
          throw new Error('Response exceeds download limit');
        }
        eof = slice.eof;
      }
      const responseHeaders = historyDetail !== null ? [] : (execution?.headers ?? []);
      const disposition =
        responseHeaders.find(
          (header) => header.enabled && header.key.toLowerCase() === 'content-disposition',
        )?.value ?? null;
      const contentType =
        responseHeaders.find(
          (header) => header.enabled && header.key.toLowerCase() === 'content-type',
        )?.value ?? 'application/octet-stream';
      const url = historyDetail !== null ? historyDetail.item.url : draft.url;
      const status = historyDetail !== null ? historyDetail.item.httpStatus : execution?.httpStatus;
      const fileName = deriveDownloadFileName({
        contentDisposition: disposition,
        url,
        status,
      });
      triggerBlobDownload(
        new Blob(
          chunks.map(
            (chunk) =>
              chunk.buffer.slice(
                chunk.byteOffset,
                chunk.byteOffset + chunk.byteLength,
              ) as ArrayBuffer,
          ),
          { type: contentType },
        ),
        fileName,
      );
      pushToast({
        key: 'response-download',
        tone: 'success',
        message: { kind: 'plain', key: 'downloadSuccess' },
      });
    } catch (error) {
      pushToast({
        key: 'response-download',
        tone: 'error',
        message: { kind: 'api', key: 'downloadFailed', error: toApiError(error) },
      });
    } finally {
      downloadBusyRef.current = false;
      setDownloadBusy(false);
    }
  };

  const saveResponseDisabledReasonKey = (): MessageKey | null => {
    if (!desktopReady || activeRequestId === null) return 'saveResponseUnsavedDraft';
    if (historyDetail !== null || exampleResponseView !== null) return 'saveResponseRequiresLive';
    if (execution === null || execution.phase !== 'completed' || execution.httpStatus === null) {
      return 'exampleResponseNeedsCompleted';
    }
    return null;
  };

  const handleSaveResponseAsNewExample = (event: ReactMouseEvent<HTMLButtonElement>) => {
    if (saveResponseDisabledReasonKey() !== null || exampleBusyRef.current) return;
    exampleDialogTriggerRef.current = event.currentTarget;
    setExampleDialog({ kind: 'createWithResponse' });
    setExampleDialogName(defaultResponseExampleName(draft));
    setExampleDialogInvalid(false);
    dismissToastKey('example');
  };

  const handleSave = async () => {
    if (!desktopReady || savingRef.current) return;
    const draftToSave = draft;
    const placementAtStart = draftToSave.id === null ? pendingPlacement : null;
    const contextAtStart = draftContextRef.current;
    const contentVersionAtStart = draftContentVersionRef.current;
    savingRef.current = true;
    setSaving(true);
    dismissToastKeys(['save', 'field', 'confirm', 'reload']);
    try {
      const saved = await desktopClient.requestSave(
        withTemporaryVariables(
          temporaryVariables,
          placementAtStart === null
            ? { draft: draftToSave }
            : { draft: draftToSave, placement: placementAtStart },
        ),
      );
      if (draftContextRef.current === contextAtStart) {
        let newerEditsRemain = false;
        if (draftContentVersionRef.current === contentVersionAtStart) {
          draftContentVersionRef.current += 1;
          setDraft(draftFromDefinition(saved));
          setActiveRequestId(saved.id);
          setDirty(false);
        } else {
          // The user edited while the save was in flight: keep the newer content and Dirty,
          // only advance the saved identity so the next save uses the new baseRevision.
          newerEditsRemain = true;
          setDraft((current) => ({
            ...current,
            id: saved.id,
            baseRevision: saved.revision,
          }));
          setActiveRequestId(saved.id);
        }
        if (placementAtStart !== null) {
          setPendingPlacement(null);
          expandContext(placementAtStart.collectionId, placementAtStart.parentFolderId);
          setSelectedContext({
            collectionId: placementAtStart.collectionId,
            folderId: placementAtStart.parentFolderId,
          });
        }
        pushToast({
          key: 'save',
          tone: 'success',
          message: {
            kind: 'plain',
            key: newerEditsRemain ? 'saveSuccessDraftRemains' : 'saveSuccess',
          },
        });
      }
      try {
        const refreshSeq = ++workspaceSeqRef.current;
        const view = await desktopClient.workspaceOpen();
        if (refreshSeq === workspaceSeqRef.current) {
          setWorkspace(view);
        }
      } catch {
        // A post-save list refresh failure must not be reported as a save failure.
      }
    } catch (error) {
      // C1-3: a failure for a draft the user already navigated away from must not surface on
      // the newly selected request.
      if (draftContextRef.current !== contextAtStart) return;
      const apiError = toApiError(error);
      if (apiError.fieldErrors.length > 0) {
        pushToast({ key: 'field', tone: 'error', message: { kind: 'fields', error: apiError } });
        focusUnresolvedVariableField(apiError);
      } else if (
        apiError.code === 'SAVE_CONFLICT' &&
        draftToSave.id === null &&
        placementAtStart !== null
      ) {
        pushToast({
          key: 'tree',
          tone: 'error',
          message: { kind: 'plain', key: 'treeConflict' },
        });
      } else {
        pushToast({
          key: 'save',
          tone: 'error',
          message: { kind: 'api', key: 'saveFailed', error: apiError },
          action: apiError.code === 'SAVE_CONFLICT' ? 'reload' : undefined,
        });
      }
    } finally {
      savingRef.current = false;
      setSaving(false);
    }
  };

  const handleConflictReloadClick = () => {
    if (draft.id === null || !hasReloadAction) return;
    pushToast({
      key: 'confirm',
      tone: 'warning',
      message: { kind: 'confirm' },
      interactive: true,
    });
  };

  const handleConflictKeepDraft = () => {
    dismissToastKey('confirm');
  };

  const handleConflictConfirmReload = () => {
    const id = draft.id;
    dismissToastKey('confirm');
    if (id === null) return;
    void loadRequestById(id, 'reload');
  };

  const updateEnvironmentDraft = (
    update: (current: EnvironmentDraftState) => EnvironmentDraftState,
  ) => {
    environmentContentVersionRef.current += 1;
    setEnvironmentDraft((current) => (current === null ? current : update(current)));
    setEnvironmentDirty(true);
    dismissToastKey('environment');
  };

  const warnEnvironmentDirty = () => {
    pushToast({
      key: 'environment',
      tone: 'warning',
      message: { kind: 'plain', key: 'environmentDirtyHint' },
    });
  };

  const handleEnvironmentSetActive = async (environmentId: string) => {
    if (environmentId === '' || environmentSwitching || environmentSaving) return;
    if (environmentId === environmentList.activeEnvironmentId) return;
    if (environmentDirty) {
      warnEnvironmentDirty();
      return;
    }
    setEnvironmentSwitching(true);
    try {
      const list = await desktopClient.environmentSetActive({ environmentId });
      setEnvironmentList(list);
      applyEnvironmentList(list);
      dismissToastKey('environment');
    } catch (error) {
      pushToast({
        key: 'environment',
        tone: 'error',
        message: { kind: 'api', key: 'environmentSwitchFailed', error: toApiError(error) },
      });
    } finally {
      setEnvironmentSwitching(false);
    }
  };

  const handleCreateEnvironment = async () => {
    const name = newEnvironmentName.trim();
    if (!desktopReady || environmentSwitching || environmentSaving) return;
    if (environmentDirty) {
      warnEnvironmentDirty();
      return;
    }
    if (name === '') return;
    setEnvironmentSwitching(true);
    try {
      const list = await desktopClient.environmentCreate({ name });
      setEnvironmentList(list);
      applyEnvironmentList(list);
      setNewEnvironmentName('');
      dismissToastKey('environment');
      pushToast({
        key: 'environment',
        tone: 'success',
        message: { kind: 'plain', key: 'environmentCreated' },
      });
    } catch (error) {
      const apiError = toApiError(error);
      if (apiError.fieldErrors.length > 0) {
        pushToast({
          key: 'environment',
          tone: 'error',
          message: { kind: 'fields', error: apiError },
        });
      } else {
        pushToast({
          key: 'environment',
          tone: 'error',
          message: { kind: 'api', key: 'environmentCreateFailed', error: apiError },
        });
      }
    } finally {
      setEnvironmentSwitching(false);
    }
  };

  const handleEnvironmentSave = async () => {
    if (!desktopReady || environmentSavingRef.current || environmentDraft === null) return;
    const draftToSave = environmentDraft;
    const contentVersionAtStart = environmentContentVersionRef.current;
    environmentSavingRef.current = true;
    setEnvironmentSaving(true);
    dismissToastKey('environment');
    try {
      const list = await desktopClient.environmentUpdate({
        environmentId: draftToSave.environmentId,
        name: draftToSave.name,
        variables: draftToSave.variables.map((variable) =>
          variable.valueKind === 'secret'
            ? {
                key: variable.key,
                enabled: variable.enabled,
                valueKind: 'secret' as const,
                value: null,
                secretRef: null,
                secretConfigured: false,
              }
            : {
                key: variable.key,
                enabled: variable.enabled,
                valueKind: 'plain' as const,
                value: variable.value ?? '',
                secretRef: null,
                secretConfigured: false,
              },
        ),
        baseRevision: draftToSave.baseRevision,
      });
      setEnvironmentList(list);
      const saved = list.environments.find((env) => env.id === draftToSave.environmentId) ?? null;
      if (saved !== null && environmentContentVersionRef.current === contentVersionAtStart) {
        applyEnvironmentList(list);
      } else if (saved !== null) {
        // Edits made while the save was in flight stay dirty; only advance the revision base.
        setEnvironmentDraft((current) =>
          current !== null && current.environmentId === saved.id
            ? { ...current, baseRevision: saved.revision }
            : current,
        );
        setEnvironmentDirty(true);
      } else {
        applyEnvironmentList(list);
      }
      pushToast({
        key: 'environment',
        tone: 'success',
        message: { kind: 'plain', key: 'environmentSaved' },
      });
    } catch (error) {
      const apiError = toApiError(error);
      if (apiError.code === 'SAVE_CONFLICT') {
        pushToast({
          key: 'environment',
          tone: 'error',
          message: { kind: 'plain', key: 'environmentSaveConflict' },
        });
        void desktopClient
          .environmentList()
          .then((list) => setEnvironmentList(list))
          .catch(() => undefined);
      } else if (apiError.fieldErrors.length > 0) {
        pushToast({
          key: 'environment',
          tone: 'error',
          message: { kind: 'fields', error: apiError },
        });
      } else {
        pushToast({
          key: 'environment',
          tone: 'error',
          message: { kind: 'api', key: 'environmentSaveFailed', error: apiError },
        });
      }
    } finally {
      environmentSavingRef.current = false;
      setEnvironmentSaving(false);
    }
  };

  const handleEnvironmentRevert = () => {
    if (environmentSaving) return;
    applyEnvironmentList(environmentList);
    dismissToastKey('environment');
  };

  const updateEnvironmentSecretInput = (key: string, value: string) => {
    setEnvironmentSecretInputs((current) => ({ ...current, [key]: value }));
  };

  const handleEnvironmentSecretSave = async (key: string) => {
    if (
      !desktopReady ||
      environmentDraft === null ||
      environmentDirty ||
      environmentSaving ||
      environmentSwitching ||
      environmentSecretBusyRef.current
    ) {
      return;
    }
    const value = environmentSecretInputs[key] ?? '';
    if (value === '') return;
    environmentSecretBusyRef.current = true;
    setEnvironmentSecretBusy(true);
    dismissToastKey('environment');
    try {
      const list = await desktopClient.environmentSetSecret({
        environmentId: environmentDraft.environmentId,
        key,
        value,
      });
      setEnvironmentList(list);
      applyEnvironmentList(list);
      pushToast({
        key: 'environment',
        tone: 'success',
        message: { kind: 'plain', key: 'environmentSecretSaved' },
      });
    } catch (error) {
      const apiError = toApiError(error);
      if (apiError.fieldErrors.length > 0) {
        pushToast({
          key: 'environment',
          tone: 'error',
          message: { kind: 'fields', error: apiError },
        });
      } else {
        pushToast({
          key: 'environment',
          tone: 'error',
          message: { kind: 'api', key: 'environmentSecretSaveFailed', error: apiError },
        });
      }
    } finally {
      environmentSecretBusyRef.current = false;
      setEnvironmentSecretBusy(false);
    }
  };

  const handleEnvironmentSecretClear = async (key: string) => {
    if (
      !desktopReady ||
      environmentDraft === null ||
      environmentDirty ||
      environmentSaving ||
      environmentSwitching ||
      environmentSecretBusyRef.current ||
      secretConfiguredByKey[key] !== true
    ) {
      return;
    }
    environmentSecretBusyRef.current = true;
    setEnvironmentSecretBusy(true);
    dismissToastKey('environment');
    try {
      const list = await desktopClient.environmentClearSecret({
        environmentId: environmentDraft.environmentId,
        key,
      });
      setEnvironmentList(list);
      applyEnvironmentList(list);
      pushToast({
        key: 'environment',
        tone: 'success',
        message: { kind: 'plain', key: 'environmentSecretCleared' },
      });
    } catch (error) {
      pushToast({
        key: 'environment',
        tone: 'error',
        message: { kind: 'api', key: 'environmentSecretClearFailed', error: toApiError(error) },
      });
    } finally {
      environmentSecretBusyRef.current = false;
      setEnvironmentSecretBusy(false);
    }
  };

  const handleEnvironmentDeleteRequest = () => {
    if (!desktopReady || environmentSaving || environmentSwitching || environmentDraft === null) {
      return;
    }
    const active =
      environmentList.environments.find((env) => env.id === environmentList.activeEnvironmentId) ??
      null;
    if (active === null) return;
    const hasSecrets = active.variables.some((variable) => variable.valueKind === 'secret');
    pushToast({
      key: 'env-confirm',
      tone: 'warning',
      message: { kind: 'envDeleteConfirm', name: active.name, hasSecrets },
      interactive: true,
    });
  };

  const handleEnvConfirmCancel = () => {
    dismissToastKey('env-confirm');
  };

  const handleEnvConfirmAccept = () => {
    const environmentId = environmentDraft?.environmentId ?? environmentList.activeEnvironmentId;
    dismissToastKey('env-confirm');
    if (environmentId === null || !desktopReady) return;
    void (async () => {
      setEnvironmentSwitching(true);
      try {
        const list = await desktopClient.environmentDelete({ environmentId });
        setEnvironmentList(list);
        applyEnvironmentList(list);
        dismissToastKey('environment');
        pushToast({
          key: 'environment',
          tone: 'success',
          message: { kind: 'plain', key: 'environmentDeleted' },
        });
      } catch (error) {
        pushToast({
          key: 'environment',
          tone: 'error',
          message: { kind: 'api', key: 'environmentDeleteFailed', error: toApiError(error) },
        });
      } finally {
        setEnvironmentSwitching(false);
      }
    })();
  };

  const announceExecutionTerminal = (state: ExecutionState) => {
    if (state.phase === 'failed' && state.error !== null) {
      pushToast({
        key: 'execute',
        tone: 'error',
        message: { kind: 'api', error: state.error, showCode: true },
      });
    } else if (state.phase === 'cancelled') {
      pushToast({
        key: 'response-cancelled',
        tone: 'info',
        message: { kind: 'plain', key: 'cancelledNote' },
      });
    }
    if (state.previewTruncated) {
      pushToast({
        key: 'response-truncated',
        tone: 'info',
        message: { kind: 'plain', key: 'truncationNotice' },
      });
    }
    if (state.previewInvalidUtf8) {
      pushToast({
        key: 'response-binary',
        tone: 'warning',
        message: { kind: 'plain', key: 'binaryNotice' },
      });
    }
  };

  const handleExecute = async () => {
    if (!desktopReady || !canAcceptNewExecution(executionRef.current)) return;
    setExampleResponseView(null);
    const contextAtStart = draftContextRef.current;
    // Snapshot the placement context before awaiting so later selection changes cannot swap it.
    const executeParams = buildRequestExecuteParams(
      draft,
      draft.id === null ? pendingPlacement : null,
      activeCollectionId,
      temporaryVariables,
    );
    dismissToastKeys([
      'field',
      'request',
      'execute',
      'response-cancelled',
      'response-truncated',
      'response-binary',
      'response-format',
      'reload',
      'history-detail',
      'history-page',
      'history-binary',
      'history-truncated',
      'history-headers',
    ]);
    setHistoryDetail(null);
    setResponseTab('body');
    setResponseView('raw');
    const runId = ++runCounterRef.current;
    setExecutionState(newExecutionState(runId));
    const handleEvent = (event: ExecutionEvent) => {
      const previous = executionRef.current;
      if (previous === null || previous.runId !== runId) return;
      const next = applyExecutionEvent(previous, event);
      if (next === previous) return;
      setExecutionState(next);
      if (!isTerminalPhase(previous.phase) && isTerminalPhase(next.phase)) {
        announceExecutionTerminal(next);
      }
      if (
        next.executionId !== null &&
        next.cancelRequested &&
        !next.cancelInFlight &&
        !isTerminalPhase(next.phase)
      ) {
        startCancel(runId, next.executionId);
      }
    };
    try {
      const response = await desktopClient.requestExecute(executeParams, handleEvent);
      const next = updateExecution((previous) =>
        previous !== null && previous.runId === runId
          ? applyExecuteResponse(previous, response.executionId)
          : previous,
      );
      if (
        next !== null &&
        next.runId === runId &&
        next.executionId !== null &&
        next.cancelRequested &&
        !next.cancelInFlight &&
        !isTerminalPhase(next.phase)
      ) {
        startCancel(runId, next.executionId);
      }
    } catch (error) {
      const apiError = toApiError(error);
      let failedInPlace = false;
      const previous = executionRef.current;
      if (previous !== null && previous.runId === runId) {
        if (
          previous.eventCount === 0 &&
          previous.executionId === null &&
          !isTerminalPhase(previous.phase)
        ) {
          setExecutionState(null);
        } else {
          failedInPlace = !isTerminalPhase(previous.phase);
          updateExecution((state) =>
            state !== null && state.runId === runId
              ? applyExecuteRejection(state, apiError)
              : state,
          );
        }
      }
      if (draftContextRef.current !== contextAtStart) return;
      if (apiError.fieldErrors.length > 0) {
        pushToast({ key: 'field', tone: 'error', message: { kind: 'fields', error: apiError } });
        focusUnresolvedVariableField(apiError);
      } else if (failedInPlace) {
        pushToast({
          key: 'execute',
          tone: 'error',
          message: { kind: 'api', error: apiError, showCode: true },
        });
      } else {
        pushToast({
          key: 'request',
          tone: 'error',
          message: { kind: 'api', error: apiError },
        });
      }
    }
  };

  const handleCancel = () => {
    const current = executionRef.current;
    if (current === null || isTerminalPhase(current.phase)) return;
    if (current.cancelRequested || current.cancelInFlight) return;
    const next = applyCancelIntent(current);
    if (next === current) return;
    setExecutionState(next);
    if (next.executionId !== null) {
      startCancel(next.runId, next.executionId);
    }
  };

  const announceHistorySlice = (item: HistoryItem, slice: BodySlice) => {
    const markOnce = (kind: string): boolean => {
      const markKey = `${item.executionId}:${kind}`;
      if (historyAnnouncementsRef.current.has(markKey)) return false;
      historyAnnouncementsRef.current.add(markKey);
      return true;
    };
    if (BigInt(slice.totalBytes) > BigInt(slice.returnedBytes) && markOnce('page')) {
      pushToast({
        key: 'history-page',
        tone: 'info',
        message: { kind: 'historyPage', returned: slice.returnedBytes, total: slice.totalBytes },
      });
    }
    if (!slice.utf8Valid && markOnce('binary')) {
      pushToast({
        key: 'history-binary',
        tone: 'warning',
        message: { kind: 'plain', key: 'historyBinaryNotice' },
      });
    }
    if (item.previewTruncated && markOnce('truncated')) {
      pushToast({
        key: 'history-truncated',
        tone: 'info',
        message: { kind: 'plain', key: 'truncationNotice' },
      });
    }
  };

  const openHistoryItem = async (item: HistoryItem) => {
    setExampleResponseView(null);
    setResponseTab('body');
    setResponseView('raw');
    dismissToastKeys([
      'history-detail',
      'history-page',
      'history-binary',
      'history-truncated',
      'history-headers',
      'execute',
      'response-cancelled',
      'response-truncated',
      'response-binary',
      'response-format',
      'request',
      'field',
      'reload',
    ]);
    if (!item.hasBody) {
      setHistoryDetail({
        item,
        loading: false,
        bodyText: '',
        slice: null,
        error: null,
      });
      if (item.errorCode !== null) {
        pushToast({
          key: 'history-detail',
          tone: 'error',
          message: {
            kind: 'api',
            error: {
              code: item.errorCode,
              message: item.errorMessage ?? '',
              retryable: false,
              fieldErrors: [],
              details: null,
            },
            showCode: true,
          },
        });
      }
      return;
    }
    setHistoryDetail({ item, loading: true, bodyText: '', slice: null, error: null });
    try {
      const slice = await desktopClient.executionReadBody({
        executionId: item.executionId,
        offset: '0',
        length: String(BODY_PAGE_MAX_BYTES),
      });
      setHistoryDetail({
        item,
        loading: false,
        bodyText: decodeBase64Text(slice.dataBase64),
        slice,
        error: null,
      });
      announceHistorySlice(item, slice);
    } catch (error) {
      const apiError = toApiError(error);
      setHistoryDetail({
        item,
        loading: false,
        bodyText: '',
        slice: null,
        error: apiError,
      });
      pushToast({
        key: 'history-detail',
        tone: 'error',
        message: { kind: 'api', key: 'historyDetailError', error: apiError, showCode: true },
      });
    }
  };

  const healthLabel =
    health.state === 'ready'
      ? t('ready')
      : health.state === 'failed'
        ? t('failed')
        : health.state === 'unavailable'
          ? t('notDesktop')
          : t('checking');

  const workspaceName = workspace
    ? workspace.workspaceName
    : workspaceLoading
      ? t('workspaceName')
      : t('workspaceUnavailable');

  const activeResponseText =
    exampleResponseView !== null
      ? exampleResponseView.response.body
      : historyDetail !== null
        ? historyDetail.bodyText
        : (execution?.preview ?? '');
  const historyBodyReady =
    historyDetail !== null &&
    !historyDetail.loading &&
    historyDetail.error === null &&
    historyDetail.item.hasBody;
  const responseHasSource =
    exampleResponseView !== null || historyDetail !== null || execution !== null;
  const canFormatResponseBody =
    responseTab === 'body' &&
    activeResponseText.length > 0 &&
    (exampleResponseView !== null
      ? isJsonContentType(
          responseContentType(
            exampleResponseView.response.headers.map((header) => ({
              ...header,
              enabled: true,
            })),
          ),
        )
      : historyDetail !== null
        ? historyBodyReady && looksLikeJsonBody(historyDetail.bodyText)
        : execution !== null &&
          isTerminalPhase(execution.phase) &&
          isJsonContentType(responseContentType(execution.headers)));
  const canPreviewResponse =
    responseTab === 'body' &&
    activeResponseText.length > 0 &&
    (exampleResponseView !== null
      ? isHtmlContentType(
          responseContentType(
            exampleResponseView.response.headers.map((header) => ({
              ...header,
              enabled: true,
            })),
          ),
        )
      : historyDetail !== null
        ? false
        : execution !== null &&
          isTerminalPhase(execution.phase) &&
          isHtmlContentType(responseContentType(execution.headers)));
  const previewActive = showPreview && canPreviewResponse && responseTab === 'body';
  const formattedResponse =
    canFormatResponseBody && responseView === 'formatted' && !previewActive
      ? formatJsonText(activeResponseText)
      : null;
  const responseViewActive: ResponseView =
    !previewActive &&
    responseView === 'formatted' &&
    formattedResponse !== null &&
    formattedResponse.ok
      ? 'formatted'
      : 'raw';
  const displayedResponseText =
    responseViewActive === 'formatted' && formattedResponse !== null && formattedResponse.ok
      ? formattedResponse.formatted
      : activeResponseText;
  const bodyLines = displayedResponseText.length === 0 ? [] : displayedResponseText.split('\n');
  const filterLower = bodyFilter.toLowerCase();
  const filterActive = bodyFilter.length > 0;
  const filteredLines = filterActive
    ? bodyLines.filter((line) => line.toLowerCase().includes(filterLower))
    : bodyLines;
  const filteredResponseText = filteredLines.join('\n');
  const filterTotalCount = bodyLines.length;
  const filterShownCount = filteredLines.length;
  const searchSourceText =
    previewActive || (filterActive && filteredLines.length === 0)
      ? ''
      : filterActive
        ? filteredResponseText
        : displayedResponseText;
  const searchMatches = findSearchMatches(searchSourceText, bodySearch);
  const searchTotal = searchMatches.length;
  const searchIndexClamped =
    searchTotal === 0 ? 0 : Math.min(Math.max(bodySearchIndex, 0), searchTotal - 1);
  const searchCurrent = searchTotal === 0 ? 0 : searchIndexClamped + 1;

  useEffect(() => {
    if (searchTotal === 0) {
      if (bodySearchIndex !== 0) setBodySearchIndex(0);
    } else if (bodySearchIndex !== searchIndexClamped) {
      setBodySearchIndex(searchIndexClamped);
    }
  }, [searchTotal, bodySearchIndex, searchIndexClamped]);

  useEffect(() => {
    if (bodySearch.length === 0 || searchSourceText.length === 0 || searchIndexClamped < 0) {
      return;
    }
    const mark = currentSearchMarkRef.current;
    if (mark !== null && typeof mark.scrollIntoView === 'function') {
      mark.scrollIntoView({ block: 'center', inline: 'nearest' });
    }
  }, [bodySearch, searchSourceText, searchIndexClamped]);

  const moveSearchSelection = (delta: number) => {
    if (searchTotal === 0) return;
    setBodySearchIndex((index) => {
      const clamped = Math.min(Math.max(index, 0), searchTotal - 1);
      return (clamped + delta + searchTotal) % searchTotal;
    });
  };

  // v1.1 (05 §12): semantic JSON highlighting only for the validated formatted view; the raw
  // view stays plain text. Memoized so unrelated re-renders do not re-tokenize the preview.
  const highlightedBody = useMemo(() => {
    if (responseViewActive !== 'formatted') return null;
    const nodes: ReactNode[] = [];
    let offset = 0;
    for (const segment of jsonSegments(displayedResponseText)) {
      if (segment.kind !== 'plain') {
        nodes.push(
          <span key={`${offset}-${segment.kind}`} className={`json-${segment.kind}`}>
            {segment.text}
          </span>,
        );
      } else {
        nodes.push(segment.text);
      }
      offset += segment.text.length;
    }
    return nodes;
  }, [displayedResponseText, responseViewActive]);

  const handleResponseViewChange = (next: ResponseView) => {
    setShowPreview(false);
    if (next === 'raw') {
      setResponseView('raw');
      dismissToastKey('response-format');
      return;
    }
    const result = formatJsonText(activeResponseText);
    if (result.ok) {
      setResponseView('formatted');
      dismissToastKey('response-format');
      return;
    }
    setResponseView('raw');
    pushToast({
      key: 'response-format',
      tone: 'error',
      message: {
        kind: 'api',
        key: 'jsonFormatInvalid',
        error: {
          code: 'INVALID_JSON',
          message: result.error,
          retryable: false,
          fieldErrors: [],
          details: null,
        },
      },
    });
  };

  const handlePreviewSelect = () => {
    if (!canPreviewResponse) return;
    setShowPreview(true);
    setResponseView('raw');
  };

  const renderSearchHighlightedText = (
    text: string,
    matches: SearchMatch[],
    currentIndex: number,
  ): ReactNode[] => {
    const segments =
      responseViewActive === 'formatted' && !filterActive
        ? jsonSegments(text).map((segment) => ({
            text: segment.text,
            className: segment.kind === 'plain' ? null : `json-${segment.kind}`,
          }))
        : [{ text, className: null }];
    const rangeNodes = (start: number, end: number, keyPrefix: string): ReactNode[] => {
      const nodes: ReactNode[] = [];
      let offset = 0;
      for (let index = 0; index < segments.length; index += 1) {
        const segment = segments[index];
        const segmentStart = offset;
        const segmentEnd = offset + segment.text.length;
        offset = segmentEnd;
        if (segmentEnd <= start || segmentStart >= end) continue;
        const from = Math.max(start, segmentStart) - segmentStart;
        const to = Math.min(end, segmentEnd) - segmentStart;
        if (to <= from) continue;
        nodes.push(
          <span key={`${keyPrefix}-${index}`} className={segment.className ?? undefined}>
            {segment.text.slice(from, to)}
          </span>,
        );
      }
      return nodes;
    };
    const nodes: ReactNode[] = [];
    let last = 0;
    for (let index = 0; index < matches.length; index += 1) {
      const match = matches[index];
      if (match.start > last) {
        nodes.push(...rangeNodes(last, match.start, `gap-${index}`));
      }
      const isCurrent = index === currentIndex;
      nodes.push(
        <mark
          key={`hit-${index}`}
          ref={isCurrent ? currentSearchMarkRef : undefined}
          className={isCurrent ? 'response-search-hit is-current' : 'response-search-hit'}
          data-search-index={index}
          data-search-current={isCurrent ? 'true' : 'false'}
        >
          {rangeNodes(match.start, match.end, `hit-${index}`)}
        </mark>,
      );
      last = match.end;
    }
    if (last < text.length) {
      nodes.push(...rangeNodes(last, text.length, 'tail'));
    }
    return nodes;
  };

  const renderResponsePre = (example = false) => (
    <pre
      className={wrapBody ? 'response-body is-wrapped' : 'response-body'}
      data-response-view={filterActive ? 'raw' : responseViewActive}
      data-wrap={wrapBody ? 'on' : 'off'}
      data-readonly-example={example ? 'true' : undefined}
      data-search-scope={filterActive ? 'filtered' : 'all'}
      data-search-current={searchCurrent}
      data-search-total={searchTotal}
    >
      {bodySearch.length > 0 && searchMatches.length > 0
        ? renderSearchHighlightedText(searchSourceText, searchMatches, searchIndexClamped)
        : filterActive
          ? filteredResponseText
          : (highlightedBody ?? displayedResponseText)}
    </pre>
  );

  const renderFilterEmpty = () => (
    <div className="response-empty">
      <strong>{t('filterEmpty')}</strong>
    </div>
  );

  const renderPreviewBody = () => (
    <div className="response-scroll response-preview-scroll">
      {exampleResponseView !== null ? renderExampleResponseNotice() : null}
      <div className="response-preview-badges">
        {exampleResponseView?.response.bodyTruncated || execution?.previewTruncated ? (
          <span className="example-response-flag">{t('exampleResponseTruncated')}</span>
        ) : null}
        {exampleResponseView?.response.bodyInvalidUtf8 || execution?.previewInvalidUtf8 ? (
          <span className="example-response-flag">{t('exampleResponseInvalidUtf8')}</span>
        ) : null}
      </div>
      <p className="example-hint">{t('responsePreviewNote')}</p>
      <iframe
        className="response-preview-frame"
        sandbox=""
        srcDoc={htmlPreviewSrcDoc(activeResponseText)}
        title={t('responsePreviewTitle')}
        data-response-preview="sandboxed"
      />
    </div>
  );

  const renderHistoryBody = () => {
    if (historyDetail === null) return null;
    if (historyDetail.loading) {
      return (
        <div className="response-empty">
          <strong>{t('responseHistoryLoading')}</strong>
        </div>
      );
    }
    if (historyDetail.error !== null) {
      return (
        <div className="response-empty">
          <strong>{t('responseBodyUnavailable')}</strong>
        </div>
      );
    }
    if (!historyDetail.item.hasBody) {
      return (
        <div className="response-empty">
          <strong>{t('responseHistoryEmpty')}</strong>
        </div>
      );
    }
    return (
      <div className="response-scroll">
        {filterActive && filteredLines.length === 0 ? renderFilterEmpty() : renderResponsePre()}
      </div>
    );
  };

  const renderExecutionBody = () => {
    if (execution === null) {
      return (
        <div className="response-empty">
          <span className="response-symbol" aria-hidden="true">
            {'{ }'}
          </span>
          <strong>{t('responseEmpty')}</strong>
          <span>{t('responseHint')}</span>
        </div>
      );
    }
    const waiting =
      execution.phase === 'starting' ||
      execution.phase === 'running' ||
      execution.phase === 'cancelling';
    return (
      <div className="response-scroll">
        {execution.preview.length > 0 ? (
          filterActive && filteredLines.length === 0 ? (
            renderFilterEmpty()
          ) : (
            renderResponsePre()
          )
        ) : waiting ? (
          <div className="response-empty">
            <strong>{t('responseWaiting')}</strong>
            <span>
              {t('received')}: {execution.receivedBytes} {t('bytes')}
            </span>
          </div>
        ) : (
          <div className="response-empty">
            <strong>
              {execution.phase === 'completed'
                ? t('responseEmptyCompleted')
                : t('responseHistoryEmpty')}
            </strong>
          </div>
        )}
      </div>
    );
  };

  const renderExampleResponseNotice = () => {
    if (exampleResponseView === null) return null;
    return (
      <div className="example-response-note" role="note">
        <span className="example-response-note-label">{t('exampleResponseReadOnly')}</span>
        {exampleResponseView.response.bodyTruncated ? (
          <span className="example-response-flag">{t('exampleResponseTruncated')}</span>
        ) : null}
        {exampleResponseView.response.bodyInvalidUtf8 ? (
          <span className="example-response-flag">{t('exampleResponseInvalidUtf8')}</span>
        ) : null}
      </div>
    );
  };

  const renderExampleResponseBody = () => {
    if (exampleResponseView === null) return null;
    return (
      <div className="response-scroll example-response-scroll">
        {renderExampleResponseNotice()}
        {activeResponseText.length > 0 ? (
          filterActive && filteredLines.length === 0 ? (
            renderFilterEmpty()
          ) : (
            renderResponsePre(true)
          )
        ) : (
          <div className="response-empty">
            <strong>{t('responseEmptyCompleted')}</strong>
          </div>
        )}
      </div>
    );
  };

  const renderExampleResponseHeaders = () => {
    if (exampleResponseView === null) return null;
    const headers = exampleResponseView.response.headers;
    return (
      <div className="response-scroll">
        {renderExampleResponseNotice()}
        {headers.length === 0 ? (
          <div className="response-empty">
            <strong>{t('responseEmpty')}</strong>
          </div>
        ) : (
          <div className="header-list">
            {headers.map((header, index) => (
              <div className="header-row" key={`${index}-${header.key}-${header.value}`}>
                <span className="header-key">{header.key}</span>
                <span className="header-value">{header.value}</span>
              </div>
            ))}
          </div>
        )}
      </div>
    );
  };

  const renderHistoryHeaders = () => {
    if (historyDetail === null) return null;
    return (
      <div className="response-scroll">
        <div className="header-summary-title">{t('historyRequestHeadersPrefix')}</div>
        {historyDetail.item.headers.length === 0 ? (
          <div className="response-empty">
            <strong>{t('noRequests')}</strong>
          </div>
        ) : (
          <div className="header-list">
            {historyDetail.item.headers.map((header, index) => (
              <div className="header-row" key={`${index}-${header.key}-${header.value}`}>
                <span className="header-key">{header.key}</span>
                <span className="header-value">{header.value}</span>
              </div>
            ))}
          </div>
        )}
      </div>
    );
  };

  const renderExecutionHeaders = () => {
    if (execution === null || execution.headers.length === 0) {
      return (
        <div className="response-empty">
          <strong>{t('responseEmpty')}</strong>
        </div>
      );
    }
    return (
      <div className="response-scroll">
        <div className="header-list">
          {execution.headers.map((header, index) => (
            <div className="header-row" key={`${index}-${header.key}-${header.value}`}>
              <span className="header-key">{header.key}</span>
              <span className="header-value">{header.value}</span>
            </div>
          ))}
        </div>
      </div>
    );
  };

  const renderThroughput = () => {
    const bytesRaw =
      exampleResponseView !== null
        ? exampleResponseView.response.bodyBytes
        : historyDetail
          ? historyDetail.item.bodySizeBytes
          : (execution?.bodySizeBytes ?? null);
    const durationRaw =
      exampleResponseView !== null
        ? exampleResponseView.response.durationMs
        : historyDetail
          ? historyDetail.item.durationMs
          : (execution?.durationMs ?? null);
    const bytes = bytesRaw === null ? null : Number(bytesRaw);
    const durationMs = durationRaw === null ? null : Number(durationRaw);
    if (
      bytes === null ||
      durationMs === null ||
      !Number.isFinite(bytes) ||
      !Number.isFinite(durationMs)
    ) {
      return (
        <div className="response-empty">
          <strong>{t('responseTpsEmpty')}</strong>
        </div>
      );
    }
    const seconds = durationMs / 1000;
    const tpsValue = durationMs > 0 ? Math.min(9999, 1000 / durationMs) : 0;
    const bytesPerSecond = seconds > 0 ? bytes / seconds : 0;
    const throughput =
      bytesPerSecond >= 1024 * 1024
        ? `${(bytesPerSecond / (1024 * 1024)).toFixed(2)} MB/s`
        : `${(bytesPerSecond / 1024).toFixed(1)} KB/s`;
    return (
      <div className="response-scroll">
        <div className="tps-panel">
          <div className="tps-metric">
            <span className="tps-label">{t('responseThroughputTps')}</span>
            <strong className="tps-value">{tpsValue.toFixed(2)}</strong>
          </div>
          <div className="tps-metric">
            <span className="tps-label">{t('responseThroughputBytes')}</span>
            <strong className="tps-value">{throughput}</strong>
          </div>
          <div className="tps-metric">
            <span className="tps-label">{t('duration')}</span>
            <strong className="tps-value">{durationMs} ms</strong>
          </div>
          <div className="tps-metric">
            <span className="tps-label">{t('size')}</span>
            <strong className="tps-value">{formatByteSize(bytesRaw ?? '0')}</strong>
          </div>
        </div>
      </div>
    );
  };

  const renderCookies = () => {
    if (exampleResponseView !== null) {
      const cookies = exampleResponseView.response.headers.filter(
        (header) => header.key.toLowerCase() === 'set-cookie',
      );
      if (cookies.length === 0) {
        return (
          <div className="response-empty">
            <strong>{t('responseCookiesEmpty')}</strong>
          </div>
        );
      }
      return (
        <div className="response-scroll">
          {renderExampleResponseNotice()}
          <div className="header-list">
            {cookies.map((cookie, index) => (
              <div className="header-row" key={`${index}-${cookie.value}`}>
                <span className="header-key">Set-Cookie</span>
                <span className="header-value">{cookie.value}</span>
              </div>
            ))}
          </div>
        </div>
      );
    }
    if (historyDetail !== null) {
      return (
        <div className="response-empty">
          <strong>{t('responseCookiesEmpty')}</strong>
          <span>{t('responseCookiesHistoryNote')}</span>
        </div>
      );
    }
    const cookies = (execution?.headers ?? []).filter(
      (header) => header.key.toLowerCase() === 'set-cookie',
    );
    if (cookies.length === 0) {
      return (
        <div className="response-empty">
          <strong>{t('responseCookiesEmpty')}</strong>
        </div>
      );
    }
    return (
      <div className="response-scroll">
        <div className="header-list">
          {cookies.map((cookie, index) => (
            <div className="header-row" key={`${index}-${cookie.value}`}>
              <span className="header-key">Set-Cookie</span>
              <span className="header-value">{cookie.value}</span>
            </div>
          ))}
        </div>
      </div>
    );
  };

  const renderResponseBodyToolbar = () => {
    if (responseTab !== 'body' || !responseHasSource) return null;
    if (
      historyDetail !== null &&
      (historyDetail.loading || historyDetail.error !== null || !historyDetail.item.hasBody)
    ) {
      return null;
    }
    const downloadReason = downloadDisabledReasonKey();
    const saveReason = saveResponseDisabledReasonKey();
    const controlsDisabled = previewActive;
    const updateSearch = (value: string) => {
      setBodySearch(value);
      setBodySearchIndex(0);
    };
    return (
      <div className="response-body-toolbar" role="toolbar" aria-label={t('responseBody')}>
        {canFormatResponseBody || canPreviewResponse ? (
          <fieldset className="response-view-toggle" aria-label={t('responseViewMode')}>
            <button
              type="button"
              className="view-toggle-button"
              aria-pressed={!previewActive && responseViewActive === 'raw'}
              onClick={() => handleResponseViewChange('raw')}
            >
              {t('responseRaw')}
            </button>
            {canFormatResponseBody ? (
              <button
                type="button"
                className="view-toggle-button"
                aria-pressed={!previewActive && responseViewActive === 'formatted'}
                onClick={() => handleResponseViewChange('formatted')}
              >
                {t('responseFormatted')}
              </button>
            ) : null}
            {canPreviewResponse || canFormatResponseBody ? (
              <button
                type="button"
                className="view-toggle-button"
                aria-pressed={previewActive}
                disabled={!canPreviewResponse}
                title={
                  canPreviewResponse ? t('responsePreviewTitle') : t('responsePreviewUnavailable')
                }
                onClick={handlePreviewSelect}
              >
                {t('responsePreview')}
              </button>
            ) : null}
          </fieldset>
        ) : (
          <span className="response-preview-unavailable" title={t('responsePreviewUnavailable')}>
            {t('responsePreviewUnavailable')}
          </span>
        )}
        <div className="response-tool-group response-search-group">
          <label className="response-tool-field">
            <span className="sr-only">{t('searchBody')}</span>
            <input
              type="text"
              aria-label={t('searchBody')}
              placeholder={t('searchPlaceholder')}
              value={bodySearch}
              disabled={controlsDisabled}
              onChange={(event) => updateSearch(event.target.value)}
            />
          </label>
          <span
            className="response-search-count"
            data-search-count={searchTotal}
            data-search-current={searchCurrent}
          >
            {searchCurrent} / {searchTotal}
          </span>
          {filterActive ? (
            <span className="response-search-scope" role="note" title={t('searchScopeFiltered')}>
              {t('searchScopeFiltered')}
            </span>
          ) : null}
          <button
            type="button"
            className="outline-button small-button response-search-prev"
            aria-label={t('searchPrev')}
            title={t('searchPrev')}
            disabled={controlsDisabled || searchTotal === 0}
            onClick={() => moveSearchSelection(-1)}
          >
            ‹
          </button>
          <button
            type="button"
            className="outline-button small-button response-search-next"
            aria-label={t('searchNext')}
            title={t('searchNext')}
            disabled={controlsDisabled || searchTotal === 0}
            onClick={() => moveSearchSelection(1)}
          >
            ›
          </button>
          <button
            type="button"
            className="outline-button small-button response-search-clear"
            aria-label={t('searchClear')}
            title={t('searchClear')}
            disabled={bodySearch === ''}
            onClick={() => updateSearch('')}
          >
            {t('searchClear')}
          </button>
        </div>
        <div className="response-tool-group response-filter-group">
          <label className="response-tool-field">
            <span className="sr-only">{t('filterBody')}</span>
            <input
              type="text"
              aria-label={t('filterBody')}
              placeholder={t('filterPlaceholder')}
              value={bodyFilter}
              disabled={controlsDisabled}
              onChange={(event) => {
                setBodyFilter(event.target.value);
                setBodySearchIndex(0);
              }}
            />
          </label>
          <span
            className="response-filter-count"
            data-filter-count={`${filterShownCount}/${filterTotalCount}`}
          >
            {t('responseFilterCountPrefix')} {filterShownCount}/{filterTotalCount}
          </span>
          <button
            type="button"
            className="outline-button small-button response-wrap-button"
            aria-pressed={wrapBody}
            aria-label={t('wrapBody')}
            title={t('wrapBodyTitle')}
            disabled={controlsDisabled}
            onClick={() => setWrapBody((value) => !value)}
          >
            {t('wrapBody')}
          </button>
        </div>
        <div className="response-tool-group response-action-group">
          <button
            type="button"
            className="outline-button small-button response-download-button"
            aria-label={t('downloadBody')}
            title={
              downloadReason !== null
                ? t(downloadReason)
                : exampleResponseView !== null
                  ? t('downloadExamplePreviewTitle')
                  : t('downloadBody')
            }
            disabled={downloadReason !== null || downloadBusy}
            onClick={() => void handleDownloadResponse()}
          >
            {t('downloadBody')}
          </button>
          <button
            type="button"
            className="outline-button small-button response-save-example-button"
            aria-label={t('saveResponse')}
            title={saveReason !== null ? t(saveReason) : t('saveResponse')}
            disabled={saveReason !== null || exampleBusy}
            onClick={handleSaveResponseAsNewExample}
          >
            {t('saveResponse')}
          </button>
        </div>
      </div>
    );
  };

  const handleSplitterPointerDown = (event: ReactPointerEvent<HTMLDivElement>) => {
    if (event.button !== 0) return;
    const container = contentRef.current;
    if (container === null) return;
    const rect = container.getBoundingClientRect();
    const splitterPx = 6;
    const rangePx = Math.max(1, rect.height - splitterPx);
    const startY = event.clientY;
    const startRatio = splitRatio;
    let latest = startRatio;
    const previousUserSelect = document.body.style.userSelect;
    const previousCursor = document.body.style.cursor;
    document.body.style.userSelect = 'none';
    document.body.style.cursor = 'row-resize';
    const onMove = (moveEvent: PointerEvent) => {
      latest = clampSplitRatio(startRatio + (moveEvent.clientY - startY) / rangePx);
      setSplitRatio(latest);
    };
    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onUp);
      document.body.style.userSelect = previousUserSelect;
      document.body.style.cursor = previousCursor;
      persistSplitRatio(latest);
    };
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onUp);
    event.preventDefault();
  };

  const handleSplitterKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    let next: number | null = null;
    if (event.key === 'ArrowUp') next = splitRatio - 0.04;
    else if (event.key === 'ArrowDown') next = splitRatio + 0.04;
    else if (event.key === 'Home') next = MIN_SPLIT_RATIO;
    else if (event.key === 'End') next = MAX_SPLIT_RATIO;
    if (next === null) return;
    event.preventDefault();
    const clamped = clampSplitRatio(next);
    setSplitRatio(clamped);
    persistSplitRatio(clamped);
  };

  const visibleTreeItems = useMemo(
    () =>
      flattenVisibleTree(workspace?.collections ?? [], workspace?.requests ?? [], collapsedTree),
    [workspace, collapsedTree],
  );

  useEffect(() => {
    if (treeMenu === null) return;
    const firstItem = document.querySelector<HTMLButtonElement>(
      '.tree-menu [role="menuitem"]:not(:disabled)',
    );
    firstItem?.focus();
  }, [treeMenu]);

  const focusTreeItem = (key: string) => {
    setPendingTreeFocusKey(key);
  };

  const firstChildKey = (item: VisibleTreeItem): string | null => {
    if (workspace === null) return null;
    const collection = workspace.collections.find((entry) => entry.id === item.collectionId);
    if (collection === undefined) return null;
    let child: CollectionNode | undefined;
    if (item.kind === 'collection') {
      child = collection.nodes[0];
    } else if (item.kind === 'folder') {
      const folder = findFolderInNodes(collection.nodes, item.id);
      child = folder?.children[0];
    }
    if (child === undefined) return null;
    return child.kind === 'folder' ? treeFolderKey(child.id) : treeRequestKey(child.requestId);
  };

  const handleTreeKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    const target = event.target as HTMLElement | null;
    if (
      target !== null &&
      (target instanceof HTMLInputElement ||
        target instanceof HTMLTextAreaElement ||
        target instanceof HTMLSelectElement ||
        target.closest('.tree-menu') !== null)
    ) {
      return;
    }
    if (visibleTreeItems.length === 0) return;
    const itemElement = target?.closest<HTMLElement>('[data-tree-key]') ?? null;
    const currentKey = itemElement?.dataset.treeKey ?? treeFocusedKey;
    let index = visibleTreeItems.findIndex((item) => item.key === currentKey);
    if (index < 0) index = 0;
    const current = visibleTreeItems[index];
    switch (event.key) {
      case 'ArrowDown':
        event.preventDefault();
        focusTreeItem(visibleTreeItems[Math.min(visibleTreeItems.length - 1, index + 1)].key);
        break;
      case 'ArrowUp':
        event.preventDefault();
        focusTreeItem(visibleTreeItems[Math.max(0, index - 1)].key);
        break;
      case 'Home':
        event.preventDefault();
        focusTreeItem(visibleTreeItems[0].key);
        break;
      case 'End':
        event.preventDefault();
        focusTreeItem(visibleTreeItems[visibleTreeItems.length - 1].key);
        break;
      case 'ArrowRight': {
        if (current.kind === 'request') break;
        event.preventDefault();
        if (collapsedTree.has(current.key)) {
          toggleTreeKey(current.key);
        }
        const childKey = firstChildKey(current);
        if (childKey !== null) focusTreeItem(childKey);
        break;
      }
      case 'ArrowLeft': {
        if (current.kind !== 'request' && !collapsedTree.has(current.key)) {
          event.preventDefault();
          toggleTreeKey(current.key);
          break;
        }
        if (current.parentKey !== null) {
          event.preventDefault();
          focusTreeItem(current.parentKey);
        }
        break;
      }
      case 'Enter': {
        event.preventDefault();
        if (current.kind === 'request') {
          navigateRequest(
            current.id,
            { collectionId: current.collectionId, folderId: current.parentFolderId },
            itemElement,
          );
        } else {
          selectTreeContext(
            {
              collectionId: current.collectionId,
              folderId: current.kind === 'folder' ? current.id : null,
            },
            itemElement,
            current.key,
          );
        }
        break;
      }
      case 'F2': {
        if (renameTarget !== null) break;
        event.preventDefault();
        let rawName = current.name;
        if (current.kind === 'request') {
          const summary = workspace?.requests.find((request) => request.id === current.id);
          rawName = summary?.name ?? '';
        }
        beginRename({
          kind: current.kind,
          id: current.id,
          collectionId: current.collectionId,
          parentFolderId: current.parentFolderId,
          name: rawName,
        });
        break;
      }
      case 'Escape':
        if (treeMenu !== null) {
          event.preventDefault();
          setTreeMenu(null);
        }
        break;
      default:
        break;
    }
  };

  const startRenameFromMenu = (menu: TreeMenuState) => {
    let rawName = menu.name;
    if (menu.kind === 'request') {
      const summary = workspace?.requests.find((request) => request.id === menu.id);
      rawName = summary?.name ?? '';
    }
    beginRename({
      kind: menu.kind,
      id: menu.id,
      collectionId: menu.collectionId,
      parentFolderId: menu.parentFolderId,
      name: rawName,
    });
  };

  const renderTreeMenu = (menu: TreeMenuState) => {
    const collection = workspace?.collections.find((item) => item.id === menu.collectionId) ?? null;
    const nodeKind = menu.kind === 'folder' ? 'folder' : 'request';
    const location =
      menu.kind === 'collection' || collection === null
        ? null
        : locateNode(collection, nodeKind, menu.id);
    const canMoveUp = location !== null && location.index > 0;
    const canMoveDown = location !== null && location.index < location.siblingCount - 1;
    const menuKey =
      menu.kind === 'collection'
        ? treeCollectionKey(menu.id)
        : menu.kind === 'folder'
          ? treeFolderKey(menu.id)
          : treeRequestKey(menu.id);
    const closeMenu = () => {
      setTreeMenu(null);
      setPendingTreeFocusKey(menuKey);
    };
    const actionItem = (key: MessageKey, action: () => void, disabled = false, danger = false) => (
      <button
        type="button"
        role="menuitem"
        className={danger ? 'tree-menu-item is-danger' : 'tree-menu-item'}
        disabled={disabled}
        onClick={(event) => {
          event.stopPropagation();
          if (disabled) return;
          action();
        }}
      >
        {t(key)}
      </button>
    );
    return (
      <div
        className="tree-menu"
        role="menu"
        aria-label={t('treeActions')}
        onClick={(event) => event.stopPropagation()}
        onKeyDown={(event) => {
          if (event.key === 'Escape') {
            event.preventDefault();
            event.stopPropagation();
            closeMenu();
          }
        }}
      >
        {menu.kind === 'collection' ? (
          <>
            {actionItem('treeRename', () => startRenameFromMenu(menu))}
            {actionItem('treeNewFolder', () => beginNewFolder(menu.collectionId, null))}
            {actionItem('treeNewRequest', () => {
              setTreeMenu(null);
              handleNewRequest({ collectionId: menu.collectionId, folderId: null });
            })}
            {actionItem('treeAuthMenu', () => {
              setTreeMenu(null);
              auth.openNodeAuth({
                kind: 'collection',
                id: menu.collectionId,
                collectionId: menu.collectionId,
                name: collection?.name ?? menu.name,
              });
            })}
            {actionItem('treeDelete', () => void handleTreeDelete(menu), false, true)}
          </>
        ) : (
          <>
            {actionItem('treeRename', () => startRenameFromMenu(menu))}
            {actionItem('treeMoveUp', () => void handleTreeMoveStep(menu, 'up'), !canMoveUp)}
            {actionItem('treeMoveDown', () => void handleTreeMoveStep(menu, 'down'), !canMoveDown)}
            {actionItem('treeMoveInto', () => beginMoveDialog(menu))}
            {menu.kind === 'folder'
              ? actionItem('treeAuthMenu', () => {
                  setTreeMenu(null);
                  auth.openNodeAuth({
                    kind: 'folder',
                    id: menu.id,
                    collectionId: menu.collectionId,
                    name: menu.name,
                  });
                })
              : null}
            {menu.kind === 'folder'
              ? actionItem('treeNewSubfolder', () => beginNewFolder(menu.collectionId, menu.id))
              : null}
            {menu.kind === 'folder'
              ? actionItem('treeNewRequest', () => {
                  setTreeMenu(null);
                  handleNewRequest({ collectionId: menu.collectionId, folderId: menu.id });
                })
              : null}
            {actionItem('treeDelete', () => void handleTreeDelete(menu), false, true)}
          </>
        )}
      </div>
    );
  };

  const renderRenameRow = (targetKey: string) => (
    <form className="tree-rename-form" onSubmit={submitRename}>
      <input
        ref={renameInputRef}
        type="text"
        className="tree-rename-input"
        aria-label={t('treeRenameInput')}
        value={renameValue}
        maxLength={128}
        onChange={(event) => setRenameValue(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Escape') {
            event.preventDefault();
            event.stopPropagation();
            cancelRename();
          }
        }}
      />
      <button
        type="submit"
        className="outline-button small-button tree-rename-save"
        disabled={treeBusy}
      >
        {t('treeConfirmAction')}
      </button>
      <button
        type="button"
        className="outline-button small-button tree-rename-cancel"
        onClick={cancelRename}
      >
        {t('treeCancel')}
      </button>
      <span className="tree-rename-anchor" data-tree-key={targetKey} hidden />
    </form>
  );

  const isRowRenaming = (kind: RenameTarget['kind'], id: string): boolean =>
    renameTarget !== null && renameTarget.kind === kind && renameTarget.id === id;

  const renderRequestNode = (
    requestId: string,
    collection: CollectionSummary,
    parentFolderId: string | null,
    level: number,
  ): ReactNode => {
    const summary = workspace?.requests.find((item) => item.id === requestId);
    const key = treeRequestKey(requestId);
    const isActive = activeRequestId === requestId;
    const isFirstVisible = visibleTreeItems[0]?.key === key;
    const label = summary !== undefined ? requestRowText(summary) : requestId;
    const title = summary !== undefined ? requestFullTitle(summary) : requestId;
    const tabIndex = treeFocusedKey === key || (treeFocusedKey === null && isFirstVisible) ? 0 : -1;
    return (
      <div
        key={key}
        role="treeitem"
        aria-level={level}
        aria-selected={isActive}
        data-tree-key={key}
        className={
          isActive ? 'tree-node tree-node-request is-active' : 'tree-node tree-node-request'
        }
        tabIndex={tabIndex}
        ref={(element) => {
          if (element !== null) treeItemRefs.current.set(key, element);
          else treeItemRefs.current.delete(key);
        }}
        onFocus={() => setTreeFocusedKey(key)}
      >
        {isRowRenaming('request', requestId) ? (
          renderRenameRow(key)
        ) : (
          <div className="tree-row request-row">
            <button
              type="button"
              className={isActive ? 'request-item selected tree-label' : 'request-item tree-label'}
              title={title}
              onClick={(event) =>
                navigateRequest(
                  requestId,
                  { collectionId: collection.id, folderId: parentFolderId },
                  event.currentTarget,
                )
              }
            >
              <span className={`method-tag method-${(summary?.method ?? 'GET').toLowerCase()}`}>
                {summary?.method ?? 'GET'}
              </span>
              <span className="item-url">{label}</span>
            </button>
            <button
              type="button"
              className="icon-button tree-more"
              aria-label={t('treeActions')}
              title={`${t('treeActions')} ${title}`}
              disabled={!desktopReady || treeBusy}
              onClick={(event) => {
                event.stopPropagation();
                const next: TreeMenuState = {
                  kind: 'request',
                  id: requestId,
                  collectionId: collection.id,
                  parentFolderId,
                  name: title,
                };
                setTreeMenu(
                  treeMenu !== null &&
                    treeMenu.kind === next.kind &&
                    treeMenu.id === next.id &&
                    treeMenu.collectionId === next.collectionId
                    ? null
                    : next,
                );
              }}
            >
              <MoreIcon className="icon-sm" />
            </button>
          </div>
        )}
        {treeMenu !== null &&
        treeMenu.kind === 'request' &&
        treeMenu.id === requestId &&
        treeMenu.collectionId === collection.id
          ? renderTreeMenu(treeMenu)
          : null}
      </div>
    );
  };

  const renderFolderNode = (
    folder: FolderNode,
    collection: CollectionSummary,
    parentFolderId: string | null,
    level: number,
  ): ReactNode => {
    const key = treeFolderKey(folder.id);
    const collapsed = collapsedTree.has(key);
    const selected =
      selectedContext !== null &&
      selectedContext.collectionId === collection.id &&
      selectedContext.folderId === folder.id;
    const isFirstVisible = visibleTreeItems[0]?.key === key;
    const tabIndex = treeFocusedKey === key || (treeFocusedKey === null && isFirstVisible) ? 0 : -1;
    return (
      <div
        key={key}
        role="treeitem"
        aria-level={level}
        aria-expanded={!collapsed}
        aria-selected={selected}
        data-tree-key={key}
        className={
          selected ? 'tree-node tree-node-folder is-context' : 'tree-node tree-node-folder'
        }
        tabIndex={tabIndex}
        ref={(element) => {
          if (element !== null) treeItemRefs.current.set(key, element);
          else treeItemRefs.current.delete(key);
        }}
        onFocus={() => setTreeFocusedKey(key)}
      >
        {isRowRenaming('folder', folder.id) ? (
          renderRenameRow(key)
        ) : (
          <div className="tree-row folder-row">
            <button
              type="button"
              className="tree-toggle"
              aria-label={`${collapsed ? t('treeExpand') : t('treeCollapse')} ${folder.name}`}
              title={`${collapsed ? t('treeExpand') : t('treeCollapse')} ${folder.name}`}
              onClick={(event) => {
                event.stopPropagation();
                setTreeMenu(null);
                toggleTreeKey(key);
              }}
            >
              <ChevronIcon className={collapsed ? 'tree-chevron' : 'tree-chevron is-open'} />
            </button>
            <button
              type="button"
              className="tree-label folder-label"
              title={folder.name}
              onClick={(event) => {
                selectTreeContext(
                  { collectionId: collection.id, folderId: folder.id },
                  event.currentTarget,
                  key,
                );
              }}
            >
              <FolderIcon className="tree-folder-icon" />
              <span className="tree-name">{folder.name}</span>
            </button>
            <button
              type="button"
              className="icon-button tree-more"
              aria-label={t('treeActions')}
              title={`${t('treeActions')} ${folder.name}`}
              disabled={!desktopReady || treeBusy}
              onClick={(event) => {
                event.stopPropagation();
                const next: TreeMenuState = {
                  kind: 'folder',
                  id: folder.id,
                  collectionId: collection.id,
                  parentFolderId,
                  name: folder.name,
                };
                setTreeMenu(
                  treeMenu !== null &&
                    treeMenu.kind === next.kind &&
                    treeMenu.id === next.id &&
                    treeMenu.collectionId === next.collectionId
                    ? null
                    : next,
                );
              }}
            >
              <MoreIcon className="icon-sm" />
            </button>
          </div>
        )}
        {treeMenu !== null &&
        treeMenu.kind === 'folder' &&
        treeMenu.id === folder.id &&
        treeMenu.collectionId === collection.id
          ? renderTreeMenu(treeMenu)
          : null}
        {!collapsed ? (
          <div className="tree-group">
            {folder.children.map((child) =>
              child.kind === 'folder'
                ? renderFolderNode(child, collection, folder.id, level + 1)
                : renderRequestNode(child.requestId, collection, folder.id, level + 1),
            )}
          </div>
        ) : null}
      </div>
    );
  };

  const renderCollectionNode = (collection: CollectionSummary): ReactNode => {
    const key = treeCollectionKey(collection.id);
    const collapsed = collapsedTree.has(key);
    const selected =
      selectedContext !== null &&
      selectedContext.collectionId === collection.id &&
      selectedContext.folderId === null;
    const isFirstVisible = visibleTreeItems[0]?.key === key;
    const tabIndex = treeFocusedKey === key || (treeFocusedKey === null && isFirstVisible) ? 0 : -1;
    return (
      <div
        key={key}
        role="treeitem"
        aria-level={1}
        aria-expanded={!collapsed}
        aria-selected={selected}
        data-tree-key={key}
        className={
          selected ? 'tree-node tree-node-collection is-context' : 'tree-node tree-node-collection'
        }
        tabIndex={tabIndex}
        ref={(element) => {
          if (element !== null) treeItemRefs.current.set(key, element);
          else treeItemRefs.current.delete(key);
        }}
        onFocus={() => setTreeFocusedKey(key)}
      >
        {isRowRenaming('collection', collection.id) ? (
          renderRenameRow(key)
        ) : (
          <div className="tree-row collection-row">
            <button
              type="button"
              className="tree-toggle"
              aria-label={`${collapsed ? t('treeExpand') : t('treeCollapse')} ${collection.name}`}
              title={`${collapsed ? t('treeExpand') : t('treeCollapse')} ${collection.name}`}
              onClick={(event) => {
                event.stopPropagation();
                setTreeMenu(null);
                toggleTreeKey(key);
              }}
            >
              <ChevronIcon className={collapsed ? 'tree-chevron' : 'tree-chevron is-open'} />
            </button>
            <button
              type="button"
              className="tree-label tree-collection-label"
              title={collection.name}
              onClick={(event) => {
                selectTreeContext(
                  { collectionId: collection.id, folderId: null },
                  event.currentTarget,
                  key,
                );
              }}
            >
              <span className="tree-name">{collection.name}</span>
            </button>
            <button
              type="button"
              className="icon-button tree-more"
              aria-label={t('treeActions')}
              title={`${t('treeActions')} ${collection.name}`}
              disabled={!desktopReady || treeBusy}
              onClick={(event) => {
                event.stopPropagation();
                const next: TreeMenuState = {
                  kind: 'collection',
                  id: collection.id,
                  collectionId: collection.id,
                  parentFolderId: null,
                  name: collection.name,
                };
                setTreeMenu(
                  treeMenu !== null &&
                    treeMenu.kind === next.kind &&
                    treeMenu.id === next.id &&
                    treeMenu.collectionId === next.collectionId
                    ? null
                    : next,
                );
              }}
            >
              <MoreIcon className="icon-sm" />
            </button>
          </div>
        )}
        {treeMenu !== null && treeMenu.kind === 'collection' && treeMenu.id === collection.id
          ? renderTreeMenu(treeMenu)
          : null}
        {!collapsed ? (
          <div className="tree-group">
            {collection.nodes.map((node) =>
              node.kind === 'folder'
                ? renderFolderNode(node, collection, null, 2)
                : renderRequestNode(node.requestId, collection, null, 2),
            )}
          </div>
        ) : null}
      </div>
    );
  };

  const moveDialogOptions = (dialog: Extract<TreeDialogState, { kind: 'move' }>) => {
    const options: { id: string; label: string }[] = [{ id: '', label: t('treeMoveRoot') }];
    if (workspace === null) return options;
    const collection = workspace.collections.find((item) => item.id === dialog.collectionId);
    if (collection === undefined) return options;
    const excluded = new Set<string>();
    if (dialog.nodeKind === 'folder') {
      const folder = findFolderInNodes(collection.nodes, dialog.nodeId);
      if (folder !== null) {
        excluded.add(folder.id);
        collectDescendantFolderIds(folder, excluded);
      }
    }
    const all: { id: string; label: string }[] = [];
    collectFolderPaths(collection.nodes, '', all);
    for (const option of all) {
      if (!excluded.has(option.id)) options.push(option);
    }
    return options;
  };

  const tabTitle = draft.url.trim().length > 0 ? draft.url.trim() : t('requestTab');
  const activeExamples =
    exampleList !== null && exampleList.requestId === activeRequestId ? exampleList.examples : [];
  const exampleCount =
    exampleList !== null && exampleList.requestId === activeRequestId
      ? exampleList.examples.length
      : null;
  const canSaveResponseNow = !requestSaveResponseDisabled();

  const summary = exampleResponseView
    ? {
        phaseClass: 'completed',
        tone: toneForHttpStatus(exampleResponseView.response.status),
        label: t('exampleResponseLabel'),
        httpStatus: exampleResponseView.response.status,
        durationMs: exampleResponseView.response.durationMs,
        bodySizeBytes: exampleResponseView.response.bodyBytes,
        receivedBytes: null as string | null,
      }
    : historyDetail
      ? {
          phaseClass: historyDetail.item.status,
          tone: chipToneForHistory(historyDetail.item.status, historyDetail.item.httpStatus),
          label: historyStatusLabel(historyDetail.item.status, historyDetail.item.errorCode),
          httpStatus: historyDetail.item.httpStatus,
          durationMs: historyDetail.item.durationMs,
          bodySizeBytes: historyDetail.item.bodySizeBytes,
          receivedBytes: null as string | null,
        }
      : execution
        ? {
            phaseClass: execution.phase === 'starting' ? 'running' : execution.phase,
            tone: chipToneForState(execution),
            label:
              execution.phase === 'failed' && execution.error?.code === 'TLS_ERROR'
                ? t('tlsFailedShort')
                : phaseLabel(execution.phase),
            httpStatus: execution.httpStatus,
            durationMs: execution.durationMs,
            bodySizeBytes: execution.bodySizeBytes,
            receivedBytes:
              execution.phase === 'starting' ||
              execution.phase === 'running' ||
              execution.phase === 'cancelling'
                ? execution.receivedBytes
                : null,
          }
        : null;

  return (
    <div className="app apix-app" data-theme={theme}>
      <header className="topbar">
        <div className="brand">
          <svg
            className="brand-mark"
            width="22"
            height="22"
            viewBox="0 0 24 24"
            fill="none"
            xmlns="http://www.w3.org/2000/svg"
            aria-hidden="true"
          >
            <path
              d="M3.5 3.5L14.5 12L3.5 20.5L7.2 12L3.5 3.5Z"
              fill="var(--text-primary, #F4F4F5)"
            />
            <path
              d="M20.5 4.5L11.8 12.8L13.5 14.8L20.5 19.5L16.8 12L20.5 4.5Z"
              fill="var(--text-primary, #F4F4F5)"
              opacity="0.45"
            />
          </svg>
          <span>{t('appName')}</span>
        </div>
        <div className="topbar-workspace">
          <span className="topbar-label">{t('workspace')}</span>
          <strong>{workspaceName}</strong>
          <span className="local-pill">{t('local')}</span>
        </div>
        <div className="environment-area">
          <div className="environment-bar">
            <label className="select-control environment-control">
              <span>{t('environment')}</span>
              <select
                aria-label={t('environment')}
                value={environmentList.activeEnvironmentId ?? ''}
                disabled={
                  !desktopReady ||
                  environmentSwitching ||
                  environmentSaving ||
                  environmentList.environments.length === 0
                }
                onChange={(event) => void handleEnvironmentSetActive(event.target.value)}
              >
                {environmentList.activeEnvironmentId === null ? (
                  <option value="">{t('environmentNone')}</option>
                ) : null}
                {environmentList.environments.map((env) => (
                  <option key={env.id} value={env.id}>
                    {env.name}
                  </option>
                ))}
              </select>
            </label>
            {environmentList.environments.length === 0 ? (
              <button
                type="button"
                className="outline-button small-button environment-toggle-button"
                disabled={!desktopReady}
                aria-expanded={environmentPanelOpen}
                aria-controls="environment-panel"
                onClick={(event) => handleEnvironmentToggle(true, event.currentTarget)}
              >
                {t('environmentNew')}
              </button>
            ) : (
              <button
                type="button"
                className={
                  environmentDirty
                    ? 'outline-button small-button environment-toggle-button is-dirty'
                    : 'outline-button small-button environment-toggle-button'
                }
                disabled={!desktopReady}
                aria-expanded={environmentPanelOpen}
                aria-controls="environment-panel"
                onClick={(event) => handleEnvironmentToggle(false, event.currentTarget)}
              >
                {t('environmentManage')}
              </button>
            )}
          </div>
          {environmentPanelOpen ? (
            <div
              id="environment-panel"
              className="environment-panel"
              role="dialog"
              aria-label={t('environmentPanelTitle')}
              onKeyDown={handleEnvironmentPanelKeyDown}
            >
              <div className="environment-panel-header">
                <strong>{t('environmentPanelTitle')}</strong>
                <button
                  type="button"
                  className="icon-button environment-panel-close"
                  aria-label={t('environmentPanelClose')}
                  title={t('environmentPanelClose')}
                  onClick={() => setEnvironmentPanelOpen(false)}
                >
                  <CloseIcon className="icon-md" />
                </button>
              </div>
              <form
                className="environment-create"
                onSubmit={(event) => {
                  event.preventDefault();
                  void handleCreateEnvironment();
                }}
              >
                <input
                  ref={envCreateInputRef}
                  type="text"
                  aria-label={t('environmentCreateName')}
                  placeholder={t('environmentCreatePlaceholder')}
                  value={newEnvironmentName}
                  disabled={!desktopReady || environmentSwitching || environmentDirty}
                  onChange={(event) => setNewEnvironmentName(event.target.value)}
                />
                <button
                  type="submit"
                  className="outline-button small-button environment-create-button"
                  disabled={
                    !desktopReady ||
                    environmentSwitching ||
                    environmentDirty ||
                    newEnvironmentName.trim() === ''
                  }
                >
                  {t('environmentCreateAction')}
                </button>
              </form>
              {environmentDraft === null || environmentList.environments.length === 0 ? (
                <div className="environment-empty">
                  <strong>{t('environmentEmptyTitle')}</strong>
                  <p>{t('environmentEmptyHint')}</p>
                </div>
              ) : (
                <div className="environment-editor">
                  <div className="environment-name-row">
                    <label className="environment-field">
                      <span>{t('environmentName')}</span>
                      <input
                        type="text"
                        aria-label={t('environmentName')}
                        value={environmentDraft.name}
                        disabled={environmentSaving}
                        onChange={(event) => {
                          const name = event.target.value;
                          updateEnvironmentDraft((current) => ({ ...current, name }));
                        }}
                      />
                    </label>
                    <span
                      className={
                        environmentDirty
                          ? 'dirty-badge is-dirty environment-dirty-badge'
                          : 'dirty-badge environment-dirty-badge'
                      }
                    >
                      {environmentDirty ? t('environmentDirty') : t('environmentSaved')}
                    </span>
                  </div>
                  <div className="environment-actions">
                    <button
                      type="button"
                      className="outline-button small-button environment-save-button"
                      disabled={!desktopReady || !environmentDirty || environmentSaving}
                      onClick={() => void handleEnvironmentSave()}
                    >
                      {environmentSaving ? t('saving') : t('environmentSave')}
                    </button>
                    <button
                      type="button"
                      className="outline-button small-button environment-revert-button"
                      disabled={!environmentDirty || environmentSaving}
                      onClick={handleEnvironmentRevert}
                    >
                      {t('environmentRevert')}
                    </button>
                    <button
                      type="button"
                      className="outline-button small-button toast-danger-action environment-delete-button"
                      ref={envDeleteButtonRef}
                      disabled={!desktopReady || environmentSaving || environmentSwitching}
                      onClick={handleEnvironmentDeleteRequest}
                    >
                      {t('environmentDelete')}
                    </button>
                  </div>
                  {environmentDirty ? (
                    <p className="environment-hint">{t('environmentDirtyHint')}</p>
                  ) : null}
                  <div className="environment-variables">
                    <div className="environment-variables-heading">
                      <span>{t('environmentVariables')}</span>
                      <span className="environment-variable-hint">
                        {t('environmentVariableHint')}
                      </span>
                    </div>
                    <div className="environment-kv">
                      <EnvironmentVariableEditor
                        rows={environmentDraft.variables}
                        onChange={(rows) =>
                          updateEnvironmentDraft((current) => ({ ...current, variables: rows }))
                        }
                        secretConfigured={secretConfiguredByKey}
                        secretInputs={environmentSecretInputs}
                        onSecretInputChange={updateEnvironmentSecretInput}
                        onSecretSave={(key) => void handleEnvironmentSecretSave(key)}
                        onSecretClear={(key) => void handleEnvironmentSecretClear(key)}
                        disabled={!desktopReady || environmentSaving}
                        secretActionsDisabled={
                          !desktopReady ||
                          environmentDirty ||
                          environmentSaving ||
                          environmentSwitching ||
                          environmentSecretBusy
                        }
                        nameLabel={t('variableName')}
                        valueLabel={t('variableValue')}
                        addLabel={t('addVariable')}
                        removeLabel={t('removeRow')}
                        enabledLabel={t('enabled')}
                        typeLabel={t('environmentVariableType')}
                        kindPlainLabel={t('environmentVariableKindPlain')}
                        kindSecretLabel={t('environmentVariableKindSecret')}
                        secretInputLabel={t('environmentSecretInput')}
                        secretPlaceholder={t('environmentSecretPlaceholder')}
                        secretSaveLabel={t('environmentSecretSave')}
                        secretClearLabel={t('environmentSecretClear')}
                        secretConfiguredLabel={t('environmentSecretConfigured')}
                        secretNotConfiguredLabel={t('environmentSecretNotConfigured')}
                      />
                    </div>
                    {environmentDraft.variables.some(
                      (variable) => variable.valueKind === 'secret',
                    ) && environmentDirty ? (
                      <p className="environment-hint">{t('environmentSecretSaveFirst')}</p>
                    ) : null}
                    <p className="environment-hint">{t('environmentSecretHint')}</p>
                  </div>
                </div>
              )}
            </div>
          ) : null}
        </div>
        <VariablesArea
          t={t}
          desktopReady={desktopReady}
          controller={variables}
          environment={activeSavedEnvironment}
          requestVariables={draft.variables}
          onRequestVariablesChange={handleRequestVariablesChange}
        />
        <NetworkArea t={t} desktopReady={desktopReady} controller={network} />
        <ImportExportArea t={t} desktopReady={desktopReady} controller={importExport} />
        <div className="preferences">
          <label className="select-control">
            <span>{t('theme')}</span>
            <select
              aria-label={t('theme')}
              value={theme}
              onChange={(event) => setTheme(event.target.value as Theme)}
            >
              <option value="dark">{t('themeDark')}</option>
              <option value="light">{t('themeLight')}</option>
              <option value="system">{t('themeSystem')}</option>
            </select>
          </label>
          <label className="select-control">
            <span>{t('language')}</span>
            <select
              aria-label={t('language')}
              value={language}
              onChange={(event) => setLanguage(event.target.value as Language)}
            >
              <option value="zh">中文</option>
              <option value="en">English</option>
            </select>
          </label>
        </div>
      </header>

      <div className="workbench">
        <nav className="rail" aria-label={t('modules')}>
          <button
            type="button"
            className={activeModule === 'request' ? 'rail-item is-current' : 'rail-item'}
            aria-label={t('railRequests')}
            aria-current={activeModule === 'request' ? 'page' : undefined}
            title={t('railRequests')}
            onClick={() => setActiveModule('request')}
            onKeyDown={(event) => {
              if (event.key === 'Enter' || event.key === ' ') {
                event.preventDefault();
                setActiveModule('request');
              }
            }}
          >
            <RequestsIcon className="icon-lg" />
          </button>
          <button
            type="button"
            className={activeModule === 'history' ? 'rail-item is-current' : 'rail-item'}
            aria-label={t('history')}
            aria-current={activeModule === 'history' ? 'page' : undefined}
            title={t('history')}
            onClick={() => setActiveModule('history')}
            onKeyDown={(event) => {
              if (event.key === 'Enter' || event.key === ' ') {
                event.preventDefault();
                setActiveModule('history');
              }
            }}
          >
            <HistoryIcon className="icon-lg" />
          </button>
        </nav>
        <aside
          className="sidebar"
          aria-label={t(activeModule === 'request' ? 'collections' : 'history')}
        >
          {activeModule === 'request' ? (
            <div className="sidebar-section collections-section">
              <div className="sidebar-heading tree-heading">
                <span>{t('collections')}</span>
                <span className="heading-actions">
                  <span className="heading-count">{workspace?.requests.length ?? 0}</span>
                  <button
                    type="button"
                    className="icon-button tree-heading-button"
                    aria-label={t('treeNewCollection')}
                    title={t('treeNewCollection')}
                    disabled={!desktopReady || treeBusy}
                    onClick={beginNewCollection}
                  >
                    <PlusIcon className="icon-sm" />
                  </button>
                  <button
                    type="button"
                    className="icon-button tree-heading-button"
                    aria-label={t('treeNewFolder')}
                    title={t('treeNewFolder')}
                    disabled={!desktopReady || treeBusy || workspace === null}
                    onClick={() => {
                      if (workspace === null) return;
                      const context = selectedContext;
                      if (
                        context !== null &&
                        workspace.collections.some((item) => item.id === context.collectionId)
                      ) {
                        beginNewFolder(context.collectionId, context.folderId);
                      } else if (workspace.collections.length > 0) {
                        beginNewFolder(workspace.collections[0].id, null);
                      }
                    }}
                  >
                    <FolderIcon className="icon-sm" />
                  </button>
                  <button
                    type="button"
                    className="icon-button tree-heading-button"
                    aria-label={t('treeRefresh')}
                    title={t('treeRefresh')}
                    disabled={!desktopReady || treeBusy}
                    onClick={(event) => void handleTreeRefresh(event.currentTarget)}
                  >
                    <RefreshIcon className="icon-sm" />
                  </button>
                  <button
                    type="button"
                    className="outline-button small-button new-request-button"
                    disabled={!desktopReady}
                    onClick={() => handleNewRequest()}
                  >
                    {t('newRequest')}
                  </button>
                </span>
              </div>
              <div className="sidebar-list tree-list">
                {workspaceLoading && workspace === null ? (
                  <div className="sidebar-note">{t('loading')}</div>
                ) : null}
                {workspace !== null ? (
                  <div
                    role="tree"
                    aria-label={t('collections')}
                    className="collection-tree"
                    onKeyDown={handleTreeKeyDown}
                  >
                    {workspace.collections.map((collection) => renderCollectionNode(collection))}
                  </div>
                ) : null}
                {workspace !== null && workspace.requests.length === 0 ? (
                  <div className="sidebar-note">{t('noRequests')}</div>
                ) : null}
              </div>
            </div>
          ) : (
            <div className="sidebar-section history-section">
              <div className="sidebar-heading">
                <span>{t('history')}</span>
                <button
                  type="button"
                  className="icon-button refresh-history-button"
                  aria-label={t('refreshHistory')}
                  title={t('refreshHistory')}
                  disabled={!desktopReady || historyLoading}
                  onClick={() => void handleRefreshHistory()}
                >
                  <RefreshIcon className="icon-md" />
                </button>
              </div>
              <div className="sidebar-list history-list">
                {history.length === 0 && !historyLoading ? (
                  <div className="sidebar-note">{t('noHistory')}</div>
                ) : null}
                {history.map((item) => (
                  <button
                    type="button"
                    key={item.executionId}
                    className={
                      historyDetail?.item.executionId === item.executionId
                        ? 'history-item selected'
                        : 'history-item'
                    }
                    onClick={() => void openHistoryItem(item)}
                  >
                    <span className="history-top">
                      <span
                        className={`status-chip tone-${chipToneForHistory(item.status, item.httpStatus)} status-${item.status}`}
                      >
                        {historyStatusLabel(item.status, item.errorCode)}
                      </span>
                      <span className="history-meta">
                        {item.httpStatus !== null ? `HTTP ${item.httpStatus} · ` : ''}
                        {item.durationMs}ms · {item.bodySizeBytes} {t('bytes')}
                      </span>
                    </span>
                    <span className="history-url">
                      {item.method} {item.url}
                    </span>
                  </button>
                ))}
                {historyLoading && history.length > 0 ? (
                  <div className="sidebar-note">{t('loading')}</div>
                ) : null}
                {historyCursor !== null ? (
                  <button
                    type="button"
                    className="outline-button small-button load-more-button"
                    disabled={historyLoading}
                    onClick={() => void loadHistory(historyCursor, true)}
                  >
                    {t('loadMore')}
                  </button>
                ) : null}
              </div>
            </div>
          )}
          <div className="sidebar-footnote">
            YAML · formatVersion {workspace?.formatVersion ?? WORKSPACE_FORMAT_VERSION}
          </div>
        </aside>

        <main
          className="content"
          ref={contentRef}
          style={{ '--request-split': `${splitRatio * 100}%` } as CSSProperties}
        >
          <div className="tab-strip" role="tablist" aria-label={t('requestTitle')}>
            <div className="request-tab-group is-active">
              <div
                role="tab"
                aria-selected="true"
                tabIndex={0}
                className="request-tab is-active"
                title={tabTitle}
              >
                <span className={`method-tag method-${draft.method.toLowerCase()}`}>
                  {draft.method}
                </span>
                <span className="tab-url">{tabTitle}</span>
                {dirty ? <span className="tab-dot is-dirty" aria-hidden="true" /> : null}
              </div>
              <button
                type="button"
                className="tab-close"
                aria-label={t('closeTab')}
                title={t('closeTab')}
                onClick={() => handleNewRequest()}
              >
                <CloseIcon className="icon-sm" />
              </button>
            </div>
            <button
              type="button"
              className="tab-new-button"
              aria-label={t('newTab')}
              title={t('newTab')}
              disabled={!desktopReady}
              onClick={() => handleNewRequest()}
            >
              +
            </button>
            <RequestAuthControl
              t={t}
              desktopReady={desktopReady}
              draft={draft}
              configs={auth.configs}
              panelOpen={auth.panelOpen}
              manageButtonRef={auth.manageButtonRef}
              onTogglePanel={(trigger) => authRef.current?.togglePanel(trigger)}
              onChange={(patch) => updateDraft((current) => ({ ...current, ...patch }))}
            />
          </div>
          {auth.panelOpen ? (
            <AuthPanel t={t} desktopReady={desktopReady} controller={auth} />
          ) : null}
          {examplePanelOpen ? (
            <div
              id="example-panel"
              ref={examplePanelRef}
              className="example-panel"
              role="dialog"
              aria-label={t('examplesPanelTitle')}
              onKeyDown={handleExamplePanelKeyDown}
            >
              <div className="example-panel-header">
                <strong>{t('examplesPanelTitle')}</strong>
                <div className="example-panel-header-actions">
                  <button
                    type="button"
                    className="outline-button small-button example-create-button"
                    disabled={!desktopReady || activeRequestId === null || exampleBusy}
                    aria-label={t('exampleCreate')}
                    title={activeRequestId === null ? t('examplesNeedSave') : t('exampleCreate')}
                    onClick={beginCreateExample}
                  >
                    {t('exampleCreate')}
                  </button>
                  <button
                    ref={examplePanelCloseRef}
                    type="button"
                    className="icon-button example-panel-close"
                    aria-label={t('examplesPanelClose')}
                    title={t('examplesPanelClose')}
                    onClick={closeExamplePanel}
                  >
                    <CloseIcon className="icon-md" />
                  </button>
                </div>
              </div>
              {activeRequestId === null ? (
                <div className="example-empty">
                  <strong>{t('examplesNeedSave')}</strong>
                </div>
              ) : (
                <>
                  <p className="example-hint">{t('exampleResponseWritesYaml')}</p>
                  {exampleLoading ? (
                    <div className="example-empty">{t('examplesLoading')}</div>
                  ) : null}
                  {!exampleLoading && activeExamples.length === 0 ? (
                    <div className="example-empty">
                      <strong>{t('examplesEmptyTitle')}</strong>
                      <p>{t('examplesEmptyHint')}</p>
                    </div>
                  ) : null}
                  {!exampleLoading && activeExamples.length > 0 ? (
                    <div className="example-list">
                      {activeExamples.map((example) => {
                        const cached = exampleDetails[example.id];
                        const detail = cached?.revision === example.revision ? cached : undefined;
                        const method = detail?.request.method ?? draft.method;
                        const url = detail?.request.url ?? draft.url;
                        const summaryTitle = `${method} ${url}`;
                        return (
                          <div
                            className="example-item"
                            key={example.id}
                            data-example-id={example.id}
                            ref={(element) => {
                              if (element !== null) {
                                exampleRowRefs.current.set(example.id, element);
                              } else {
                                exampleRowRefs.current.delete(example.id);
                              }
                            }}
                          >
                            <div className="example-item-top">
                              <span className="example-item-name" title={example.name}>
                                {example.name}
                              </span>
                              {example.responseStatus !== null ? (
                                <span
                                  className={`status-chip example-status-chip tone-${toneForHttpStatus(example.responseStatus)}`}
                                >
                                  {example.responseStatus}
                                </span>
                              ) : (
                                <span className="example-no-response">
                                  {t('exampleNoResponse')}
                                </span>
                              )}
                            </div>
                            <span className="example-item-summary" title={summaryTitle}>
                              {summaryTitle}
                            </span>
                            <div className="example-item-actions">
                              <button
                                type="button"
                                className="outline-button small-button example-load-button"
                                disabled={exampleBusy}
                                aria-label={`${t('exampleLoad')} ${example.name}`}
                                title={`${t('exampleLoad')} ${example.name}`}
                                onClick={(event) => handleLoadExampleClick(event, example)}
                              >
                                {t('exampleLoad')}
                              </button>
                              <button
                                type="button"
                                className="outline-button small-button example-rename-button"
                                disabled={exampleBusy}
                                aria-label={`${t('exampleRename')} ${example.name}`}
                                title={`${t('exampleRename')} ${example.name}`}
                                onClick={(event) => beginRenameExample(event, example)}
                              >
                                {t('exampleRename')}
                              </button>
                              <button
                                type="button"
                                className="outline-button small-button example-copy-button"
                                disabled={exampleBusy}
                                aria-label={`${t('exampleCopy')} ${example.name}`}
                                title={`${t('exampleCopy')} ${example.name}`}
                                onClick={(event) => void handleCopyExample(event, example)}
                              >
                                {t('exampleCopy')}
                              </button>
                              <button
                                type="button"
                                className="outline-button small-button example-save-response-button"
                                disabled={exampleBusy || !canSaveResponseNow}
                                aria-label={`${t('exampleSaveResponse')} ${example.name}`}
                                title={
                                  canSaveResponseNow
                                    ? `${t('exampleSaveResponse')} ${example.name} — ${t('exampleResponseWritesYaml')}`
                                    : `${t('exampleSaveResponse')} ${example.name} — ${t('exampleResponseNeedsCompleted')}`
                                }
                                onClick={(event) => handleSaveResponseClick(event, example)}
                              >
                                {t('exampleSaveResponse')}
                              </button>
                              <button
                                type="button"
                                className="outline-button small-button toast-danger-action example-delete-button"
                                disabled={exampleBusy}
                                aria-label={`${t('exampleDelete')} ${example.name}`}
                                title={`${t('exampleDelete')} ${example.name}`}
                                onClick={(event) => handleDeleteExampleClick(event, example)}
                              >
                                {t('exampleDelete')}
                              </button>
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  ) : null}
                  {!canSaveResponseNow ? (
                    <p className="example-hint example-response-reason">
                      {t('exampleResponseNeedsCompleted')}
                    </p>
                  ) : (
                    <div className="example-response-flags">
                      {execution?.previewTruncated ? (
                        <span className="example-response-flag">
                          {t('exampleResponseTruncated')}
                        </span>
                      ) : null}
                      {execution?.previewInvalidUtf8 ? (
                        <span className="example-response-flag">
                          {t('exampleResponseInvalidUtf8')}
                        </span>
                      ) : null}
                    </div>
                  )}
                </>
              )}
            </div>
          ) : null}
          <div
            className={
              editorTab === 'body' &&
              (draft.bodyKind === 'formUrlEncoded' ||
                draft.bodyKind === 'formData' ||
                draft.bodyKind === 'graphql')
                ? 'request-pane request-pane-form'
                : 'request-pane'
            }
          >
            <RequestAuthStatus
              t={t}
              draft={draft}
              configs={auth.configs}
              workspace={workspace}
              activeCollectionId={activeCollectionId}
              pendingPlacement={pendingPlacement}
            />
            <div className="request-bar">
              <div className="omnibar">
                <label className="field-method">
                  <span className="sr-only">{t('method')}</span>
                  <select
                    className={`method-select method-${draft.method.toLowerCase()}`}
                    aria-label={t('method')}
                    value={draft.method}
                    disabled={!desktopReady}
                    onChange={(event) =>
                      updateDraft((current) => ({ ...current, method: event.target.value }))
                    }
                  >
                    <option value="GET">GET</option>
                    <option value="POST">POST</option>
                    <option value="PUT">PUT</option>
                    <option value="DELETE">DELETE</option>
                    <option value="PATCH">PATCH</option>
                    <option value="HEAD">HEAD</option>
                    <option value="OPTIONS">OPTIONS</option>
                  </select>
                </label>
                <span className="omnibar-divider" aria-hidden="true" />
                <label className="field-url">
                  <span className="sr-only">{t('url')}</span>
                  <input
                    type="text"
                    data-field="url"
                    aria-label={t('url')}
                    value={draft.url}
                    disabled={!desktopReady}
                    placeholder={t('urlPlaceholder')}
                    onChange={(event) =>
                      updateDraft((current) => ({ ...current, url: event.target.value }))
                    }
                  />
                </label>
              </div>
              <span className={dirty ? 'dirty-badge is-dirty' : 'dirty-badge'}>
                {dirty ? <span className="dirty-dot" aria-hidden="true" /> : null}
                {dirty ? t('dirty') : t('saved')}
              </span>
              <button
                type="button"
                className="ghost-button save-button"
                aria-label={t('save')}
                disabled={!desktopReady || !dirty || saving}
                onClick={() => void handleSave()}
              >
                <SaveIcon className="icon-md" />
                <span>{saving ? t('saving') : t('save')}</span>
              </button>
              <button
                type="button"
                ref={examplePanelButtonRef}
                className="outline-button small-button example-toggle-button"
                disabled={!desktopReady || activeRequestId === null}
                aria-expanded={examplePanelOpen}
                aria-controls="example-panel"
                aria-label={t('examples')}
                title={activeRequestId === null ? t('examplesNeedSave') : t('examples')}
                onClick={(event) => toggleExamplePanel(event.currentTarget)}
              >
                {t('examples')}
                {exampleCount !== null ? ` (${exampleCount})` : ''}
              </button>
              {executionRunning ? (
                <button
                  type="button"
                  className="send-button cancel-button"
                  disabled={
                    execution?.phase === 'cancelling' ||
                    execution?.cancelRequested === true ||
                    execution?.cancelInFlight === true
                  }
                  onClick={handleCancel}
                >
                  {execution?.phase === 'cancelling' ? t('cancelling') : t('cancel')}
                </button>
              ) : (
                <button
                  type="button"
                  className="send-button"
                  disabled={!desktopReady || workspaceLoading || !canAcceptNewExecution(execution)}
                  onClick={() => void handleExecute()}
                >
                  {t('send')}
                </button>
              )}
            </div>
            <div className="subtabs-row">
              <div className="subtabs" role="tablist" aria-label={t('requestTitle')}>
                {(['params', 'headers', 'body', 'network'] as const).map((tab) => (
                  <button
                    type="button"
                    key={tab}
                    role="tab"
                    aria-selected={editorTab === tab}
                    className={editorTab === tab ? 'subtab subtab-active' : 'subtab'}
                    onClick={() => setEditorTab(tab)}
                  >
                    {tab === 'params'
                      ? t('params')
                      : tab === 'headers'
                        ? t('headers')
                        : tab === 'body'
                          ? t('body')
                          : t('networkTab')}
                  </button>
                ))}
              </div>
              <label className="timeout-control">
                <span>{t('timeout')}</span>
                <input
                  type="text"
                  inputMode="numeric"
                  className="timeout-input"
                  aria-label={t('timeout')}
                  value={draft.timeoutMs}
                  disabled={!desktopReady}
                  onChange={(event) =>
                    updateDraft((current) => ({
                      ...current,
                      timeoutMs: normalizeTimeoutInput(event.target.value),
                    }))
                  }
                />
              </label>
            </div>
            <div className="editor-area">
              {editorTab === 'network' ? (
                <NetworkRequestTab
                  t={t}
                  network={draft.network}
                  globalSettings={network.loaded ? network.savedSettings : null}
                  disabled={!desktopReady}
                  onChange={handleRequestNetworkChange}
                />
              ) : null}
              {editorTab === 'params' ? (
                <div className="params-editor">
                  <div className="editor-section">
                    <div className="editor-section-heading">{t('queryParamsSection')}</div>
                    <KeyValueEditor
                      rows={draft.query}
                      onChange={(rows) => updateDraft((current) => ({ ...current, query: rows }))}
                      kind="query"
                      nameLabel={t('paramName')}
                      valueLabel={t('paramValue')}
                      addLabel={t('addParam')}
                      removeLabel={t('removeRow')}
                      enabledLabel={t('enabled')}
                    />
                  </div>
                  <div className="editor-section">
                    <div className="editor-section-heading path-params-heading">
                      <span>{t('pathParamsSection')}</span>
                      {detected.length > 0 ? (
                        <span className="detected-path-params" title={detected.join(', ')}>
                          {t('detectedPathParams')}: {detected.join(', ')}
                        </span>
                      ) : null}
                      {missing.length > 0 ? (
                        <>
                          <span className="path-param-missing-hint">
                            {t('pathParamMissingHint')}: {missing.join(', ')}
                          </span>
                          <button
                            type="button"
                            className="outline-button small-button add-missing-path-params"
                            onClick={addMissingPathParams}
                          >
                            {t('addMissingPathParams')}
                          </button>
                        </>
                      ) : null}
                    </div>
                    <KeyValueEditor
                      rows={draft.pathParams}
                      onChange={handlePathParamRowsChange}
                      kind="pathParams"
                      nameLabel={t('pathParamName')}
                      valueLabel={t('pathParamValue')}
                      addLabel={t('addPathParam')}
                      removeLabel={t('removeRow')}
                      enabledLabel={t('enabled')}
                    />
                  </div>
                </div>
              ) : null}
              {editorTab === 'headers' ? (
                <div className="headers-editor">
                  <div className="editor-section-heading headers-heading-row">
                    <span>{t('headers')}</span>
                    <button
                      type="button"
                      ref={bulkHeadersTriggerRef}
                      className="outline-button small-button bulk-headers-button"
                      aria-label={t('bulkHeadersEdit')}
                      title={t('bulkHeadersEdit')}
                      disabled={!desktopReady}
                      onClick={openBulkHeaders}
                    >
                      {t('bulkHeadersEdit')}
                    </button>
                  </div>
                  <KeyValueEditor
                    rows={draft.headers}
                    onChange={(rows) => updateDraft((current) => ({ ...current, headers: rows }))}
                    kind="headers"
                    nameLabel={t('headerName')}
                    valueLabel={t('headerValue')}
                    addLabel={t('addHeader')}
                    removeLabel={t('removeRow')}
                    enabledLabel={t('enabled')}
                  />
                </div>
              ) : null}
              {editorTab === 'body' ? (
                <div className="body-editor">
                  <label className="body-kind-control">
                    <span>{t('bodyType')}</span>
                    <select
                      aria-label={t('bodyType')}
                      value={draft.bodyKind}
                      disabled={!desktopReady}
                      onChange={(event) =>
                        handleBodyKindChange(event.target.value as RequestDraft['bodyKind'])
                      }
                    >
                      <option value="none">{t('bodyNone')}</option>
                      <option value="json">{t('bodyJson')}</option>
                      <option value="raw">{t('bodyRaw')}</option>
                      <option value="xml">{t('bodyXml')}</option>
                      <option value="graphql">{t('bodyGraphql')}</option>
                      <option value="formData">{t('bodyFormData')}</option>
                      <option value="formUrlEncoded">{t('bodyForm')}</option>
                      <option value="binary">{t('bodyBinary')}</option>
                    </select>
                  </label>
                  {draft.bodyKind === 'formUrlEncoded' ? (
                    <div className="body-form-fields">
                      <KeyValueEditor
                        rows={draft.formFields}
                        onChange={(rows) =>
                          updateDraft((current) => ({ ...current, formFields: rows }))
                        }
                        kind="formFields"
                        nameLabel={t('formFieldName')}
                        valueLabel={t('formFieldValue')}
                        addLabel={t('addFormField')}
                        removeLabel={t('removeRow')}
                        enabledLabel={t('enabled')}
                      />
                    </div>
                  ) : draft.bodyKind === 'binary' ? (
                    <div className="body-binary">
                      <div className="body-binary-controls">
                        <input
                          type="file"
                          aria-label={t('bodyBinaryFile')}
                          disabled={!desktopReady}
                          onChange={(event) => void handleBinaryFileSelect(event)}
                        />
                        {draft.bodyFileName !== null ? (
                          <button
                            type="button"
                            className="outline-button small-button body-binary-clear"
                            disabled={!desktopReady}
                            onClick={clearBinaryFile}
                          >
                            {t('bodyBinaryClear')}
                          </button>
                        ) : null}
                      </div>
                      <div className="body-binary-meta" title={draft.bodyFileName ?? undefined}>
                        {draft.bodyFileName !== null
                          ? `${t('selectedFileLabel')}: ${draft.bodyFileName} · ${t('size')}: ${formatByteSize(String(base64DecodedByteLength(draft.body)))}`
                          : t('bodyBinaryEmpty')}
                      </div>
                    </div>
                  ) : draft.bodyKind === 'graphql' ? (
                    <div className="body-graphql">
                      <label className="body-graphql-field">
                        <span>{t('bodyGraphqlQuery')}</span>
                        <textarea
                          data-field="body"
                          aria-label={t('bodyGraphqlQuery')}
                          className="body-textarea graphql-query"
                          value={draft.body}
                          disabled={!desktopReady}
                          spellCheck={false}
                          onChange={(event) =>
                            updateDraft((current) => ({ ...current, body: event.target.value }))
                          }
                        />
                      </label>
                      <label className="body-graphql-field">
                        <span>{t('bodyGraphqlVariables')}</span>
                        <textarea
                          data-field="graphqlVariables"
                          aria-label={t('bodyGraphqlVariables')}
                          className="body-textarea graphql-variables"
                          value={draft.graphqlVariables}
                          disabled={!desktopReady}
                          spellCheck={false}
                          onChange={(event) => handleGraphqlVariablesChange(event.target.value)}
                        />
                      </label>
                      <label className="body-graphql-field">
                        <span>{t('bodyGraphqlOperationName')}</span>
                        <input
                          type="text"
                          data-field="graphqlOperationName"
                          aria-label={t('bodyGraphqlOperationName')}
                          value={draft.graphqlOperationName ?? ''}
                          maxLength={MAX_GRAPHQL_OPERATION_NAME_BYTES}
                          disabled={!desktopReady}
                          onChange={(event) => handleGraphqlOperationNameChange(event.target.value)}
                        />
                      </label>
                    </div>
                  ) : draft.bodyKind === 'formData' ? (
                    <div className="body-multipart">
                      {draft.multipartFields.map((field, index) => (
                        <div
                          className="multipart-row"
                          key={`${index}-${field.kind}`}
                          data-multipart-row={index}
                        >
                          <input
                            type="checkbox"
                            checked={field.enabled}
                            aria-label={`${t('enabled')} ${index + 1}`}
                            onChange={(event) =>
                              updateMultipartRow(index, { enabled: event.target.checked })
                            }
                          />
                          <input
                            type="text"
                            className="multipart-key"
                            value={field.key}
                            aria-label={`${t('multipartKey')} ${index + 1}`}
                            placeholder={t('multipartKey')}
                            onChange={(event) =>
                              handleMultipartKeyChange(index, event.target.value)
                            }
                          />
                          <select
                            className="multipart-kind"
                            aria-label={`${t('multipartKind')} ${index + 1}`}
                            value={field.kind}
                            onChange={(event) =>
                              handleMultipartKindChange(
                                index,
                                event.target.value as MultipartFieldKind,
                              )
                            }
                          >
                            <option value="text">{t('multipartKindText')}</option>
                            <option value="file">{t('multipartKindFile')}</option>
                          </select>
                          {field.kind === 'text' ? (
                            <input
                              type="text"
                              className="multipart-value"
                              value={field.value}
                              aria-label={`${t('multipartValue')} ${index + 1}`}
                              placeholder={t('multipartValue')}
                              onChange={(event) =>
                                handleMultipartTextChange(index, event.target.value)
                              }
                            />
                          ) : (
                            <div className="multipart-file">
                              <input
                                type="file"
                                aria-label={`${t('multipartChooseFile')} ${index + 1}`}
                                disabled={!desktopReady}
                                onChange={(event) => void handleMultipartFileSelect(event, index)}
                              />
                              {field.fileName !== null ? (
                                <>
                                  <span className="multipart-file-meta" title={field.fileName}>
                                    {`${field.fileName} · ${field.contentType ?? 'application/octet-stream'} · ${formatByteSize(String(base64DecodedByteLength(field.value)))}`}
                                  </span>
                                  <button
                                    type="button"
                                    className="outline-button small-button multipart-clear-file"
                                    aria-label={`${t('multipartClearFile')} ${index + 1}`}
                                    disabled={!desktopReady}
                                    onClick={() => clearMultipartFile(index)}
                                  >
                                    {t('multipartClearFile')}
                                  </button>
                                </>
                              ) : (
                                <span className="multipart-file-meta">{t('multipartNoFile')}</span>
                              )}
                            </div>
                          )}
                          <button
                            type="button"
                            className="icon-button multipart-remove"
                            aria-label={`${t('multipartRemove')} ${index + 1}`}
                            onClick={() => removeMultipartField(index)}
                          >
                            <CloseIcon className="icon-sm" />
                          </button>
                        </div>
                      ))}
                      <div className="body-multipart-actions">
                        <button
                          type="button"
                          className="outline-button small-button multipart-add-text"
                          disabled={!desktopReady}
                          onClick={() => addMultipartField('text')}
                        >
                          + {t('multipartAddText')}
                        </button>
                        <button
                          type="button"
                          className="outline-button small-button multipart-add-file"
                          disabled={!desktopReady}
                          onClick={() => addMultipartField('file')}
                        >
                          + {t('multipartAddFile')}
                        </button>
                      </div>
                    </div>
                  ) : (
                    <textarea
                      data-field="body"
                      aria-label={t('bodyContent')}
                      className="body-textarea"
                      value={draft.body}
                      disabled={!desktopReady || draft.bodyKind === 'none'}
                      placeholder={t('bodyPlaceholder')}
                      spellCheck={false}
                      onChange={(event) =>
                        updateDraft((current) => ({ ...current, body: event.target.value }))
                      }
                    />
                  )}
                </div>
              ) : null}
            </div>
          </div>
          {/* biome-ignore lint/a11y/useSemanticElements: draggable pane splitter needs child line */}
          <div
            className="splitter"
            role="separator"
            aria-orientation="horizontal"
            aria-label={t('paneSplitter')}
            aria-valuemin={Math.round(MIN_SPLIT_RATIO * 100)}
            aria-valuemax={Math.round(MAX_SPLIT_RATIO * 100)}
            aria-valuenow={Math.round(splitRatio * 100)}
            tabIndex={0}
            onPointerDown={handleSplitterPointerDown}
            onKeyDown={handleSplitterKeyDown}
          >
            <span className="splitter-line" aria-hidden="true" />
          </div>
          <section
            className="response-pane"
            aria-label={t('responseTitle')}
            data-execution-id={execution?.executionId ?? ''}
            data-execution-phase={execution?.phase ?? 'idle'}
            data-execution-handshake={execution?.handshake ?? 'idle'}
            data-execution-events={execution?.eventCount ?? 0}
            data-execution-sequence={execution?.lastSequence ?? ''}
            data-example-response-id={exampleResponseView?.exampleId ?? ''}
            data-response-source={
              exampleResponseView !== null
                ? 'example'
                : historyDetail !== null
                  ? 'history'
                  : execution !== null
                    ? 'execution'
                    : 'idle'
            }
          >
            <div className="response-heading">
              <div className="response-tabs" role="tablist" aria-label={t('responseTitle')}>
                <button
                  type="button"
                  role="tab"
                  aria-selected={responseTab === 'body'}
                  className={responseTab === 'body' ? 'subtab subtab-active' : 'subtab'}
                  onClick={() => setResponseTab('body')}
                >
                  {t('responseBody')}
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={responseTab === 'headers'}
                  className={responseTab === 'headers' ? 'subtab subtab-active' : 'subtab'}
                  onClick={() => setResponseTab('headers')}
                >
                  {t('responseHeaders')}
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={responseTab === 'tps'}
                  className={responseTab === 'tps' ? 'subtab subtab-active' : 'subtab'}
                  onClick={() => setResponseTab('tps')}
                >
                  {t('responseTps')}
                </button>
                <button
                  type="button"
                  role="tab"
                  aria-selected={responseTab === 'cookies'}
                  className={responseTab === 'cookies' ? 'subtab subtab-active' : 'subtab'}
                  onClick={() => setResponseTab('cookies')}
                >
                  {t('responseCookies')}
                </button>
              </div>
              <div className="response-header-right">
                {summary === null ? (
                  <span className="response-summary">{t('inactive')}</span>
                ) : (
                  <div className="response-summary">
                    <span
                      className={`status-chip tone-${summary.tone} status-${summary.phaseClass}`}
                    >
                      {summary.label}
                    </span>
                    {summary.httpStatus !== null ? (
                      <span
                        className={`http-status-value response-status-code tone-${toneForHttpStatus(summary.httpStatus)}`}
                      >
                        <span className="response-status-dot" aria-hidden="true" />
                        {summary.httpStatus} {httpReason(summary.httpStatus)}
                      </span>
                    ) : null}
                    {summary.durationMs !== null ? (
                      <span className="response-metric">{summary.durationMs} ms</span>
                    ) : null}
                    {summary.bodySizeBytes !== null ? (
                      <span className="response-metric">
                        {formatByteSize(summary.bodySizeBytes)}
                      </span>
                    ) : null}
                    {summary.receivedBytes !== null ? (
                      <span className="response-metric">
                        {summary.receivedBytes} {t('bytes')}
                      </span>
                    ) : null}
                  </div>
                )}
              </div>
            </div>
            <div className="response-content">
              {renderResponseBodyToolbar()}
              {responseTab === 'body'
                ? previewActive
                  ? renderPreviewBody()
                  : exampleResponseView !== null
                    ? renderExampleResponseBody()
                    : historyDetail !== null
                      ? renderHistoryBody()
                      : renderExecutionBody()
                : responseTab === 'headers'
                  ? exampleResponseView !== null
                    ? renderExampleResponseHeaders()
                    : historyDetail !== null
                      ? renderHistoryHeaders()
                      : renderExecutionHeaders()
                  : responseTab === 'tps'
                    ? renderThroughput()
                    : renderCookies()}
            </div>
          </section>
        </main>
      </div>

      <footer className="statusbar">
        <output className="status-health" aria-live="polite">
          <span className={`status-led status-${health.state}`} aria-hidden="true" />
          <span>{t('health')}:</span>
          <strong>{healthLabel}</strong>
          <button
            className="retry-button"
            type="button"
            onClick={() => void handleRetryHealth()}
            aria-label={t('retry')}
            title={t('retryTooltip')}
          >
            <RefreshIcon className="icon-md" />
          </button>
        </output>
        <div className="status-right">
          <span>{t('noProxy')}</span>
          <span className="status-divider" />
          <span>
            {t('version')} {health.state === 'ready' ? health.value.contractVersion : '—'}
          </span>
          <span className="status-divider" />
          <span>{t('desktop')}</span>
        </div>
      </footer>
      {treeDialog !== null ? (
        <div className="tree-dialog-backdrop">
          <div
            className="tree-dialog"
            role="dialog"
            aria-modal="true"
            aria-label={t(
              treeDialog.kind === 'new-collection'
                ? 'treeDialogNewCollection'
                : treeDialog.kind === 'new-folder'
                  ? 'treeDialogNewFolder'
                  : 'treeDialogMove',
            )}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                event.preventDefault();
                setTreeDialog(null);
              }
            }}
          >
            <form className="tree-dialog-form" onSubmit={submitTreeDialog}>
              <strong className="tree-dialog-title">
                {t(
                  treeDialog.kind === 'new-collection'
                    ? 'treeDialogNewCollection'
                    : treeDialog.kind === 'new-folder'
                      ? 'treeDialogNewFolder'
                      : 'treeDialogMove',
                )}
              </strong>
              {treeDialog.kind === 'move' ? (
                <>
                  <p className="tree-dialog-target">{treeDialog.label}</p>
                  <label className="tree-dialog-field">
                    <span>{t('treeMoveTarget')}</span>
                    <select
                      ref={treeDialogSelectRef}
                      aria-label={t('treeMoveTarget')}
                      value={treeMoveTargetId}
                      disabled={treeBusy}
                      onChange={(event) => setTreeMoveTargetId(event.target.value)}
                    >
                      {moveDialogOptions(treeDialog).map((option) => (
                        <option key={option.id === '' ? 'root' : option.id} value={option.id}>
                          {option.label}
                        </option>
                      ))}
                    </select>
                  </label>
                </>
              ) : (
                <label className="tree-dialog-field">
                  <span>{t('treeNameInput')}</span>
                  <input
                    ref={treeDialogInputRef}
                    type="text"
                    aria-label={t('treeNameInput')}
                    placeholder={t('treeNamePlaceholder')}
                    value={treeDialogName}
                    maxLength={128}
                    disabled={treeBusy}
                    onChange={(event) => setTreeDialogName(event.target.value)}
                  />
                </label>
              )}
              <div className="tree-dialog-actions">
                <button
                  type="button"
                  className="outline-button small-button tree-dialog-cancel"
                  disabled={treeBusy}
                  onClick={() => setTreeDialog(null)}
                >
                  {t('treeCancel')}
                </button>
                <button
                  type="submit"
                  className="outline-button small-button tree-dialog-confirm"
                  disabled={
                    treeBusy || (treeDialog.kind !== 'move' && treeDialogName.trim() === '')
                  }
                >
                  {t(treeDialog.kind === 'move' ? 'treeMoveConfirm' : 'treeCreateAction')}
                </button>
              </div>
            </form>
          </div>
        </div>
      ) : null}
      <NodeAuthDialog
        t={t}
        desktopReady={desktopReady}
        workspace={workspace}
        configs={auth.configs}
        controller={auth}
      />
      {bulkHeadersOpen ? (
        <div className="tree-dialog-backdrop bulk-headers-backdrop">
          <div
            className="tree-dialog bulk-headers-dialog"
            role="dialog"
            aria-modal="true"
            aria-label={t('bulkHeadersTitle')}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                event.preventDefault();
                closeBulkHeaders();
              }
            }}
          >
            <form
              className="tree-dialog-form"
              onSubmit={(event) => {
                event.preventDefault();
                applyBulkHeaders();
              }}
            >
              <strong className="tree-dialog-title">{t('bulkHeadersTitle')}</strong>
              <p className="example-hint">{t('bulkHeadersHint')}</p>
              <label className="tree-dialog-field">
                <span>{t('bulkHeadersEdit')}</span>
                <textarea
                  ref={bulkHeadersInputRef}
                  className="bulk-headers-textarea"
                  aria-label={t('bulkHeadersEdit')}
                  value={bulkHeadersText}
                  disabled={!desktopReady}
                  spellCheck={false}
                  onChange={(event) => {
                    setBulkHeadersText(event.target.value);
                    if (bulkHeadersErrors.length > 0) setBulkHeadersErrors([]);
                  }}
                />
              </label>
              {bulkHeadersErrors.length > 0 ? (
                <ul className="bulk-headers-errors" role="alert">
                  {bulkHeadersErrors.map((issue) => (
                    <li key={`${issue.line}-${issue.kind}`}>{bulkHeaderErrorLabel(issue)}</li>
                  ))}
                </ul>
              ) : null}
              <div className="tree-dialog-actions">
                <button
                  type="button"
                  className="outline-button small-button bulk-headers-cancel"
                  onClick={closeBulkHeaders}
                >
                  {t('bulkHeadersCancel')}
                </button>
                <button
                  type="submit"
                  className="outline-button small-button bulk-headers-apply"
                  disabled={!desktopReady}
                >
                  {t('bulkHeadersApply')}
                </button>
              </div>
            </form>
          </div>
        </div>
      ) : null}
      {exampleDialog !== null ? (
        <div className="tree-dialog-backdrop example-dialog-backdrop">
          <div
            className="tree-dialog example-dialog"
            role="dialog"
            aria-modal="true"
            aria-label={t(
              exampleDialog.kind === 'create'
                ? 'exampleCreateDialogTitle'
                : exampleDialog.kind === 'createWithResponse'
                  ? 'saveResponseDialogTitle'
                  : 'exampleRenameDialogTitle',
            )}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                event.preventDefault();
                closeExampleDialog();
              }
            }}
          >
            <form
              className="tree-dialog-form"
              onSubmit={(event) => void submitExampleDialog(event)}
            >
              <strong className="tree-dialog-title">
                {t(
                  exampleDialog.kind === 'create'
                    ? 'exampleCreateDialogTitle'
                    : exampleDialog.kind === 'createWithResponse'
                      ? 'saveResponseDialogTitle'
                      : 'exampleRenameDialogTitle',
                )}
              </strong>
              <label className="tree-dialog-field">
                <span>{t('exampleNameLabel')}</span>
                <input
                  ref={exampleDialogInputRef}
                  type="text"
                  aria-label={t('exampleNameLabel')}
                  placeholder={t('exampleNamePlaceholder')}
                  value={exampleDialogName}
                  maxLength={128}
                  disabled={exampleBusy}
                  aria-invalid={exampleDialogInvalid}
                  onChange={(event) => {
                    setExampleDialogName(event.target.value);
                    if (exampleDialogInvalid) setExampleDialogInvalid(false);
                  }}
                />
              </label>
              <div className="tree-dialog-actions">
                <button
                  type="button"
                  className="outline-button small-button example-dialog-cancel"
                  disabled={exampleBusy}
                  onClick={closeExampleDialog}
                >
                  {t('treeCancel')}
                </button>
                <button
                  type="submit"
                  className="outline-button small-button example-dialog-confirm"
                  disabled={exampleBusy}
                >
                  {t('treeConfirmAction')}
                </button>
              </div>
            </form>
          </div>
        </div>
      ) : null}
      <Toasts
        toasts={toasts}
        t={t}
        errorText={errorText}
        onDismiss={dismissToastKey}
        onReloadAction={handleConflictReloadClick}
        onConfirmKeep={handleConflictKeepDraft}
        onConfirmAccept={handleConflictConfirmReload}
        onConfirmKeyDown={handleConflictDialogKeyDown}
        onEnvConfirmCancel={handleEnvConfirmCancel}
        onEnvConfirmAccept={handleEnvConfirmAccept}
        onEnvConfirmKeyDown={handleEnvConfirmDialogKeyDown}
        onAuthConfirmCancel={auth.cancelDelete}
        onAuthConfirmAccept={auth.acceptDelete}
        onAuthConfirmKeyDown={auth.handleConfirmDialogKeyDown}
        onTreeConfirmCancel={handleTreeConfirmCancel}
        onTreeConfirmAccept={handleTreeConfirmAccept}
        onTreeConfirmKeyDown={handleTreeConfirmDialogKeyDown}
        onExampleConfirmCancel={handleExampleConfirmCancel}
        onExampleConfirmAccept={handleExampleConfirmAccept}
        onExampleConfirmKeyDown={handleExampleConfirmDialogKeyDown}
        onVariablesConfirmCancel={variables.handleConfirmCancel}
        onVariablesConfirmAccept={variables.handleConfirmAccept}
        onVariablesConfirmKeyDown={variables.handleConfirmDialogKeyDown}
        onNetworkConfirmCancel={network.handleConfirmCancel}
        onNetworkConfirmAccept={network.handleConfirmAccept}
        onNetworkConfirmKeyDown={network.handleConfirmDialogKeyDown}
        onImportConfirmCancel={importExport.handleConfirmCancel}
        onImportConfirmAccept={importExport.handleConfirmAccept}
        onImportConfirmKeyDown={importExport.handleConfirmDialogKeyDown}
        reloadButtonRef={conflictReloadButtonRef}
        keepButtonRef={conflictKeepButtonRef}
        acceptButtonRef={conflictConfirmButtonRef}
        envCancelButtonRef={envConfirmCancelButtonRef}
        envAcceptButtonRef={envConfirmAcceptButtonRef}
        authCancelButtonRef={auth.confirmCancelRef}
        authAcceptButtonRef={auth.confirmAcceptRef}
        treeCancelButtonRef={treeConfirmCancelButtonRef}
        treeAcceptButtonRef={treeConfirmAcceptButtonRef}
        exampleCancelButtonRef={exampleConfirmCancelButtonRef}
        exampleAcceptButtonRef={exampleConfirmAcceptButtonRef}
        variablesCancelButtonRef={variables.confirmCancelButtonRef}
        variablesAcceptButtonRef={variables.confirmAcceptButtonRef}
        networkCancelButtonRef={network.confirmCancelButtonRef}
        networkAcceptButtonRef={network.confirmAcceptButtonRef}
        importCancelButtonRef={importExport.confirmCancelButtonRef}
        importAcceptButtonRef={importExport.confirmAcceptButtonRef}
        reloadActionVisible={reloadActionVisible}
      />
    </div>
  );
}
