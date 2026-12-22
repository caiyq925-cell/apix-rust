import {
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { Toasts } from './Toasts';
import { desktopClient } from './contract/client';
import {
  type ApiError,
  type ApiKeyLocation,
  type AuthConfig,
  type AuthListResponse,
  type AuthType,
  BODY_PAGE_MAX_BYTES,
  type BodySlice,
  type EnvironmentListResponse,
  type EnvironmentVariable,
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
import { CloseIcon, HistoryIcon, LockIcon, RefreshIcon, RequestsIcon } from './icons';
import { chipToneForHistory, chipToneForState, toneForHttpStatus } from './presentation';
import {
  formatJsonText,
  isJsonContentType,
  jsonSegments,
  looksLikeJsonBody,
  responseContentType,
  type ResponseView,
} from './responseFormat';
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

interface EnvironmentDraftState {
  environmentId: string;
  name: string;
  variables: EnvironmentVariable[];
  baseRevision: string;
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

interface EnvironmentVariableEditorProps {
  rows: EnvironmentVariable[];
  onChange: (rows: EnvironmentVariable[]) => void;
  secretConfigured: Record<string, boolean>;
  secretInputs: Record<string, string>;
  onSecretInputChange: (key: string, value: string) => void;
  onSecretSave: (key: string) => void;
  onSecretClear: (key: string) => void;
  disabled: boolean;
  secretActionsDisabled: boolean;
  nameLabel: string;
  valueLabel: string;
  addLabel: string;
  removeLabel: string;
  enabledLabel: string;
  typeLabel: string;
  kindPlainLabel: string;
  kindSecretLabel: string;
  secretInputLabel: string;
  secretPlaceholder: string;
  secretSaveLabel: string;
  secretClearLabel: string;
  secretConfiguredLabel: string;
  secretNotConfiguredLabel: string;
}

function EnvironmentVariableEditor({
  rows,
  onChange,
  secretConfigured,
  secretInputs,
  onSecretInputChange,
  onSecretSave,
  onSecretClear,
  disabled,
  secretActionsDisabled,
  nameLabel,
  valueLabel,
  addLabel,
  removeLabel,
  enabledLabel,
  typeLabel,
  kindPlainLabel,
  kindSecretLabel,
  secretInputLabel,
  secretPlaceholder,
  secretSaveLabel,
  secretClearLabel,
  secretConfiguredLabel,
  secretNotConfiguredLabel,
}: EnvironmentVariableEditorProps) {
  const update = (index: number, patch: Partial<EnvironmentVariable>) => {
    onChange(rows.map((row, rowIndex) => (rowIndex === index ? { ...row, ...patch } : row)));
  };
  return (
    <div className="env-var-editor">
      <div className="env-var-header" aria-hidden="true">
        <span />
        <span>{nameLabel}</span>
        <span>{typeLabel}</span>
        <span />
      </div>
      <div className="env-var-rows">
        {rows.map((row, index) => {
          const isSecret = row.valueKind === 'secret';
          const configured = secretConfigured[row.key] === true;
          const secretValue = secretInputs[row.key] ?? '';
          return (
            <div
              className={isSecret ? 'env-var-row env-var-row-secret' : 'env-var-row'}
              key={`${index}-${row.key}`}
              data-env-var-index={index}
              data-env-var-kind={row.valueKind}
            >
              <div className="env-var-row-main">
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
                  disabled={disabled}
                  onChange={(event) => {
                    const nextKey = event.target.value;
                    if (isSecret && nextKey !== row.key) {
                      onSecretInputChange(row.key, '');
                    }
                    update(index, { key: nextKey });
                  }}
                />
                <select
                  className="env-var-kind"
                  aria-label={`${typeLabel} ${index + 1}`}
                  value={row.valueKind}
                  disabled={disabled}
                  onChange={(event) => {
                    const valueKind = event.target.value === 'secret' ? 'secret' : 'plain';
                    if (valueKind === 'secret') {
                      update(index, { valueKind, value: null, secretRef: null });
                    } else {
                      if (row.key !== '') onSecretInputChange(row.key, '');
                      update(index, { valueKind, value: '', secretRef: null });
                    }
                  }}
                >
                  <option value="plain">{kindPlainLabel}</option>
                  <option value="secret">{kindSecretLabel}</option>
                </select>
                <button
                  type="button"
                  className="icon-button kv-remove"
                  aria-label={`${removeLabel} ${index + 1}`}
                  disabled={disabled}
                  onClick={() => {
                    if (isSecret && row.key !== '') onSecretInputChange(row.key, '');
                    onChange(rows.filter((_, rowIndex) => rowIndex !== index));
                  }}
                >
                  <CloseIcon className="icon-sm" />
                </button>
              </div>
              {isSecret ? (
                <div className="env-var-secret-row">
                  <span className="env-var-lock" aria-hidden="true">
                    <LockIcon className="icon-sm" />
                  </span>
                  <input
                    type="password"
                    className="env-var-secret-input"
                    aria-label={`${secretInputLabel} ${row.key || index + 1}`}
                    placeholder={secretPlaceholder}
                    autoComplete="off"
                    value={secretValue}
                    disabled={disabled}
                    onChange={(event) => onSecretInputChange(row.key, event.target.value)}
                  />
                  <button
                    type="button"
                    className="outline-button small-button env-var-secret-save"
                    disabled={secretActionsDisabled || secretValue === ''}
                    onClick={() => onSecretSave(row.key)}
                  >
                    {secretSaveLabel}
                  </button>
                  <button
                    type="button"
                    className="outline-button small-button env-var-secret-clear"
                    disabled={secretActionsDisabled || !configured}
                    onClick={() => onSecretClear(row.key)}
                  >
                    {secretClearLabel}
                  </button>
                  <span
                    className={
                      configured ? 'env-var-secret-status is-configured' : 'env-var-secret-status'
                    }
                  >
                    {configured ? secretConfiguredLabel : secretNotConfiguredLabel}
                  </span>
                </div>
              ) : (
                <div className="env-var-plain-row">
                  <input
                    type="text"
                    className="kv-value"
                    value={row.value ?? ''}
                    placeholder={valueLabel}
                    aria-label={`${valueLabel} ${index + 1}`}
                    disabled={disabled}
                    onChange={(event) => update(index, { value: event.target.value })}
                  />
                </div>
              )}
            </div>
          );
        })}
      </div>
      <div className="env-var-actions">
        <button
          type="button"
          className="outline-button"
          disabled={disabled}
          onClick={() =>
            onChange([
              ...rows,
              {
                key: '',
                enabled: true,
                valueKind: 'plain',
                value: '',
                secretRef: null,
                secretConfigured: false,
              },
            ])
          }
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
  const [authConfigs, setAuthConfigs] = useState<AuthConfig[]>([]);
  const [authPanelOpen, setAuthPanelOpen] = useState(false);
  const [authBusy, setAuthBusy] = useState(false);
  const [newAuthName, setNewAuthName] = useState('');
  const [newAuthType, setNewAuthType] = useState<AuthType>('bearer');
  const [newAuthUsername, setNewAuthUsername] = useState('');
  const [newAuthApiKeyName, setNewAuthApiKeyName] = useState('');
  const [newAuthApiKeyLocation, setNewAuthApiKeyLocation] = useState<ApiKeyLocation>('header');
  const [editingAuthId, setEditingAuthId] = useState<string | null>(null);
  const [editAuthName, setEditAuthName] = useState('');
  const [editAuthUsername, setEditAuthUsername] = useState('');
  const [editAuthApiKeyName, setEditAuthApiKeyName] = useState('');
  const [editAuthApiKeyLocation, setEditAuthApiKeyLocation] = useState<ApiKeyLocation>('header');
  const [secretInputs, setSecretInputs] = useState<Record<string, string>>({});
  const [pendingAuthDeleteId, setPendingAuthDeleteId] = useState<string | null>(null);
  const [draft, setDraft] = useState<RequestDraft>(blankDraft);
  const [activeRequestId, setActiveRequestId] = useState<string | null>(null);
  const [dirty, setDirty] = useState(false);
  const [saving, setSaving] = useState(false);
  const [editorTab, setEditorTab] = useState<EditorTab>('headers');
  const [responseTab, setResponseTab] = useState<ResponseTab>('body');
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
  const authSeqRef = useRef(0);
  const authBusyRef = useRef(false);
  const authConfirmWasOpenRef = useRef(false);
  const authManageButtonRef = useRef<HTMLButtonElement | null>(null);
  const authDeleteTriggerRef = useRef<HTMLButtonElement | null>(null);
  const authConfirmCancelButtonRef = useRef<HTMLButtonElement | null>(null);
  const authConfirmAcceptButtonRef = useRef<HTMLButtonElement | null>(null);
  const authCreateInputRef = useRef<HTMLInputElement | null>(null);
  const historyAnnouncementsRef = useRef<Set<string>>(new Set());

  const t = (key: MessageKey) => translate(language, key);
  const desktopReady = health.state === 'ready';
  const executionRunning = execution !== null && !isTerminalPhase(execution.phase);
  const confirming = toasts.some((toast) => toast.key === 'confirm');
  const envConfirming = toasts.some((toast) => toast.key === 'env-confirm');
  const authConfirming = toasts.some((toast) => toast.key === 'auth-confirm');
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
      case 'ENVIRONMENT_NOT_FOUND':
        return t('environmentNotFound');
      case 'VARIABLE_UNRESOLVED':
        return error.message.length > 0 ? error.message : t('variableUnresolved');
      case 'AUTH_NOT_FOUND':
        return t('authNotFound');
      case 'KEYCHAIN_UNAVAILABLE':
        return t('keychainUnavailable');
      case 'SECRET_NOT_FOUND':
        return t('secretNotFound');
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
          'response-format',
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

  const applyAuthList = useCallback((list: AuthListResponse) => {
    authSeqRef.current += 1;
    setAuthConfigs(list.authConfigs);
  }, []);

  const loadAuthList = useCallback(async (): Promise<void> => {
    const seq = ++authSeqRef.current;
    try {
      const list = await desktopClient.authList();
      if (seq !== authSeqRef.current) return;
      setAuthConfigs(list.authConfigs);
      dismissToastKey('auth');
    } catch (error) {
      if (seq !== authSeqRef.current) return;
      pushToast({
        key: 'auth',
        tone: 'error',
        message: { kind: 'api', key: 'authLoadError', error: toApiError(error) },
      });
    }
  }, [dismissToastKey, pushToast]);

  const loadInitialWorkspace = useCallback(async () => {
    setWorkspaceLoading(true);
    const seq = ++workspaceSeqRef.current;
    try {
      const view = await desktopClient.workspaceOpen();
      if (seq !== workspaceSeqRef.current) return;
      setWorkspace(view);
      dismissToastKey('workspace');
      await loadEnvironments();
      if (seq !== workspaceSeqRef.current) return;
      await loadAuthList();
      if (seq !== workspaceSeqRef.current) return;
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
  }, [dismissToastKey, loadAuthList, loadEnvironments, loadHistory, loadRequestById, pushToast]);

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
    if (authPanelOpen && authConfigs.length === 0) {
      authCreateInputRef.current?.focus();
    }
  }, [authConfigs.length, authPanelOpen]);

  // Delete-auth confirmation follows the same safe-default focus contract as the environment
  // and conflict confirms: focus "cancel" on open, restore focus to the delete trigger on close.
  useEffect(() => {
    if (authConfirming) {
      authConfirmWasOpenRef.current = true;
      authConfirmCancelButtonRef.current?.focus();
      return;
    }
    if (authConfirmWasOpenRef.current) {
      authConfirmWasOpenRef.current = false;
      authDeleteTriggerRef.current?.focus();
    }
  }, [authConfirming]);

  useEffect(() => {
    if (!authConfirming) return;
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        event.preventDefault();
        setPendingAuthDeleteId(null);
        dismissToastKey('auth-confirm');
      }
    };
    document.addEventListener('keydown', handleKeyDown);
    return () => document.removeEventListener('keydown', handleKeyDown);
  }, [authConfirming, dismissToastKey]);

  const handleAuthConfirmDialogKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key !== 'Tab') return;
    const cancel = authConfirmCancelButtonRef.current;
    const accept = authConfirmAcceptButtonRef.current;
    if (cancel === null || accept === null) return;
    event.preventDefault();
    if (document.activeElement === cancel) {
      accept.focus();
    } else {
      cancel.focus();
    }
  };

  const handleAuthPanelKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (event.key === 'Escape' && !authConfirming) {
      setAuthPanelOpen(false);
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
      'response-format',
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
    setResponseView('raw');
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

  const authTypeLabel = (authType: AuthType): string => {
    switch (authType) {
      case 'bearer':
        return t('authTypeBearer');
      case 'basic':
        return t('authTypeBasic');
      case 'apiKey':
        return t('authTypeApiKey');
    }
  };

  const toggleAuthPanel = () => {
    if (!authPanelOpen) setEnvironmentPanelOpen(false);
    setAuthPanelOpen(!authPanelOpen);
  };

  const resetNewAuthForm = () => {
    setNewAuthName('');
    setNewAuthType('bearer');
    setNewAuthUsername('');
    setNewAuthApiKeyName('');
    setNewAuthApiKeyLocation('header');
  };

  const handleCreateAuth = async () => {
    if (!desktopReady || authBusyRef.current) return;
    const name = newAuthName.trim();
    if (name === '') return;
    authBusyRef.current = true;
    setAuthBusy(true);
    dismissToastKey('auth');
    try {
      const list = await desktopClient.authCreate({
        name,
        type: newAuthType,
        username: newAuthType === 'basic' ? newAuthUsername : null,
        apiKeyName: newAuthType === 'apiKey' ? newAuthApiKeyName : null,
        apiKeyLocation: newAuthType === 'apiKey' ? newAuthApiKeyLocation : null,
      });
      applyAuthList(list);
      resetNewAuthForm();
      pushToast({
        key: 'auth',
        tone: 'success',
        message: { kind: 'plain', key: 'authCreated' },
      });
    } catch (error) {
      const apiError = toApiError(error);
      if (apiError.fieldErrors.length > 0) {
        pushToast({ key: 'auth', tone: 'error', message: { kind: 'fields', error: apiError } });
      } else {
        pushToast({
          key: 'auth',
          tone: 'error',
          message: { kind: 'api', key: 'authCreateFailed', error: apiError },
        });
      }
    } finally {
      authBusyRef.current = false;
      setAuthBusy(false);
    }
  };

  const beginEditAuth = (auth: AuthConfig) => {
    setEditingAuthId(auth.id);
    setEditAuthName(auth.name);
    setEditAuthUsername(auth.username ?? '');
    setEditAuthApiKeyName(auth.apiKeyName ?? '');
    setEditAuthApiKeyLocation(auth.apiKeyLocation ?? 'header');
    dismissToastKey('auth');
  };

  const handleAuthUpdate = async (auth: AuthConfig) => {
    if (!desktopReady || authBusyRef.current) return;
    const name = editAuthName.trim();
    if (name === '') return;
    authBusyRef.current = true;
    setAuthBusy(true);
    dismissToastKey('auth');
    try {
      const list = await desktopClient.authUpdate({
        authId: auth.id,
        name,
        type: auth.type,
        username: auth.type === 'basic' ? editAuthUsername : null,
        apiKeyName: auth.type === 'apiKey' ? editAuthApiKeyName : null,
        apiKeyLocation: auth.type === 'apiKey' ? editAuthApiKeyLocation : null,
        baseRevision: auth.revision,
      });
      applyAuthList(list);
      setEditingAuthId(null);
      pushToast({
        key: 'auth',
        tone: 'success',
        message: { kind: 'plain', key: 'authSaved' },
      });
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
    } finally {
      authBusyRef.current = false;
      setAuthBusy(false);
    }
  };

  const updateSecretInput = (authId: string, value: string) => {
    setSecretInputs((current) => ({ ...current, [authId]: value }));
  };

  const clearSecretInput = (authId: string) => {
    setSecretInputs((current) => {
      const next = { ...current };
      delete next[authId];
      return next;
    });
  };

  const handleAuthSecretSave = async (auth: AuthConfig) => {
    if (!desktopReady || authBusyRef.current) return;
    const value = secretInputs[auth.id] ?? '';
    if (value === '') return;
    authBusyRef.current = true;
    setAuthBusy(true);
    dismissToastKey('auth');
    try {
      const list = await desktopClient.authSetSecret({ authId: auth.id, value });
      applyAuthList(list);
      clearSecretInput(auth.id);
      pushToast({
        key: 'auth',
        tone: 'success',
        message: { kind: 'plain', key: 'authSecretSaved' },
      });
    } catch (error) {
      const apiError = toApiError(error);
      if (apiError.fieldErrors.length > 0) {
        pushToast({ key: 'auth', tone: 'error', message: { kind: 'fields', error: apiError } });
      } else {
        pushToast({
          key: 'auth',
          tone: 'error',
          message: { kind: 'api', key: 'authSecretSaveFailed', error: apiError },
        });
      }
    } finally {
      authBusyRef.current = false;
      setAuthBusy(false);
    }
  };

  const handleAuthSecretClear = async (auth: AuthConfig) => {
    if (!desktopReady || authBusyRef.current || !auth.secretConfigured) return;
    authBusyRef.current = true;
    setAuthBusy(true);
    dismissToastKey('auth');
    try {
      const list = await desktopClient.authClearSecret({ authId: auth.id });
      applyAuthList(list);
      clearSecretInput(auth.id);
      pushToast({
        key: 'auth',
        tone: 'success',
        message: { kind: 'plain', key: 'authSecretCleared' },
      });
    } catch (error) {
      pushToast({
        key: 'auth',
        tone: 'error',
        message: { kind: 'api', key: 'authSecretClearFailed', error: toApiError(error) },
      });
    } finally {
      authBusyRef.current = false;
      setAuthBusy(false);
    }
  };

  const handleAuthDeleteRequest = (auth: AuthConfig) => {
    if (!desktopReady || authBusyRef.current) return;
    setPendingAuthDeleteId(auth.id);
    pushToast({
      key: 'auth-confirm',
      tone: 'warning',
      message: { kind: 'authDeleteConfirm', name: auth.name },
      interactive: true,
    });
  };

  const handleAuthConfirmCancel = () => {
    setPendingAuthDeleteId(null);
    dismissToastKey('auth-confirm');
  };

  const handleAuthConfirmAccept = () => {
    const authId = pendingAuthDeleteId;
    setPendingAuthDeleteId(null);
    dismissToastKey('auth-confirm');
    if (authId === null || !desktopReady || authBusyRef.current) return;
    authBusyRef.current = true;
    setAuthBusy(true);
    void (async () => {
      try {
        const list = await desktopClient.authDelete({ authId });
        applyAuthList(list);
        clearSecretInput(authId);
        if (editingAuthId === authId) {
          setEditingAuthId(null);
        }
        if (draft.authRef === authId) {
          updateDraft((current) => ({ ...current, authRef: null }));
        }
        pushToast({
          key: 'auth',
          tone: 'success',
          message: { kind: 'plain', key: 'authDeleted' },
        });
      } catch (error) {
        pushToast({
          key: 'auth',
          tone: 'error',
          message: { kind: 'api', key: 'authDeleteFailed', error: toApiError(error) },
        });
      } finally {
        authBusyRef.current = false;
        setAuthBusy(false);
        authManageButtonRef.current?.focus();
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
    const contextAtStart = draftContextRef.current;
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
    historyDetail !== null ? historyDetail.bodyText : (execution?.preview ?? '');
  const historyBodyReady =
    historyDetail !== null &&
    !historyDetail.loading &&
    historyDetail.error === null &&
    historyDetail.item.hasBody;
  const canFormatResponseBody =
    responseTab === 'body' &&
    activeResponseText.length > 0 &&
    (historyDetail !== null
      ? historyBodyReady && looksLikeJsonBody(historyDetail.bodyText)
      : execution !== null &&
        isTerminalPhase(execution.phase) &&
        isJsonContentType(responseContentType(execution.headers)));
  const formattedResponse =
    canFormatResponseBody && responseView === 'formatted'
      ? formatJsonText(activeResponseText)
      : null;
  const responseViewActive: ResponseView =
    responseView === 'formatted' && formattedResponse !== null && formattedResponse.ok
      ? 'formatted'
      : 'raw';
  const displayedResponseText =
    responseViewActive === 'formatted' && formattedResponse !== null && formattedResponse.ok
      ? formattedResponse.formatted
      : activeResponseText;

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
        <pre className="response-body" data-response-view={responseViewActive}>
          {highlightedBody ?? displayedResponseText}
        </pre>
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
          <pre className="response-body" data-response-view={responseViewActive}>
            {highlightedBody ?? displayedResponseText}
          </pre>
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
              d="M8.5 4H6.5C5.39543 4 4.5 4.89543 4.5 6V9.5C4.5 10.6046 3.60457 11.5 2.5 11.5C3.60457 11.5 4.5 12.3954 4.5 13.5V17C4.5 18.1046 5.39543 19 6.5 19H8.5"
              stroke="#E4E4E7"
              strokeWidth="2"
              strokeLinecap="square"
              strokeLinejoin="miter"
            />
            <path
              d="M15.5 4H17.5C18.6046 4 19.5 4.89543 19.5 6V9.5C19.5 10.6046 20.3954 11.5 21.5 11.5C20.3954 11.5 19.5 12.3954 19.5 13.5V17C19.5 18.1046 18.6046 19 17.5 19H15.5"
              stroke="#E4E4E7"
              strokeWidth="2"
              strokeLinecap="square"
              strokeLinejoin="miter"
            />
            <path
              d="M13 5.5L8.5 12.5H12L11 18.5L15.5 11.5H12L13 5.5Z"
              fill="var(--brand-accent, #F97316)"
            />
          </svg>
          <span>{t('appName')}</span>
          <small>{t('edition')}</small>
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
                onClick={() => {
                  setAuthPanelOpen(false);
                  setEnvironmentPanelOpen(true);
                }}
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
                onClick={() => {
                  setAuthPanelOpen(false);
                  setEnvironmentPanelOpen((open) => !open);
                }}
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
            <div className="request-auth-controls">
              <label className="select-control request-auth-control">
                <span>{t('auth')}</span>
                <select
                  aria-label={t('requestAuth')}
                  value={draft.authRef ?? ''}
                  disabled={!desktopReady}
                  onChange={(event) =>
                    updateDraft((current) => ({
                      ...current,
                      authRef: event.target.value === '' ? null : event.target.value,
                    }))
                  }
                >
                  <option value="">{t('authNone')}</option>
                  {authConfigs.map((auth) => (
                    <option key={auth.id} value={auth.id}>
                      {auth.name}
                    </option>
                  ))}
                </select>
              </label>
              <button
                type="button"
                ref={authManageButtonRef}
                className="outline-button small-button auth-manage-button"
                disabled={!desktopReady}
                aria-expanded={authPanelOpen}
                aria-controls="auth-panel"
                onClick={toggleAuthPanel}
              >
                {t('authManage')}
              </button>
            </div>
          </div>
          {authPanelOpen ? (
            <div
              id="auth-panel"
              className="auth-panel"
              role="dialog"
              aria-label={t('authPanelTitle')}
              onKeyDown={handleAuthPanelKeyDown}
            >
              <div className="auth-panel-header">
                <strong>{t('authPanelTitle')}</strong>
                <button
                  type="button"
                  className="icon-button auth-panel-close"
                  aria-label={t('authPanelClose')}
                  title={t('authPanelClose')}
                  onClick={() => setAuthPanelOpen(false)}
                >
                  <CloseIcon className="icon-md" />
                </button>
              </div>
              <form
                className="auth-create"
                onSubmit={(event) => {
                  event.preventDefault();
                  void handleCreateAuth();
                }}
              >
                <div className="auth-create-row">
                  <label className="environment-field auth-name-field">
                    <span>{t('authCreateName')}</span>
                    <input
                      ref={authCreateInputRef}
                      type="text"
                      aria-label={t('authCreateName')}
                      placeholder={t('authCreatePlaceholder')}
                      value={newAuthName}
                      disabled={!desktopReady || authBusy}
                      onChange={(event) => setNewAuthName(event.target.value)}
                    />
                  </label>
                  <label className="environment-field auth-type-field">
                    <span>{t('authType')}</span>
                    <select
                      aria-label={t('authType')}
                      value={newAuthType}
                      disabled={!desktopReady || authBusy}
                      onChange={(event) => setNewAuthType(event.target.value as AuthType)}
                    >
                      <option value="bearer">{t('authTypeBearer')}</option>
                      <option value="basic">{t('authTypeBasic')}</option>
                      <option value="apiKey">{t('authTypeApiKey')}</option>
                    </select>
                  </label>
                </div>
                {newAuthType === 'basic' ? (
                  <label className="environment-field">
                    <span>{t('authUsername')}</span>
                    <input
                      type="text"
                      aria-label={t('authUsername')}
                      value={newAuthUsername}
                      disabled={!desktopReady || authBusy}
                      onChange={(event) => setNewAuthUsername(event.target.value)}
                    />
                  </label>
                ) : null}
                {newAuthType === 'apiKey' ? (
                  <div className="auth-create-row">
                    <label className="environment-field">
                      <span>{t('authApiKeyName')}</span>
                      <input
                        type="text"
                        aria-label={t('authApiKeyName')}
                        placeholder={newAuthApiKeyLocation === 'header' ? 'X-Api-Key' : 'api_key'}
                        value={newAuthApiKeyName}
                        disabled={!desktopReady || authBusy}
                        onChange={(event) => setNewAuthApiKeyName(event.target.value)}
                      />
                    </label>
                    <label className="environment-field">
                      <span>{t('authApiKeyLocation')}</span>
                      <select
                        aria-label={t('authApiKeyLocation')}
                        value={newAuthApiKeyLocation}
                        disabled={!desktopReady || authBusy}
                        onChange={(event) =>
                          setNewAuthApiKeyLocation(event.target.value as ApiKeyLocation)
                        }
                      >
                        <option value="header">{t('authApiKeyHeader')}</option>
                        <option value="query">{t('authApiKeyQuery')}</option>
                      </select>
                    </label>
                  </div>
                ) : null}
                <div className="auth-create-actions">
                  <button
                    type="submit"
                    className="outline-button small-button auth-create-button"
                    disabled={!desktopReady || authBusy || newAuthName.trim() === ''}
                  >
                    {t('authCreateAction')}
                  </button>
                </div>
              </form>
              {authConfigs.length === 0 ? (
                <div className="environment-empty">
                  <strong>{t('authEmptyTitle')}</strong>
                  <p>{t('authEmptyHint')}</p>
                </div>
              ) : (
                <div className="auth-list">
                  {authConfigs.map((auth) => (
                    <div className="auth-item" key={auth.id} data-auth-id={auth.id}>
                      {editingAuthId === auth.id ? (
                        <form
                          className="auth-edit-form"
                          onSubmit={(event) => {
                            event.preventDefault();
                            void handleAuthUpdate(auth);
                          }}
                        >
                          <div className="auth-edit-row">
                            <label className="environment-field">
                              <span>{t('authName')}</span>
                              <input
                                type="text"
                                aria-label={t('authName')}
                                value={editAuthName}
                                disabled={authBusy}
                                onChange={(event) => setEditAuthName(event.target.value)}
                              />
                            </label>
                            {auth.type === 'basic' ? (
                              <label className="environment-field">
                                <span>{t('authUsername')}</span>
                                <input
                                  type="text"
                                  aria-label={t('authUsername')}
                                  value={editAuthUsername}
                                  disabled={authBusy}
                                  onChange={(event) => setEditAuthUsername(event.target.value)}
                                />
                              </label>
                            ) : null}
                            {auth.type === 'apiKey' ? (
                              <>
                                <label className="environment-field">
                                  <span>{t('authApiKeyName')}</span>
                                  <input
                                    type="text"
                                    aria-label={t('authApiKeyName')}
                                    value={editAuthApiKeyName}
                                    disabled={authBusy}
                                    onChange={(event) => setEditAuthApiKeyName(event.target.value)}
                                  />
                                </label>
                                <label className="environment-field">
                                  <span>{t('authApiKeyLocation')}</span>
                                  <select
                                    aria-label={t('authApiKeyLocation')}
                                    value={editAuthApiKeyLocation}
                                    disabled={authBusy}
                                    onChange={(event) =>
                                      setEditAuthApiKeyLocation(
                                        event.target.value as ApiKeyLocation,
                                      )
                                    }
                                  >
                                    <option value="header">{t('authApiKeyHeader')}</option>
                                    <option value="query">{t('authApiKeyQuery')}</option>
                                  </select>
                                </label>
                              </>
                            ) : null}
                          </div>
                          <div className="auth-item-actions">
                            <span className="auth-type-badge">{authTypeLabel(auth.type)}</span>
                            <button
                              type="submit"
                              className="outline-button small-button auth-edit-save-button"
                              disabled={authBusy || editAuthName.trim() === ''}
                            >
                              {t('authSave')}
                            </button>
                            <button
                              type="button"
                              className="outline-button small-button auth-edit-cancel-button"
                              disabled={authBusy}
                              onClick={() => setEditingAuthId(null)}
                            >
                              {t('authCancel')}
                            </button>
                          </div>
                        </form>
                      ) : (
                        <div className="auth-item-header">
                          <span className="auth-item-name" title={auth.name}>
                            {auth.name}
                          </span>
                          <span className="auth-type-badge">{authTypeLabel(auth.type)}</span>
                          <span
                            className={
                              auth.secretConfigured
                                ? 'auth-secret-status is-configured'
                                : 'auth-secret-status'
                            }
                          >
                            {t(
                              auth.secretConfigured
                                ? 'authSecretConfigured'
                                : 'authSecretNotConfigured',
                            )}
                          </span>
                          <div className="auth-item-actions">
                            <button
                              type="button"
                              className="outline-button small-button auth-edit-button"
                              disabled={!desktopReady || authBusy}
                              onClick={() => beginEditAuth(auth)}
                            >
                              {t('authEdit')}
                            </button>
                            <button
                              type="button"
                              className="outline-button small-button toast-danger-action auth-delete-button"
                              disabled={!desktopReady || authBusy}
                              onClick={(event) => {
                                authDeleteTriggerRef.current = event.currentTarget;
                                handleAuthDeleteRequest(auth);
                              }}
                            >
                              {t('authDelete')}
                            </button>
                          </div>
                        </div>
                      )}
                      <form
                        className="auth-secret-form"
                        onSubmit={(event) => {
                          event.preventDefault();
                          void handleAuthSecretSave(auth);
                        }}
                      >
                        <input
                          type="password"
                          aria-label={`${t('authSecretInput')} ${auth.name}`}
                          placeholder={t('authSecretPlaceholder')}
                          autoComplete="off"
                          value={secretInputs[auth.id] ?? ''}
                          disabled={!desktopReady || authBusy}
                          onChange={(event) => updateSecretInput(auth.id, event.target.value)}
                        />
                        <button
                          type="submit"
                          className="outline-button small-button auth-secret-save-button"
                          disabled={
                            !desktopReady || authBusy || (secretInputs[auth.id] ?? '') === ''
                          }
                        >
                          {t('authSecretSave')}
                        </button>
                        <button
                          type="button"
                          className="outline-button small-button auth-secret-clear-button"
                          disabled={!desktopReady || authBusy || !auth.secretConfigured}
                          onClick={() => void handleAuthSecretClear(auth)}
                        >
                          {t('authSecretClear')}
                        </button>
                      </form>
                    </div>
                  ))}
                </div>
              )}
              <p className="auth-hint">{t('authSecretHint')}</p>
            </div>
          ) : null}
          <div
            className={
              editorTab === 'body' && draft.bodyKind === 'formUrlEncoded'
                ? 'request-pane request-pane-form'
                : 'request-pane'
            }
          >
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
                  <option value="PUT">PUT</option>
                  <option value="DELETE">DELETE</option>
                  <option value="PATCH">PATCH</option>
                  <option value="HEAD">HEAD</option>
                  <option value="OPTIONS">OPTIONS</option>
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
                      <option value="formUrlEncoded">{t('bodyForm')}</option>
                    </select>
                  </label>
                  {draft.bodyKind === 'formUrlEncoded' ? (
                    <div className="body-form-fields">
                      <KeyValueEditor
                        rows={draft.formFields}
                        onChange={(rows) =>
                          updateDraft((current) => ({ ...current, formFields: rows }))
                        }
                        nameLabel={t('formFieldName')}
                        valueLabel={t('formFieldValue')}
                        addLabel={t('addFormField')}
                        removeLabel={t('removeRow')}
                        enabledLabel={t('enabled')}
                      />
                    </div>
                  ) : (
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
                  )}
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
                    <span
                      className={`http-status-value tone-${toneForHttpStatus(summary.httpStatus)}`}
                    >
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
            <div className="response-tabs-bar">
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
              {canFormatResponseBody ? (
                <fieldset className="response-view-toggle" aria-label={t('responseViewMode')}>
                  <button
                    type="button"
                    className="view-toggle-button"
                    aria-pressed={responseViewActive === 'raw'}
                    onClick={() => handleResponseViewChange('raw')}
                  >
                    {t('responseRaw')}
                  </button>
                  <button
                    type="button"
                    className="view-toggle-button"
                    aria-pressed={responseViewActive === 'formatted'}
                    onClick={() => handleResponseViewChange('formatted')}
                  >
                    {t('responseFormatted')}
                  </button>
                </fieldset>
              ) : null}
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
        onEnvConfirmCancel={handleEnvConfirmCancel}
        onEnvConfirmAccept={handleEnvConfirmAccept}
        onEnvConfirmKeyDown={handleEnvConfirmDialogKeyDown}
        onAuthConfirmCancel={handleAuthConfirmCancel}
        onAuthConfirmAccept={handleAuthConfirmAccept}
        onAuthConfirmKeyDown={handleAuthConfirmDialogKeyDown}
        reloadButtonRef={conflictReloadButtonRef}
        keepButtonRef={conflictKeepButtonRef}
        acceptButtonRef={conflictConfirmButtonRef}
        envCancelButtonRef={envConfirmCancelButtonRef}
        envAcceptButtonRef={envConfirmAcceptButtonRef}
        authCancelButtonRef={authConfirmCancelButtonRef}
        authAcceptButtonRef={authConfirmAcceptButtonRef}
        reloadActionVisible={reloadActionVisible}
      />
    </div>
  );
}
