import {
  type KeyboardEvent as ReactKeyboardEvent,
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react';
import { Toasts } from './Toasts';
import { desktopClient } from './contract/client';
import {
  type ApiError,
  BODY_PAGE_MAX_BYTES,
  type BodySlice,
  type ExecutionEvent,
  type HealthResponse,
  type HistoryItem,
  IPC_CONTRACT_VERSION,
  type KeyValue,
  type RequestDraft,
  WORKSPACE_FORMAT_VERSION,
  type WorkspaceOpenResponse,
} from './contract/generated';
import { type Language, type MessageKey, translate } from './i18n';
import { CloseIcon, HistoryIcon, RefreshIcon, RequestsIcon } from './icons';
import { chipToneForHistory, chipToneForState } from './presentation';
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
  beginCancelRequest,
  blankDraft,
  canAcceptNewExecution,
  decodeBase64Text,
  draftFromDefinition,
  type ExecutionState,
  isTerminalPhase,
  newExecutionState,
  normalizeTimeoutInput,
  toApiError,
} from './workbench';
import './styles.css';

type HealthState =
  | { state: 'checking' }
  | { state: 'ready'; value: HealthResponse }
  | { state: 'unavailable' }
  | { state: 'failed' };

type Theme = 'dark' | 'light' | 'system';
type EditorTab = 'params' | 'headers' | 'body';
type ResponseTab = 'body' | 'headers';
type ActiveModule = 'request' | 'history';
type RequestLoadSource = 'selection' | 'initial' | 'reload';

interface HistoryDetail {
  item: HistoryItem;
  loading: boolean;
  bodyText: string;
  slice: BodySlice | null;
  error: ApiError | null;
}

interface KeyValueEditorProps {
  rows: KeyValue[];
  onChange: (rows: KeyValue[]) => void;
  nameLabel: string;
  valueLabel: string;
  addLabel: string;
  removeLabel: string;
  enabledLabel: string;
}

function KeyValueEditor({
  rows,
  onChange,
  nameLabel,
  valueLabel,
  addLabel,
  removeLabel,
  enabledLabel,
}: KeyValueEditorProps) {
  const update = (index: number, patch: Partial<KeyValue>) => {
    onChange(rows.map((row, rowIndex) => (rowIndex === index ? { ...row, ...patch } : row)));
  };
  return (
    <div className="kv-editor">
      <div className="kv-header" aria-hidden="true">
        <span />
        <span>{nameLabel}</span>
        <span>{valueLabel}</span>
        <span />
      </div>
      <div className="kv-rows">
        {rows.map((row, index) => (
          <div className="kv-row" key={`${index}-${row.key}`}>
            <input
              type="checkbox"
              checked={row.enabled}
              aria-label={`${enabledLabel} ${index + 1}`}
              onChange={(event) => update(index, { enabled: event.target.checked })}
            />
            <input
              type="text"
              className="kv-key"
              value={row.key}
              placeholder={nameLabel}
              aria-label={`${nameLabel} ${index + 1}`}
              onChange={(event) => update(index, { key: event.target.value })}
            />
            <input
              type="text"
              className="kv-value"
              value={row.value}
              placeholder={valueLabel}
              aria-label={`${valueLabel} ${index + 1}`}
              onChange={(event) => update(index, { value: event.target.value })}
            />
            <button
              type="button"
              className="icon-button kv-remove"
              aria-label={`${removeLabel} ${index + 1}`}
              onClick={() => onChange(rows.filter((_, rowIndex) => rowIndex !== index))}
            >
              <CloseIcon className="icon-sm" />
            </button>
          </div>
        ))}
      </div>
      <div className="kv-actions">
        <button
          type="button"
          className="outline-button"
          onClick={() => onChange([...rows, { key: '', value: '', enabled: true }])}
        >
          {addLabel}
        </button>
      </div>
    </div>
  );
}

export function App() {
  const [language, setLanguage] = useState<Language>('zh');
  const [theme, setTheme] = useState<Theme>('dark');
  const [health, setHealth] = useState<HealthState>({ state: 'checking' });
  const [workspace, setWorkspace] = useState<WorkspaceOpenResponse | null>(null);
  const [workspaceLoading, setWorkspaceLoading] = useState(true);
  const [draft, setDraft] = useState<RequestDraft>(blankDraft);
  const [activeRequestId, setActiveRequestId] = useState<string | null>(null);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [editorTab, setEditorTab] = useState<EditorTab>('headers');
  const [responseTab, setResponseTab] = useState<ResponseTab>('body');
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
  const historyAnnouncementsRef = useRef<Set<string>>(new Set());

  const t = (key: MessageKey) => translate(language, key);
  const desktopReady = health.state === 'ready';
  const executionRunning = execution !== null && !isTerminalPhase(execution.phase);
  const confirming = toasts.some((toast) => toast.key === 'confirm');
  const hasReloadAction = toasts.some((toast) => toast.key === 'save' && toast.action === 'reload');
  const reloadActionVisible = hasReloadAction && draft.id !== null && !confirming;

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

  const errorText = (error: ApiError): string => {
    switch (error.code) {
      case 'TIMEOUT':
        return t('timeoutFailed');
      case 'CONNECT_FAILED':
      case 'TRANSPORT_ERROR':
        return t('networkFailed');
      case 'TLS_ERROR':
        return t('tlsFailed');
      case 'WORKSPACE_LOCKED':
        return t('workspaceLocked');
      case 'SAVE_CONFLICT':
        return t('saveConflict');
      case 'INVALID_INPUT':
        return t('validationFailed');
      case 'CANCELLED':
        return t('cancelledNote');
      default:
        return error.message;
    }
  };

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

  const loadRequestById = useCallback(
    async (id: string, source: RequestLoadSource = 'selection') => {
      const seq = ++loadSeqRef.current;
      dismissToastKey('confirm');
      try {
        const definition = await desktopClient.requestLoad({ requestId: id });
        if (seq !== loadSeqRef.current) return;
        draftContextRef.current += 1;
        draftContentVersionRef.current += 1;
        setDraft(draftFromDefinition(definition));
        setActiveRequestId(definition.id);
        setDirty(false);
        dismissToastKeys([
          'save',
          'field',
          'request',
          'execute',
          'response-cancelled',
          'response-truncated',
          'response-binary',
          'reload',
          'history-detail',
          'history-page',
          'history-binary',
          'history-truncated',
          'history-headers',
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

  const loadInitialWorkspace = useCallback(async () => {
    setWorkspaceLoading(true);
    const seq = ++workspaceSeqRef.current;
    try {
      const view = await desktopClient.workspaceOpen();
      if (seq !== workspaceSeqRef.current) return;
      setWorkspace(view);
      dismissToastKey('workspace');
      await loadHistory(null, false);
      if (seq !== workspaceSeqRef.current) return;
      if (view.requests.length > 0) {
        await loadRequestById(view.requests[0].id, 'initial');
      } else {
        loadSeqRef.current += 1;
        draftContextRef.current += 1;
        draftContentVersionRef.current += 1;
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
  }, [dismissToastKey, loadHistory, loadRequestById, pushToast]);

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

  const updateDraft = (update: (current: RequestDraft) => RequestDraft) => {
    draftContentVersionRef.current += 1;
    setDraft((current) => update(current));
    setDirty(true);
    dismissToastKey('confirm');
    dismissToastKeys(['field', 'request']);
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

  const handleNewRequest = () => {
    loadSeqRef.current += 1;
    draftContextRef.current += 1;
    draftContentVersionRef.current += 1;
    setDraft(blankDraft());
    setActiveRequestId(null);
    setDirty(false);
    dismissToastKeys([
      'save',
      'field',
      'request',
      'execute',
      'response-cancelled',
      'response-truncated',
      'response-binary',
      'confirm',
      'reload',
      'history-detail',
      'history-page',
      'history-binary',
      'history-truncated',
      'history-headers',
    ]);
    executionRef.current = null;
    setExecution(null);
    setHistoryDetail(null);
    setEditorTab('headers');
    setResponseTab('body');
  };

  const handleSave = async () => {
    if (!desktopReady || savingRef.current) return;
    const draftToSave = draft;
    const contextAtStart = draftContextRef.current;
    const contentVersionAtStart = draftContentVersionRef.current;
    savingRef.current = true;
    setSaving(true);
    dismissToastKeys(['save', 'field', 'confirm', 'reload']);
    try {
      const saved = await desktopClient.requestSave({ draft: draftToSave });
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
    const contextAtStart = draftContextRef.current;
    dismissToastKeys([
      'field',
      'request',
      'execute',
      'response-cancelled',
      'response-truncated',
      'response-binary',
      'reload',
      'history-detail',
      'history-page',
      'history-binary',
      'history-truncated',
      'history-headers',
    ]);
    setHistoryDetail(null);
    setResponseTab('body');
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
      const response = await desktopClient.requestExecute({ draft }, handleEvent);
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
    setResponseTab('body');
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
        <pre className="response-body">{historyDetail.bodyText}</pre>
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
          <pre className="response-body">{execution.preview}</pre>
        ) : waiting ? (
          <div className="response-empty">
            <strong>{t('responseWaiting')}</strong>
            <span>
              {t('received')}: {execution.receivedBytes} {t('bytes')}
            </span>
          </div>
        ) : null}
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

  const summary = historyDetail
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
          <span className="brand-mark" aria-hidden="true">
            A
          </span>
          <span>{t('appName')}</span>
          <small>{t('edition')}</small>
        </div>
        <div className="topbar-workspace">
          <span className="topbar-label">{t('workspace')}</span>
          <strong>{workspaceName}</strong>
          <span className="local-pill">{t('local')}</span>
        </div>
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
              <div className="sidebar-heading">
                <span>{t('collections')}</span>
                <span className="heading-actions">
                  <span className="heading-count">{workspace?.requests.length ?? 0}</span>
                  <button
                    type="button"
                    className="outline-button small-button new-request-button"
                    disabled={!desktopReady}
                    onClick={handleNewRequest}
                  >
                    {t('newRequest')}
                  </button>
                </span>
              </div>
              {workspace && workspace.collections.length > 0 ? (
                <div className="collection-label">{workspace.collections[0].name}</div>
              ) : null}
              <div className="sidebar-list request-list">
                {workspaceLoading && workspace === null ? (
                  <div className="sidebar-note">{t('loading')}</div>
                ) : null}
                {workspace !== null && workspace.requests.length === 0 ? (
                  <div className="sidebar-note">{t('noRequests')}</div>
                ) : null}
                {workspace?.requests.map((request) => (
                  <button
                    type="button"
                    key={request.id}
                    className={
                      request.id === activeRequestId ? 'request-item selected' : 'request-item'
                    }
                    onClick={() => void loadRequestById(request.id)}
                  >
                    <span className={`method-tag method-${request.method.toLowerCase()}`}>
                      {request.method}
                    </span>
                    <span className="item-url">{request.url}</span>
                  </button>
                ))}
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

        <main className="content">
          <div className="tab-strip" role="tablist" aria-label={t('requestTitle')}>
            <div role="tab" aria-selected="true" tabIndex={0} className="request-tab is-active">
              <span className={dirty ? 'tab-dot is-dirty' : 'tab-dot'} aria-hidden="true" />
              {t('requestTab')}
            </div>
          </div>
          <div className="request-pane">
            <div className="pane-heading">
              <div>
                <h1>{t('requestTitle')}</h1>
                <p>{t('requestSubtitle')}</p>
              </div>
              <div className="pane-actions">
                <span className={dirty ? 'dirty-badge is-dirty' : 'dirty-badge'}>
                  {dirty ? t('dirty') : t('saved')}
                </span>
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
                <button
                  type="button"
                  className="outline-button save-button"
                  disabled={!desktopReady || !dirty || saving}
                  onClick={() => void handleSave()}
                >
                  {saving ? t('saving') : t('save')}
                </button>
              </div>
            </div>
            <div className="request-bar">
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
                </select>
              </label>
              <label className="field-url">
                <span className="sr-only">{t('url')}</span>
                <input
                  type="text"
                  aria-label={t('url')}
                  value={draft.url}
                  disabled={!desktopReady}
                  placeholder={t('urlPlaceholder')}
                  onChange={(event) =>
                    updateDraft((current) => ({ ...current, url: event.target.value }))
                  }
                />
              </label>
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
            <div className="subtabs" role="tablist" aria-label={t('requestTitle')}>
              {(['params', 'headers', 'body'] as const).map((tab) => (
                <button
                  type="button"
                  key={tab}
                  role="tab"
                  aria-selected={editorTab === tab}
                  className={editorTab === tab ? 'subtab subtab-active' : 'subtab'}
                  onClick={() => setEditorTab(tab)}
                >
                  {tab === 'params' ? t('params') : tab === 'headers' ? t('headers') : t('body')}
                </button>
              ))}
            </div>
            <div className="editor-area">
              {editorTab === 'params' ? (
                <KeyValueEditor
                  rows={draft.query}
                  onChange={(rows) => updateDraft((current) => ({ ...current, query: rows }))}
                  nameLabel={t('paramName')}
                  valueLabel={t('paramValue')}
                  addLabel={t('addParam')}
                  removeLabel={t('removeRow')}
                  enabledLabel={t('enabled')}
                />
              ) : null}
              {editorTab === 'headers' ? (
                <KeyValueEditor
                  rows={draft.headers}
                  onChange={(rows) => updateDraft((current) => ({ ...current, headers: rows }))}
                  nameLabel={t('headerName')}
                  valueLabel={t('headerValue')}
                  addLabel={t('addHeader')}
                  removeLabel={t('removeRow')}
                  enabledLabel={t('enabled')}
                />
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
                        updateDraft((current) => ({
                          ...current,
                          bodyKind: event.target.value as RequestDraft['bodyKind'],
                        }))
                      }
                    >
                      <option value="none">{t('bodyNone')}</option>
                      <option value="json">{t('bodyJson')}</option>
                      <option value="raw">{t('bodyRaw')}</option>
                    </select>
                  </label>
                  <textarea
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
                </div>
              ) : null}
            </div>
          </div>
          <section
            className="response-pane"
            aria-label={t('responseTitle')}
            data-execution-id={execution?.executionId ?? ''}
            data-execution-phase={execution?.phase ?? 'idle'}
            data-execution-handshake={execution?.handshake ?? 'idle'}
            data-execution-events={execution?.eventCount ?? 0}
            data-execution-sequence={execution?.lastSequence ?? ''}
          >
            <div className="response-heading">
              <h2>{t('responseTitle')}</h2>
              {summary === null ? (
                <span className="response-summary">{t('inactive')}</span>
              ) : (
                <div className="response-summary">
                  <span className={`status-chip tone-${summary.tone} status-${summary.phaseClass}`}>
                    {summary.label}
                  </span>
                  {summary.httpStatus !== null ? (
                    <span>
                      {t('httpStatus')} {summary.httpStatus}
                    </span>
                  ) : null}
                  {summary.durationMs !== null ? (
                    <span>
                      {t('duration')} {summary.durationMs}ms
                    </span>
                  ) : null}
                  {summary.bodySizeBytes !== null ? (
                    <span>
                      {t('size')} {summary.bodySizeBytes} {t('bytes')}
                    </span>
                  ) : null}
                  {summary.receivedBytes !== null ? (
                    <span>
                      {t('received')} {summary.receivedBytes} {t('bytes')}
                    </span>
                  ) : null}
                </div>
              )}
            </div>
            <div className="subtabs" role="tablist" aria-label={t('responseTitle')}>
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
            </div>
            <div className="response-content">
              {responseTab === 'body'
                ? historyDetail !== null
                  ? renderHistoryBody()
                  : renderExecutionBody()
                : historyDetail !== null
                  ? renderHistoryHeaders()
                  : renderExecutionHeaders()}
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
      <Toasts
        toasts={toasts}
        t={t}
        errorText={errorText}
        onDismiss={dismissToastKey}
        onReloadAction={handleConflictReloadClick}
        onConfirmKeep={handleConflictKeepDraft}
        onConfirmAccept={handleConflictConfirmReload}
        onConfirmKeyDown={handleConflictDialogKeyDown}
        reloadButtonRef={conflictReloadButtonRef}
        keepButtonRef={conflictKeepButtonRef}
        acceptButtonRef={conflictConfirmButtonRef}
        reloadActionVisible={reloadActionVisible}
      />
    </div>
  );
}
