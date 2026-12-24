import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import {
  type ApiError,
  type AuthConfig,
  type AuthListResponse,
  type CancelResponse,
  type EnvironmentListResponse,
  type ExecuteResponse,
  type ExecutionEvent,
  type HistoryItem,
  IPC_CONTRACT_VERSION,
  type RequestDefinition,
  type RequestDraft,
  type WorkspaceOpenResponse,
} from './contract/generated';

vi.mock('./contract/client', () => ({
  desktopClient: {
    healthCheck: vi.fn(),
    workspaceOpen: vi.fn(),
    requestLoad: vi.fn(),
    requestSave: vi.fn(),
    requestExecute: vi.fn(),
    requestCancel: vi.fn(),
    historyList: vi.fn(),
    executionReadBody: vi.fn(),
    environmentList: vi.fn(),
    environmentCreate: vi.fn(),
    environmentUpdate: vi.fn(),
    environmentDelete: vi.fn(),
    environmentSetActive: vi.fn(),
    environmentSetSecret: vi.fn(),
    environmentClearSecret: vi.fn(),
    authList: vi.fn(),
    authCreate: vi.fn(),
    authUpdate: vi.fn(),
    authDelete: vi.fn(),
    authSetSecret: vi.fn(),
    authClearSecret: vi.fn(),
    collectionCreate: vi.fn(),
    collectionUpdate: vi.fn(),
    collectionDelete: vi.fn(),
    folderCreate: vi.fn(),
    folderUpdate: vi.fn(),
    folderDelete: vi.fn(),
    treeMove: vi.fn(),
    requestDelete: vi.fn(),
    exampleList: vi.fn(),
    exampleLoad: vi.fn(),
    exampleSave: vi.fn(),
    exampleDelete: vi.fn(),
  },
  createEventChannel: vi.fn(),
}));

const healthOk = {
  status: 'ready' as const,
  contractVersion: IPC_CONTRACT_VERSION,
  timestamp: '2026-12-21T00:00:00Z',
};

const baseDefinition: RequestDefinition = {
  formatVersion: 1,
  id: 'req-1',
  revision: 'rev-1',
  method: 'GET',
  url: 'http://127.0.0.1:8787/ok',
  query: [],
  headers: [{ key: 'Accept', value: 'application/json', enabled: true }],
  bodyKind: 'none',
  body: '',
  formFields: [],
  preRequestScript: null,
  postResponseScript: null,
  timeoutMs: '30000',
  authRef: null,
  pathParams: [],
  multipartFields: [],
  bodyFileName: null,
  graphqlVariables: '',
  graphqlOperationName: null,
  variables: [],
};

const baseWorkspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-1',
  workspaceName: 'Local Workspace',
  formatVersion: 1,
  collections: [
    {
      id: 'col-default',
      name: 'Default',
      revision: null,
      nodes: [{ kind: 'request', requestId: 'req-1' }],
      requestIds: ['req-1'],
    },
  ],
  requests: [{ id: 'req-1', method: 'GET', url: 'http://127.0.0.1:8787/ok', revision: 'rev-1' }],
};

const baseEnvironmentList: EnvironmentListResponse = {
  environments: [
    {
      id: 'env-default',
      name: 'Default',
      revision: 'env-rev-1',
      variables: [
        {
          key: 'host',
          enabled: true,
          valueKind: 'plain' as const,
          value: '127.0.0.1',
          secretRef: null,
          secretConfigured: false,
        },
      ],
    },
  ],
  activeEnvironmentId: 'env-default',
};
const baseAuthList: AuthListResponse = { authConfigs: [] };
function apiError(code: string, message = 'error'): ApiError {
  return { code, message, retryable: false, fieldErrors: [], details: null };
}

interface Deferred<T> {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (reason?: unknown) => void;
}

function deferred<T>(): Deferred<T> {
  let resolve: (value: T) => void = () => undefined;
  let reject: (reason?: unknown) => void = () => undefined;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

interface DeferredExecuteCall {
  params: { draft: RequestDraft };
  onEvent: (event: ExecutionEvent) => void;
  resolve: (value: ExecuteResponse) => void;
  reject: (reason?: unknown) => void;
}

function mockDeferredExecute(): DeferredExecuteCall[] {
  const calls: DeferredExecuteCall[] = [];
  vi.mocked(desktopClient.requestExecute).mockImplementation((params, onEvent) => {
    let resolve: (value: ExecuteResponse) => void = () => undefined;
    let reject: (reason?: unknown) => void = () => undefined;
    const promise = new Promise<ExecuteResponse>((res, rej) => {
      resolve = res;
      reject = rej;
    });
    calls.push({ params, onEvent, resolve, reject });
    return promise;
  });
  return calls;
}

const timestamp = '2026-12-21T00:00:00Z';

function startedEvent(executionId: string, sequence: number): ExecutionEvent {
  return { type: 'started', executionId, sequence: String(sequence), timestamp };
}

function completedEvent(executionId: string, sequence: number, statusCode: number): ExecutionEvent {
  return {
    type: 'completed',
    executionId,
    sequence: String(sequence),
    timestamp,
    statusCode,
    durationMs: '12',
    bodySizeBytes: '0',
    previewTruncated: false,
    previewInvalidUtf8: false,
  };
}

function cancelledEvent(executionId: string, sequence: number): ExecutionEvent {
  return {
    type: 'cancelled',
    executionId,
    sequence: String(sequence),
    timestamp,
    durationMs: '5',
    bodySizeBytes: '0',
    httpStatus: null,
    previewTruncated: false,
    previewInvalidUtf8: false,
  };
}

function previewEvent(executionId: string, sequence: number, text: string): ExecutionEvent {
  return {
    type: 'preview',
    executionId,
    sequence: String(sequence),
    timestamp,
    text,
    truncated: false,
    invalidUtf8: false,
  };
}

function responsePane(): HTMLElement {
  const pane = document.querySelector('.response-pane');
  if (!(pane instanceof HTMLElement)) throw new Error('missing response pane');
  return pane;
}

function healthStatus(): HTMLElement {
  const element = document.querySelector('.status-health');
  if (!(element instanceof HTMLElement)) throw new Error('missing status health');
  return element;
}

function toastElement(key: string): HTMLElement | null {
  const element = document.querySelector(`.toast[data-toast-key="${key}"]`);
  return element instanceof HTMLElement ? element : null;
}

function toastElements(): HTMLElement[] {
  return Array.from(document.querySelectorAll('.toast')).filter(
    (element): element is HTMLElement => element instanceof HTMLElement,
  );
}

async function flushMicrotasks(rounds = 12): Promise<void> {
  for (let index = 0; index < rounds; index += 1) {
    await act(async () => {
      await Promise.resolve();
    });
  }
}

function hasInlinePromptElement(): boolean {
  return (
    document.querySelector(
      '.notice, .error-banner, .info-banner, .warn-banner, .field-error-banner, .field-errors, .conflict-confirm, .sidebar-note.error-text',
    ) !== null
  );
}

async function renderLoaded(expectedUrl = 'http://127.0.0.1:8787/ok') {
  render(<App />);
  await waitFor(() => expect(healthStatus().textContent).toContain('已连接'));
  await waitFor(() =>
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(expectedUrl),
  );
}

describe('M0-002 workbench', () => {
  beforeEach(() => {
    vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(baseWorkspace);
    vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestExecute).mockReset().mockResolvedValue({
      executionId: 'exec-1',
    });
    vi.mocked(desktopClient.requestCancel).mockReset().mockResolvedValue({
      executionId: 'exec-1',
      outcome: 'requested',
    });
    vi.mocked(desktopClient.historyList)
      .mockReset()
      .mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.executionReadBody).mockReset();
    vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentCreate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentUpdate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentDelete).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetActive)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentClearSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.authList).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authCreate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authUpdate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authDelete).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authSetSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authClearSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.collectionCreate).mockReset();
    vi.mocked(desktopClient.collectionUpdate).mockReset();
    vi.mocked(desktopClient.collectionDelete).mockReset();
    vi.mocked(desktopClient.folderCreate).mockReset();
    vi.mocked(desktopClient.folderUpdate).mockReset();
    vi.mocked(desktopClient.folderDelete).mockReset();
    vi.mocked(desktopClient.treeMove).mockReset();
    vi.mocked(desktopClient.requestDelete).mockReset();
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: {},
    });
  });

  afterEach(() => {
    vi.useRealTimers();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('loads workspace and saved request, then marks edits dirty and saves with baseRevision', async () => {
    const saved: RequestDefinition = {
      ...baseDefinition,
      revision: 'rev-2',
      url: 'http://127.0.0.1:8787/echo?x=1',
    };
    vi.mocked(desktopClient.requestSave).mockResolvedValueOnce(saved);
    await renderLoaded();
    expect(screen.getByText('Local Workspace')).toBeTruthy();
    expect(screen.getByText(`契约版本 ${IPC_CONTRACT_VERSION}`)).toBeTruthy();
    expect((screen.getByRole('button', { name: '保存' }) as HTMLButtonElement).disabled).toBe(true);
    expect(screen.getByText('已保存')).toBeTruthy();

    const urlInput = screen.getByLabelText('请求 URL');
    fireEvent.change(urlInput, { target: { value: 'http://127.0.0.1:8787/echo?x=1' } });
    expect(screen.getByText('未保存')).toBeTruthy();
    expect((screen.getByRole('button', { name: '保存' }) as HTMLButtonElement).disabled).toBe(
      false,
    );
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(desktopClient.requestSave).toHaveBeenCalledWith({
        draft: expect.objectContaining({
          id: 'req-1',
          baseRevision: 'rev-1',
          url: 'http://127.0.0.1:8787/echo?x=1',
        }),
      }),
    );
    await waitFor(() => expect(screen.getByText('已保存')).toBeTruthy());
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(2));
  });

  it('creates a new request draft and saves it with null id and baseRevision', async () => {
    const created: RequestDefinition = {
      ...baseDefinition,
      id: 'req-2',
      revision: 'rev-new',
      method: 'POST',
      url: '',
      bodyKind: 'json',
      body: '{"hello":"world"}',
    };
    vi.mocked(desktopClient.requestSave).mockResolvedValueOnce(created);
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '新建' }));
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe('');
    fireEvent.change(screen.getByLabelText('方法'), { target: { value: 'POST' } });
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/echo' },
    });
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'json' } });
    fireEvent.change(screen.getByLabelText('正文内容'), {
      target: { value: '{"hello":"world"}' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(desktopClient.requestSave).toHaveBeenCalledWith({
        draft: expect.objectContaining({
          id: null,
          baseRevision: null,
          method: 'POST',
          bodyKind: 'json',
          body: '{"hello":"world"}',
        }),
      }),
    );
  });

  it('keeps the draft dirty and shows a conflict, requiring explicit confirmation to reload', async () => {
    const conflict: ApiError = {
      code: 'SAVE_CONFLICT',
      message: 'conflict',
      retryable: false,
      fieldErrors: [],
      details: { currentRevision: 'rev-other' },
    };
    vi.mocked(desktopClient.requestSave).mockRejectedValueOnce(conflict);
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/stale' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(screen.getByText(/保存冲突/)).toBeTruthy());
    expect(screen.getByText('未保存')).toBeTruthy();
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/stale',
    );
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(1);

    // First click must not discard the draft; it only opens the confirmation choice.
    fireEvent.click(screen.getByRole('button', { name: '重新加载最新版本' }));
    expect(screen.getByRole('alertdialog')).toBeTruthy();
    expect(screen.getByText(/重新加载会丢弃当前未保存草稿/)).toBeTruthy();
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(1);
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/stale',
    );
    expect(screen.getByText('未保存')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: '保留草稿（取消重新加载）' }));
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(1);
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/stale',
    );
    expect(screen.getByText('未保存')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: '重新加载最新版本' }));
    fireEvent.click(screen.getByRole('button', { name: '确认重新加载（丢弃草稿）' }));
    await waitFor(() => expect(desktopClient.requestLoad).toHaveBeenCalledTimes(2));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/ok',
      ),
    );
    expect(screen.getByText('已保存')).toBeTruthy();
  });

  it('keeps edits made while a save is pending and advances baseRevision for the next save', async () => {
    const pendingSave = deferred<RequestDefinition>();
    const firstSaved: RequestDefinition = {
      ...baseDefinition,
      revision: 'rev-2',
      url: 'http://127.0.0.1:8787/echo?old=1',
    };
    const secondSaved: RequestDefinition = {
      ...baseDefinition,
      revision: 'rev-3',
      url: 'http://127.0.0.1:8787/echo?new=2',
    };
    vi.mocked(desktopClient.requestSave)
      .mockReturnValueOnce(pendingSave.promise)
      .mockResolvedValueOnce(secondSaved);
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/echo?old=1' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));

    // Edit while the save response is still in flight.
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/echo?new=2' },
    });
    expect(screen.getByText('未保存')).toBeTruthy();

    await act(async () => {
      pendingSave.resolve(firstSaved);
      await Promise.resolve();
    });
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/echo?new=2',
      ),
    );
    expect(screen.getByText('未保存')).toBeTruthy();
    await waitFor(() =>
      expect((screen.getByRole('button', { name: '保存' }) as HTMLButtonElement).disabled).toBe(
        false,
      ),
    );

    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(2));
    expect(desktopClient.requestSave).toHaveBeenLastCalledWith({
      draft: expect.objectContaining({
        id: 'req-1',
        baseRevision: 'rev-2',
        url: 'http://127.0.0.1:8787/echo?new=2',
      }),
    });
    await waitFor(() => expect(screen.getByText('已保存')).toBeTruthy());
  });

  it('ignores a slow request load that resolves after a newer selection', async () => {
    const workspace: WorkspaceOpenResponse = {
      ...baseWorkspace,
      collections: [
        {
          id: 'col-default',
          name: 'Default',
          revision: null,
          nodes: [
            { kind: 'request', requestId: 'req-1' },
            { kind: 'request', requestId: 'req-2' },
            { kind: 'request', requestId: 'req-3' },
          ],
          requestIds: ['req-1', 'req-2', 'req-3'],
        },
      ],
      requests: [
        { id: 'req-1', method: 'GET', url: 'http://127.0.0.1:8787/a', revision: 'rev-a' },
        { id: 'req-2', method: 'POST', url: 'http://127.0.0.1:8787/b', revision: 'rev-b' },
        { id: 'req-3', method: 'PUT', url: 'http://127.0.0.1:8787/c', revision: 'rev-c' },
      ],
    };
    const defA: RequestDefinition = {
      ...baseDefinition,
      id: 'req-1',
      revision: 'rev-a',
      url: 'http://127.0.0.1:8787/a',
    };
    const defB: RequestDefinition = {
      ...baseDefinition,
      id: 'req-2',
      revision: 'rev-b',
      method: 'POST',
      url: 'http://127.0.0.1:8787/b',
    };
    const defC: RequestDefinition = {
      ...baseDefinition,
      id: 'req-3',
      revision: 'rev-c',
      method: 'PUT',
      url: 'http://127.0.0.1:8787/c',
    };
    const slowB = deferred<RequestDefinition>();
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspace);
    vi.mocked(desktopClient.requestLoad)
      .mockReset()
      .mockResolvedValueOnce(defA)
      .mockReturnValueOnce(slowB.promise)
      .mockResolvedValueOnce(defC);
    const savedC: RequestDefinition = { ...defC, revision: 'rev-c2' };
    vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValueOnce(savedC);

    await renderLoaded('http://127.0.0.1:8787/a');
    const requestB = screen.getByRole('button', { name: /http:\/\/127\.0\.0\.1:8787\/b/ });
    const requestC = screen.getByRole('button', { name: /http:\/\/127\.0\.0\.1:8787\/c/ });

    fireEvent.click(requestB);
    await waitFor(() => expect(desktopClient.requestLoad).toHaveBeenCalledTimes(2));
    fireEvent.click(requestC);
    await waitFor(() => expect(desktopClient.requestLoad).toHaveBeenCalledTimes(3));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/c',
      ),
    );
    expect((screen.getByLabelText('方法') as HTMLSelectElement).value).toBe('PUT');

    // The stale B response arrives after C was already selected and rendered.
    await act(async () => {
      slowB.resolve(defB);
      await Promise.resolve();
    });
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/c',
      ),
    );
    expect((screen.getByLabelText('方法') as HTMLSelectElement).value).toBe('PUT');
    expect(document.querySelectorAll('.tab-strip [role="tab"]').length).toBe(2);
    expect(screen.queryByRole('tab', { name: /8787\/b/ })).toBeNull();

    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/c-edited' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(desktopClient.requestSave).toHaveBeenCalledWith({
        draft: expect.objectContaining({
          id: 'req-3',
          baseRevision: 'rev-c',
          url: 'http://127.0.0.1:8787/c-edited',
        }),
      }),
    );
  });

  it('shows validation field errors returned by the execute command', async () => {
    vi.mocked(desktopClient.requestExecute).mockRejectedValueOnce({
      code: 'INVALID_INPUT',
      message: 'Request validation failed',
      retryable: false,
      fieldErrors: [{ field: 'url', message: 'URL is required' }],
      details: null,
    });
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), { target: { value: '' } });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(screen.getByText('请修正以下字段')).toBeTruthy());
    expect(screen.getByText('url: URL is required')).toBeTruthy();
    expect(screen.getByText('尚无响应')).toBeTruthy();
  });

  it('streams response events, shows metadata/headers/preview flags and cancel state', async () => {
    let emit: ((event: ExecutionEvent) => void) | null = null;
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (_params, onEvent) => {
      emit = onEvent;
      return { executionId: 'exec-1' };
    });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalled());
    await waitFor(() => {
      const button = screen.getByRole('button', { name: '取消' });
      expect((button as HTMLButtonElement).disabled).toBe(false);
    });
    expect(desktopClient.requestExecute).toHaveBeenCalledWith(
      { draft: expect.objectContaining({ id: 'req-1' }) },
      expect.any(Function),
    );

    act(() => {
      emit?.({
        type: 'started',
        executionId: 'exec-1',
        sequence: '1',
        timestamp: '2026-12-21T00:00:00Z',
      });
      emit?.({
        type: 'responseMetadata',
        executionId: 'exec-1',
        sequence: '2',
        timestamp: '2026-12-21T00:00:00Z',
        statusCode: 200,
        headers: [{ key: 'content-type', value: 'application/json', enabled: true }],
      });
      emit?.({
        type: 'progress',
        executionId: 'exec-1',
        sequence: '3',
        timestamp: '2026-12-21T00:00:00Z',
        receivedBytes: '1048576',
      });
      emit?.({
        type: 'preview',
        executionId: 'exec-1',
        sequence: '4',
        timestamp: '2026-12-21T00:00:00Z',
        text: '{"ok":true}',
        truncated: true,
        invalidUtf8: true,
      });
      emit?.({
        type: 'completed',
        executionId: 'exec-1',
        sequence: '5',
        timestamp: '2026-12-21T00:00:00Z',
        statusCode: 200,
        durationMs: '12',
        bodySizeBytes: '1048576',
        previewTruncated: true,
        previewInvalidUtf8: true,
      });
    });
    await waitFor(() => expect(screen.getByText('{"ok":true}')).toBeTruthy());
    expect(screen.getByText(/预览已截断/)).toBeTruthy();
    expect(screen.getByText(/不是合法 UTF-8/)).toBeTruthy();
    expect(toastElement('response-truncated')?.getAttribute('data-toast-tone')).toBe('info');
    expect(toastElement('response-binary')?.getAttribute('data-toast-tone')).toBe('warning');
    expect(hasInlinePromptElement()).toBe(false);
    expect(screen.getByText(/200 OK/)).toBeTruthy();
    expect(screen.getByText(/12 ms/)).toBeTruthy();
    expect(screen.getByText(/1\.0 MB/)).toBeTruthy();
    expect(screen.getByRole('button', { name: '发送' })).toBeTruthy();

    fireEvent.click(screen.getByRole('tab', { name: '响应头' }));
    expect(screen.getByText('content-type')).toBeTruthy();
    expect(screen.getByText('application/json')).toBeTruthy();
  });

  it('cancels a running execution and reflects the cancelled terminal state', async () => {
    let emit: ((event: ExecutionEvent) => void) | null = null;
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (_params, onEvent) => {
      emit = onEvent;
      return { executionId: 'exec-1' };
    });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(screen.getByRole('button', { name: '取消' })).toBeTruthy());
    act(() => {
      emit?.({
        type: 'started',
        executionId: 'exec-1',
        sequence: '1',
        timestamp: '2026-12-21T00:00:00Z',
      });
    });
    fireEvent.click(screen.getByRole('button', { name: '取消' }));
    await waitFor(() =>
      expect(desktopClient.requestCancel).toHaveBeenCalledWith({ executionId: 'exec-1' }),
    );
    await waitFor(() => expect(screen.getByText('取消中…')).toBeTruthy());
    act(() => {
      emit?.({
        type: 'cancelled',
        executionId: 'exec-1',
        sequence: '2',
        timestamp: '2026-12-21T00:00:00Z',
        durationMs: '5',
        bodySizeBytes: '0',
        httpStatus: null,
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
    });
    await waitFor(() => expect(screen.getByText(/执行已取消/)).toBeTruthy());
    expect(screen.getByRole('button', { name: '发送' })).toBeTruthy();
  });

  it('shows transport failure and non-2xx completion states distinctly', async () => {
    const emits: Array<(event: ExecutionEvent) => void> = [];
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (_params, onEvent) => {
      emits.push(onEvent);
      return { executionId: emits.length === 1 ? 'exec-fail' : 'exec-http' };
    });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(1));
    act(() => {
      emits[0]({
        type: 'failed',
        executionId: 'exec-fail',
        sequence: '2',
        timestamp: '2026-12-21T00:00:00Z',
        error: {
          code: 'CONNECT_FAILED',
          message: 'Unable to connect',
          retryable: true,
          fieldErrors: [],
          details: null,
        },
        durationMs: '3',
        bodySizeBytes: '0',
        httpStatus: null,
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
    });
    await waitFor(() => expect(screen.getByText(/网络传输失败/)).toBeTruthy());
    expect(screen.getByText('失败')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(2));
    act(() => {
      emits[1]({
        type: 'responseMetadata',
        executionId: 'exec-http',
        sequence: '1',
        timestamp: '2026-12-21T00:00:00Z',
        statusCode: 404,
        headers: [],
      });
      emits[1]({
        type: 'completed',
        executionId: 'exec-http',
        sequence: '2',
        timestamp: '2026-12-21T00:00:00Z',
        statusCode: 404,
        durationMs: '4',
        bodySizeBytes: '10',
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
    });
    await waitFor(() => expect(screen.getByText('已完成')).toBeTruthy());
    expect(screen.getByText(/404 Not Found/)).toBeTruthy();
    expect(document.querySelector('.response-summary .status-chip')?.className).toContain(
      'tone-warning',
    );
  });

  it('handles Started before execute resolves, keeps terminal before resolve, and gates new Send', async () => {
    const calls = mockDeferredExecute();
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    expect(calls).toHaveLength(1);
    expect(responsePane().dataset.executionPhase).toBe('starting');
    expect(responsePane().dataset.executionHandshake).toBe('pending');

    // Started (with executionId) arrives before the execute Promise resolves.
    act(() => calls[0].onEvent(startedEvent('exec-1', 1)));
    await waitFor(() => expect(responsePane().dataset.executionId).toBe('exec-1'));
    expect(responsePane().dataset.executionHandshake).toBe('pending');
    expect(responsePane().dataset.executionPhase).toBe('running');
    const cancelButton = screen.getByRole('button', { name: '取消' }) as HTMLButtonElement;
    expect(cancelButton.disabled).toBe(false);

    // Terminal arrives before the execute Promise resolves.
    act(() => calls[0].onEvent(completedEvent('exec-1', 2, 200)));
    await waitFor(() => expect(screen.getByText('已完成')).toBeTruthy());
    expect(responsePane().dataset.executionPhase).toBe('completed');
    expect(responsePane().dataset.executionHandshake).toBe('pending');
    const gatedSend = screen.getByRole('button', { name: '发送' }) as HTMLButtonElement;
    expect(gatedSend.disabled).toBe(true);

    await act(async () => {
      calls[0].resolve({ executionId: 'exec-1' });
      await Promise.resolve();
    });
    await waitFor(() =>
      expect((screen.getByRole('button', { name: '发送' }) as HTMLButtonElement).disabled).toBe(
        false,
      ),
    );
    expect(responsePane().dataset.executionPhase).toBe('completed');
    expect(responsePane().dataset.executionHandshake).toBe('settled');

    // A new execution starts only after the previous handshake settled.
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    expect(calls).toHaveLength(2);
    expect(responsePane().dataset.executionPhase).toBe('starting');

    // Old callback and a mismatched executionId from the new callback are both ignored.
    act(() => {
      calls[0].onEvent(previewEvent('exec-1', 3, 'late-old'));
      calls[0].onEvent(completedEvent('exec-1', 4, 200));
    });
    expect(responsePane().dataset.executionPhase).toBe('starting');
    expect(screen.queryByText('late-old')).toBeNull();

    act(() => calls[1].onEvent(startedEvent('exec-2', 1)));
    await waitFor(() => expect(responsePane().dataset.executionId).toBe('exec-2'));
    act(() => calls[1].onEvent(previewEvent('exec-1', 99, 'wrong-id')));
    expect(screen.queryByText('wrong-id')).toBeNull();
    expect(responsePane().dataset.executionPhase).toBe('running');
    await act(async () => {
      calls[1].resolve({ executionId: 'exec-2' });
      await Promise.resolve();
    });
  });

  it('queues a cancel requested before execute resolves and only transitions on real outcomes', async () => {
    const calls = mockDeferredExecute();
    const cancelDeferred = deferred<CancelResponse>();
    vi.mocked(desktopClient.requestCancel).mockReset().mockReturnValueOnce(cancelDeferred.promise);
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    expect(calls).toHaveLength(1);

    // Cancel is available while the handshake is pending, even before an executionId exists.
    const beforeId = screen.getByRole('button', { name: '取消' }) as HTMLButtonElement;
    expect(beforeId.disabled).toBe(false);
    fireEvent.click(beforeId);
    expect(desktopClient.requestCancel).not.toHaveBeenCalled();
    expect(responsePane().dataset.executionPhase).toBe('starting');
    expect((screen.getByRole('button', { name: '取消' }) as HTMLButtonElement).disabled).toBe(true);

    // Execute response provides the id -> the queued cancel request is sent once.
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-7' });
      await Promise.resolve();
    });
    await waitFor(() =>
      expect(desktopClient.requestCancel).toHaveBeenCalledWith({ executionId: 'exec-7' }),
    );
    expect(desktopClient.requestCancel).toHaveBeenCalledTimes(1);
    // Still running until request_cancel returns a real outcome.
    expect(responsePane().dataset.executionPhase).toBe('running');
    expect(screen.getByText('执行中')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '取消' }));
    expect(desktopClient.requestCancel).toHaveBeenCalledTimes(1);

    await act(async () => {
      cancelDeferred.resolve({ executionId: 'exec-7', outcome: 'requested' });
      await Promise.resolve();
    });
    await waitFor(() => expect(screen.getByText('取消中…')).toBeTruthy());
    expect(responsePane().dataset.executionPhase).toBe('cancelling');
    fireEvent.click(screen.getByRole('button', { name: '取消中…' }));
    expect(desktopClient.requestCancel).toHaveBeenCalledTimes(1);

    // A late Started event keeps cancelling; terminal decides the final state.
    act(() => calls[0].onEvent(startedEvent('exec-7', 1)));
    expect(responsePane().dataset.executionPhase).toBe('cancelling');
    act(() => calls[0].onEvent(cancelledEvent('exec-7', 2)));
    await waitFor(() => expect(screen.getByText('已取消')).toBeTruthy());
    expect(screen.getByText(/执行已取消/)).toBeTruthy();
  });

  it('keeps running on alreadyFinished cancel and follows the terminal event', async () => {
    const calls = mockDeferredExecute();
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-8' });
      await Promise.resolve();
    });
    act(() => calls[0].onEvent(startedEvent('exec-8', 1)));
    await waitFor(() => expect(responsePane().dataset.executionPhase).toBe('running'));
    vi.mocked(desktopClient.requestCancel)
      .mockReset()
      .mockResolvedValueOnce({ executionId: 'exec-8', outcome: 'alreadyFinished' });
    fireEvent.click(screen.getByRole('button', { name: '取消' }));
    await waitFor(() => expect(desktopClient.requestCancel).toHaveBeenCalledTimes(1));
    await act(async () => {
      await Promise.resolve();
    });
    expect(responsePane().dataset.executionPhase).toBe('running');
    expect((screen.getByRole('button', { name: '取消' }) as HTMLButtonElement).disabled).toBe(true);
    act(() => calls[0].onEvent(completedEvent('exec-8', 2, 200)));
    await waitFor(() => expect(screen.getByText('已完成')).toBeTruthy());
    expect(screen.getByText(/200 OK/)).toBeTruthy();
  });

  it('loads history items and reads a bounded body slice for the selected history entry', async () => {
    vi.mocked(desktopClient.historyList).mockResolvedValue({
      items: [
        {
          executionId: 'exec-9',
          requestId: 'req-1',
          method: 'GET',
          url: 'http://127.0.0.1:8787/echo?token=REDACTED',
          headers: [{ key: 'Authorization', value: '[REDACTED]', enabled: true }],
          status: 'success',
          httpStatus: 200,
          errorCode: null,
          errorMessage: null,
          startedAt: '2026-12-21T00:00:00Z',
          finishedAt: '2026-12-21T00:00:01Z',
          durationMs: '25',
          bodySizeBytes: '22',
          previewTruncated: false,
          hasBody: true,
        },
      ],
      nextCursor: null,
    });
    vi.mocked(desktopClient.executionReadBody).mockResolvedValue({
      executionId: 'exec-9',
      offset: '0',
      returnedBytes: '12',
      totalBytes: '12',
      eof: true,
      utf8Valid: true,
      dataBase64: btoa('history body'),
    });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '历史' }));
    const historyButton = await screen.findByRole('button', { name: /HTTP 200/ });
    fireEvent.click(historyButton);
    await waitFor(() =>
      expect(desktopClient.executionReadBody).toHaveBeenCalledWith({
        executionId: 'exec-9',
        offset: '0',
        length: '65536',
      }),
    );
    await waitFor(() => expect(screen.getByText('history body')).toBeTruthy());
    fireEvent.click(screen.getByRole('tab', { name: '响应头' }));
    expect(screen.getByText('Authorization')).toBeTruthy();
    expect(screen.getByText('[REDACTED]')).toBeTruthy();
    expect(screen.getByText(/M0 历史不持久化响应头/)).toBeTruthy();
    expect(screen.getAllByText(/M0 历史不持久化响应头/)).toHaveLength(1);
    expect(toastElement('history-headers')?.getAttribute('data-toast-tone')).toBe('info');
    expect(hasInlinePromptElement()).toBe(false);
  });

  it('switches language and theme without breaking controls', async () => {
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect(screen.getByRole('button', { name: 'New tab' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Send' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Save' })).toBeTruthy();
    fireEvent.change(screen.getByLabelText('Theme'), { target: { value: 'light' } });
    expect(document.querySelector('[data-theme="light"]')).toBeTruthy();
  });

  it('rejects incompatible contract versions and recovers on retry', async () => {
    vi.mocked(desktopClient.healthCheck)
      .mockRejectedValueOnce(new Error('IPC unavailable'))
      .mockResolvedValueOnce(healthOk);
    render(<App />);
    await waitFor(() => expect(healthStatus().textContent).toContain('连接失败'));
    fireEvent.click(screen.getByRole('button', { name: '重试健康检查' }));
    await waitFor(() => expect(healthStatus().textContent).toContain('已连接'));
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalled());
    expect(desktopClient.healthCheck).toHaveBeenCalledTimes(2);
  });

  it('marks browser-only preview as non-desktop and never invokes IPC', async () => {
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
    render(<App />);
    await waitFor(() => expect(healthStatus().textContent).toContain('未连接桌面宿主'));
    expect(desktopClient.healthCheck).not.toHaveBeenCalled();
    expect(desktopClient.workspaceOpen).not.toHaveBeenCalled();
    expect(screen.getByText('尚无响应')).toBeTruthy();
  });

  it('does not display an incompatible contract version as connected', async () => {
    vi.mocked(desktopClient.healthCheck).mockResolvedValueOnce({
      ...healthOk,
      contractVersion: 'incompatible',
    });
    render(<App />);
    await waitFor(() => expect(healthStatus().textContent).toContain('连接失败'));
    expect(apiError('INVALID_INPUT')).toBeTruthy();
  });

  it('opens the conflict confirmation on the safe option, traps focus, and restores focus on close', async () => {
    const conflict: ApiError = {
      code: 'SAVE_CONFLICT',
      message: 'conflict',
      retryable: false,
      fieldErrors: [],
      details: { currentRevision: 'rev-other' },
    };
    vi.mocked(desktopClient.requestSave).mockRejectedValueOnce(conflict);
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/stale-keyboard' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    const reloadTrigger = await screen.findByRole('button', { name: '重新加载最新版本' });
    reloadTrigger.focus();
    fireEvent.click(reloadTrigger);

    const dialog = screen.getByRole('alertdialog');
    expect(document.querySelector('.toast-region [role="alertdialog"]')).toBe(dialog);
    const keep = screen.getByRole('button', { name: '保留草稿（取消重新加载）' });
    const confirmReload = screen.getByRole('button', { name: '确认重新加载（丢弃草稿）' });
    await waitFor(() => expect(document.activeElement).toBe(keep));
    expect(dialog.getAttribute('aria-modal')).toBe('true');
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(1);

    // Tab and Shift+Tab cycle strictly inside the dialog.
    fireEvent.keyDown(keep, { key: 'Tab' });
    expect(document.activeElement).toBe(confirmReload);
    fireEvent.keyDown(confirmReload, { key: 'Tab' });
    expect(document.activeElement).toBe(keep);
    fireEvent.keyDown(keep, { key: 'Tab', shiftKey: true });
    expect(document.activeElement).toBe(confirmReload);
    fireEvent.keyDown(confirmReload, { key: 'Tab', shiftKey: true });
    expect(document.activeElement).toBe(keep);

    // Escape keeps the draft, closes the dialog and restores focus to the reload trigger.
    fireEvent.keyDown(keep, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(1);
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/stale-keyboard',
    );
    expect(screen.getByText('未保存')).toBeTruthy();
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole('button', { name: '重新加载最新版本' })),
    );

    // The keep-draft button also returns focus to the trigger.
    fireEvent.click(screen.getByRole('button', { name: '重新加载最新版本' }));
    await waitFor(() =>
      expect(document.activeElement).toBe(
        screen.getByRole('button', { name: '保留草稿（取消重新加载）' }),
      ),
    );
    fireEvent.click(screen.getByRole('button', { name: '保留草稿（取消重新加载）' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole('button', { name: '重新加载最新版本' })),
    );
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(1);
    expect(screen.getByText('未保存')).toBeTruthy();
  });

  it('does not surface a stale save failure on a request selected while the save was pending', async () => {
    const workspace: WorkspaceOpenResponse = {
      ...baseWorkspace,
      collections: [
        {
          id: 'col-default',
          name: 'Default',
          revision: null,
          nodes: [
            { kind: 'request', requestId: 'req-1' },
            { kind: 'request', requestId: 'req-2' },
          ],
          requestIds: ['req-1', 'req-2'],
        },
      ],
      requests: [
        { id: 'req-1', method: 'GET', url: 'http://127.0.0.1:8787/a', revision: 'rev-a' },
        { id: 'req-2', method: 'GET', url: 'http://127.0.0.1:8787/b', revision: 'rev-b' },
      ],
    };
    const defA: RequestDefinition = {
      ...baseDefinition,
      id: 'req-1',
      revision: 'rev-a',
      url: 'http://127.0.0.1:8787/a',
    };
    const defB: RequestDefinition = {
      ...baseDefinition,
      id: 'req-2',
      revision: 'rev-b',
      url: 'http://127.0.0.1:8787/b',
    };
    const pendingSave = deferred<RequestDefinition>();
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspace);
    vi.mocked(desktopClient.requestLoad)
      .mockReset()
      .mockResolvedValueOnce(defA)
      .mockResolvedValueOnce(defB);
    vi.mocked(desktopClient.requestSave).mockReset().mockReturnValueOnce(pendingSave.promise);

    await renderLoaded('http://127.0.0.1:8787/a');
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/a-edited' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));

    // Switch to request B while request A's save is still in flight.
    fireEvent.click(screen.getByRole('button', { name: /http:\/\/127\.0\.0\.1:8787\/b/ }));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/b',
      ),
    );
    expect(screen.getByText('已保存')).toBeTruthy();

    await act(async () => {
      pendingSave.reject({
        code: 'STORAGE_ERROR',
        message: 'disk full while saving A',
        retryable: true,
        fieldErrors: [{ field: 'url', message: 'stale field issue' }],
        details: null,
      });
      await Promise.resolve();
      await Promise.resolve();
    });

    // The late failure belongs to tab A and names that tab; B stays untouched and unfocused.
    const toast = screen.getByRole('alert');
    expect(toast.textContent).toContain('http://127.0.0.1:8787/a-edited');
    expect(toast.textContent).toContain('disk full while saving A');
    expect(toast.textContent).not.toContain('stale field issue');
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/b',
    );
    expect(screen.getByText('已保存')).toBeTruthy();
    expect(screen.getByRole('tab', { name: /a-edited/ }).getAttribute('data-dirty')).toBe('true');
    expect(screen.getByRole('tab', { name: /8787\/b/ }).getAttribute('data-dirty')).toBe('false');

    // The save lock is released after the stale failure settles.
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/b-edited' },
    });
    expect((screen.getByRole('button', { name: '保存' }) as HTMLButtonElement).disabled).toBe(
      false,
    );
  });

  it('ignores a stale workspace refresh result and keeps loading until the latest refresh settles', async () => {
    vi.mocked(desktopClient.healthCheck)
      .mockReset()
      .mockRejectedValueOnce(new Error('IPC unavailable'))
      .mockResolvedValue(healthOk);
    const slowA = deferred<WorkspaceOpenResponse>();
    const slowB = deferred<WorkspaceOpenResponse>();
    const workspaceA: WorkspaceOpenResponse = {
      ...baseWorkspace,
      workspaceName: 'Stale Workspace A',
      requests: [
        { id: 'req-a', method: 'GET', url: 'http://127.0.0.1:8787/stale', revision: 'rev-stale' },
      ],
    };
    const workspaceB: WorkspaceOpenResponse = {
      ...baseWorkspace,
      workspaceName: 'Latest Workspace B',
      requests: [
        {
          id: 'req-b',
          method: 'POST',
          url: 'http://127.0.0.1:8787/latest',
          revision: 'rev-latest',
        },
      ],
    };
    const defB: RequestDefinition = {
      ...baseDefinition,
      id: 'req-b',
      revision: 'rev-latest',
      method: 'POST',
      url: 'http://127.0.0.1:8787/latest',
    };
    vi.mocked(desktopClient.workspaceOpen)
      .mockReset()
      .mockReturnValueOnce(slowA.promise)
      .mockReturnValueOnce(slowB.promise);
    vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(defB);

    render(<App />);
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('连接失败'));

    fireEvent.click(screen.getByRole('button', { name: '重试健康检查' }));
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(screen.getByText('加载中…')).toBeTruthy());

    fireEvent.click(screen.getByRole('button', { name: '重试健康检查' }));
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(2));

    // The older workspaceOpen resolves first: it must neither render nor clear the newer loading.
    await act(async () => {
      slowA.resolve(workspaceA);
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(screen.queryByText('Stale Workspace A')).toBeNull();
    expect(screen.getByText('加载中…')).toBeTruthy();
    expect(desktopClient.requestLoad).not.toHaveBeenCalled();

    await act(async () => {
      slowB.resolve(workspaceB);
      await Promise.resolve();
    });
    await waitFor(() => expect(screen.getByText('Latest Workspace B')).toBeTruthy());
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/latest',
      ),
    );
    expect(screen.queryByText('加载中…')).toBeNull();
    expect(screen.queryByText('Stale Workspace A')).toBeNull();
  });

  it('shows a distinguishable TLS failure message and TLS chips instead of a generic network failure', async () => {
    const emits: Array<(event: ExecutionEvent) => void> = [];
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (_params, onEvent) => {
      emits.push(onEvent);
      return { executionId: 'exec-tls' };
    });
    vi.mocked(desktopClient.historyList).mockResolvedValue({
      items: [
        {
          executionId: 'exec-tls',
          requestId: 'req-1',
          method: 'GET',
          url: 'https://127.0.0.1:9443/ok',
          headers: [],
          status: 'transportFailed',
          httpStatus: null,
          errorCode: 'TLS_ERROR',
          errorMessage: 'TLS handshake failed',
          startedAt: '2026-12-21T00:00:00Z',
          finishedAt: '2026-12-21T00:00:01Z',
          durationMs: '8',
          bodySizeBytes: '0',
          previewTruncated: false,
          hasBody: false,
        },
      ],
      nextCursor: null,
    });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '历史' }));

    // Failed TLS history is chipped as a TLS error, not generic transport-failed or success.
    const historyChip = await screen.findByText('TLS 错误');
    expect(historyChip.className).toContain('status-transportFailed');
    expect(historyChip.className).toContain('tone-danger');

    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(1));
    act(() => {
      emits[0]({
        type: 'failed',
        executionId: 'exec-tls',
        sequence: '1',
        timestamp,
        error: {
          code: 'TLS_ERROR',
          message: 'TLS handshake failed',
          retryable: false,
          fieldErrors: [],
          details: null,
        },
        durationMs: '6',
        bodySizeBytes: '0',
        httpStatus: null,
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
    });
    await waitFor(() => expect(screen.getByText(/TLS 证书校验失败/)).toBeTruthy());
    expect(screen.getByText(/TLS_ERROR/)).toBeTruthy();
    expect(screen.queryByText(/网络传输失败/)).toBeNull();
    expect(document.querySelector('.response-summary .status-chip')?.textContent).toBe('TLS 错误');

    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect(screen.getByText(/TLS certificate verification failed/)).toBeTruthy();
    expect(document.querySelector('.response-summary .status-chip')?.textContent).toBe('TLS error');
    expect(screen.queryByText(/Network transport failed/)).toBeNull();

    // Opening the failed history entry shows the TLS reason, never a success state.
    fireEvent.click(screen.getByRole('button', { name: /TLS error/ }));
    await waitFor(() =>
      expect(screen.getByText(/TLS certificate verification failed/)).toBeTruthy(),
    );
    expect(screen.queryByText('Success')).toBeNull();
    expect(screen.queryByText(/Network transport failed/)).toBeNull();
  });

  it('shows a localized workspace-locked save failure', async () => {
    vi.mocked(desktopClient.requestSave).mockRejectedValueOnce(
      apiError('WORKSPACE_LOCKED', 'Workspace is locked by another process'),
    );
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/locked' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(screen.getByText(/工作区被其他进程占用/)).toBeTruthy());
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect(screen.getByText(/Workspace is locked by another process/)).toBeTruthy();
  });
});

function historyEntry(
  executionId: string,
  url: string,
  overrides: Partial<HistoryItem> = {},
): HistoryItem {
  return {
    executionId,
    requestId: 'req-1',
    method: 'GET',
    url,
    headers: [],
    status: 'success',
    httpStatus: 200,
    errorCode: null,
    errorMessage: null,
    startedAt: timestamp,
    finishedAt: timestamp,
    durationMs: '25',
    bodySizeBytes: '5',
    previewTruncated: false,
    hasBody: true,
    ...overrides,
  };
}

describe('M0-004 visual migration and unified toast', () => {
  beforeEach(() => {
    vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(baseWorkspace);
    vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestExecute).mockReset().mockResolvedValue({
      executionId: 'exec-1',
    });
    vi.mocked(desktopClient.requestCancel).mockReset().mockResolvedValue({
      executionId: 'exec-1',
      outcome: 'requested',
    });
    vi.mocked(desktopClient.historyList)
      .mockReset()
      .mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.executionReadBody).mockReset();
    vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentCreate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentUpdate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentDelete).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetActive)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentClearSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.authList).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authCreate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authUpdate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authDelete).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authSetSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authClearSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.collectionCreate).mockReset();
    vi.mocked(desktopClient.collectionUpdate).mockReset();
    vi.mocked(desktopClient.collectionDelete).mockReset();
    vi.mocked(desktopClient.folderCreate).mockReset();
    vi.mocked(desktopClient.folderUpdate).mockReset();
    vi.mocked(desktopClient.folderDelete).mockReset();
    vi.mocked(desktopClient.treeMove).mockReset();
    vi.mocked(desktopClient.requestDelete).mockReset();
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: {},
    });
  });

  afterEach(() => {
    vi.useRealTimers();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('shows a green save success toast that auto-dismisses and keeps the saved badge', async () => {
    const saved: RequestDefinition = {
      ...baseDefinition,
      revision: 'rev-2',
      url: 'http://127.0.0.1:8787/saved',
    };
    vi.mocked(desktopClient.requestSave).mockResolvedValueOnce(saved);
    await renderLoaded();
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/saved' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await flushMicrotasks();
    const toast = toastElement('save');
    expect(toast).not.toBeNull();
    expect(toast?.getAttribute('data-toast-tone')).toBe('success');
    expect(toast?.getAttribute('role')).toBe('status');
    expect(toast?.className).toContain('toast-success');
    expect(toast?.textContent).toContain('保存成功');
    expect(screen.getByText('已保存')).toBeTruthy();
    expect((screen.getByRole('button', { name: '保存' }) as HTMLButtonElement).disabled).toBe(true);
    expect(hasInlinePromptElement()).toBe(false);
    act(() => {
      vi.advanceTimersByTime(3199);
    });
    expect(toastElement('save')).not.toBeNull();
    act(() => {
      vi.advanceTimersByTime(2);
    });
    expect(toastElement('save')).toBeNull();
    expect(toastElements()).toHaveLength(0);
  });

  it('keeps an error toast persistent until closed manually without stealing focus', async () => {
    vi.mocked(desktopClient.requestSave).mockRejectedValue(
      apiError('WORKSPACE_LOCKED', 'Workspace is locked by another process'),
    );
    await renderLoaded();
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const urlInput = screen.getByLabelText('请求 URL');
    urlInput.focus();
    fireEvent.change(urlInput, { target: { value: 'http://127.0.0.1:8787/locked' } });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await flushMicrotasks();
    const toast = toastElement('save');
    expect(toast?.getAttribute('data-toast-tone')).toBe('error');
    expect(toast?.getAttribute('role')).toBe('alert');
    expect(toast?.textContent).toContain('保存失败');
    expect(toast?.textContent).toContain('工作区被其他进程占用');
    expect(document.activeElement).toBe(urlInput);
    act(() => {
      vi.advanceTimersByTime(120000);
    });
    expect(toastElement('save')).not.toBeNull();
    const close = toast ? within(toast).getByRole('button', { name: '关闭通知' }) : null;
    expect(close).not.toBeNull();
    if (close) fireEvent.click(close);
    expect(toastElement('save')).toBeNull();
    expect(screen.getByText('未保存')).toBeTruthy();
    expect(hasInlinePromptElement()).toBe(false);
  });

  it('keeps the interactive confirm toast persistent and pinned while timers advance', async () => {
    const conflict: ApiError = {
      code: 'SAVE_CONFLICT',
      message: 'conflict',
      retryable: false,
      fieldErrors: [],
      details: { currentRevision: 'rev-other' },
    };
    vi.mocked(desktopClient.requestSave).mockRejectedValue(conflict);
    await renderLoaded();
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/stale' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await flushMicrotasks();
    fireEvent.click(screen.getByRole('button', { name: '重新加载最新版本' }));
    await flushMicrotasks();
    const confirm = toastElement('confirm');
    expect(confirm?.getAttribute('role')).toBe('alertdialog');
    expect(confirm?.getAttribute('data-toast-tone')).toBe('warning');
    expect(confirm?.className).toContain('toast-confirm');
    expect(toastElements().map((element) => element.getAttribute('data-toast-key'))).toEqual([
      'confirm',
      'save',
    ]);
    act(() => {
      vi.advanceTimersByTime(120000);
    });
    expect(toastElement('confirm')).not.toBeNull();
    expect(toastElement('save')).not.toBeNull();
    expect(document.activeElement).toBe(
      screen.getByRole('button', { name: '保留草稿（取消重新加载）' }),
    );
    fireEvent.keyDown(document.activeElement ?? document, { key: 'Escape' });
    await flushMicrotasks();
    expect(toastElement('confirm')).toBeNull();
    expect(toastElement('save')).not.toBeNull();
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(1);
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/stale',
    );
    expect(screen.getByText('未保存')).toBeTruthy();
  });

  it('replaces repeated same-key toasts instead of stacking', async () => {
    vi.mocked(desktopClient.requestSave).mockRejectedValue(
      apiError('WORKSPACE_LOCKED', 'Workspace is locked by another process'),
    );
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/locked' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(toastElement('save')).not.toBeNull());
    await waitFor(() =>
      expect((screen.getByRole('button', { name: '保存' }) as HTMLButtonElement).disabled).toBe(
        false,
      ),
    );
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(2));
    await waitFor(() =>
      expect((screen.getByRole('button', { name: '保存' }) as HTMLButtonElement).disabled).toBe(
        false,
      ),
    );
    expect(toastElements()).toHaveLength(1);
    expect(toastElements()[0].getAttribute('data-toast-key')).toBe('save');
    expect(screen.getAllByText(/保存失败/)).toHaveLength(1);
  });

  it('re-translates visible save-failure and field-error toasts when the language changes', async () => {
    vi.mocked(desktopClient.requestSave).mockRejectedValueOnce(
      apiError('WORKSPACE_LOCKED', 'Workspace is locked by another process'),
    );
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/locked' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(screen.getByText(/工作区被其他进程占用/)).toBeTruthy());
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect(screen.getByText(/Save failed: Workspace is locked/)).toBeTruthy();
    expect(screen.getByText(/Workspace is locked by another process/)).toBeTruthy();
    expect(screen.queryByText(/工作区被其他进程占用/)).toBeNull();
    fireEvent.change(screen.getByLabelText('Language'), { target: { value: 'zh' } });
    expect(screen.getByText(/工作区被其他进程占用/)).toBeTruthy();

    vi.mocked(desktopClient.requestExecute).mockRejectedValueOnce({
      code: 'INVALID_INPUT',
      message: 'Request validation failed',
      retryable: false,
      fieldErrors: [{ field: 'url', message: 'URL is required' }],
      details: null,
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(screen.getByText('请修正以下字段')).toBeTruthy());
    expect(toastElement('field')?.textContent).toContain('url: URL is required');
    expect(toastElement('save')).not.toBeNull();
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect(screen.getByText('Fix the following fields')).toBeTruthy();
    expect(screen.getByText('url: URL is required')).toBeTruthy();
    expect(screen.queryByText('请修正以下字段')).toBeNull();
    fireEvent.change(screen.getByLabelText('Language'), { target: { value: 'zh' } });
    expect(screen.getByText('请修正以下字段')).toBeTruthy();
    expect(screen.queryByText('Fix the following fields')).toBeNull();
  });

  it('re-translates the open confirm toast when the language changes', async () => {
    vi.mocked(desktopClient.requestSave).mockRejectedValueOnce({
      code: 'SAVE_CONFLICT',
      message: 'conflict',
      retryable: false,
      fieldErrors: [],
      details: { currentRevision: 'rev-other' },
    });
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/stale' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    fireEvent.click(await screen.findByRole('button', { name: '重新加载最新版本' }));
    await waitFor(() => expect(screen.getByRole('alertdialog')).toBeTruthy());
    expect(screen.getByRole('alertdialog').getAttribute('aria-label')).toBe(
      '重新加载会丢弃当前未保存草稿，是否继续？',
    );
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    const dialog = screen.getByRole('alertdialog');
    expect(dialog.getAttribute('aria-label')).toBe(
      'Reloading discards the current unsaved draft. Continue?',
    );
    expect(dialog.textContent).toContain('Keep draft (cancel reload)');
    expect(dialog.textContent).toContain('Reload and discard draft');
    expect(screen.queryByText(/重新加载会丢弃/)).toBeNull();
    fireEvent.change(screen.getByLabelText('Language'), { target: { value: 'zh' } });
    expect(screen.getByRole('alertdialog').textContent).toContain('保留草稿（取消重新加载）');
    expect(screen.getByRole('alertdialog').textContent).toContain('重新加载会丢弃当前未保存草稿');
  });

  it('shows a single field-error toast for INVALID_INPUT from send and save', async () => {
    vi.mocked(desktopClient.requestExecute).mockRejectedValueOnce({
      code: 'INVALID_INPUT',
      message: 'Request validation failed',
      retryable: false,
      fieldErrors: [{ field: 'url', message: 'URL is required' }],
      details: null,
    });
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), { target: { value: '' } });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(toastElement('field')).not.toBeNull());
    expect(toastElements()).toHaveLength(1);
    expect(toastElement('field')?.getAttribute('data-toast-tone')).toBe('error');
    expect(toastElement('field')?.getAttribute('role')).toBe('alert');
    expect(screen.getAllByText('请修正以下字段')).toHaveLength(1);
    expect(screen.getByText('url: URL is required')).toBeTruthy();
    expect(toastElement('request')).toBeNull();
    expect(screen.getByText('尚无响应')).toBeTruthy();
    expect(hasInlinePromptElement()).toBe(false);

    vi.mocked(desktopClient.requestSave).mockRejectedValueOnce({
      code: 'INVALID_INPUT',
      message: 'Request validation failed',
      retryable: false,
      fieldErrors: [{ field: 'timeoutMs', message: 'Must be a positive integer' }],
      details: null,
    });
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/invalid' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(screen.getByText('timeoutMs: Must be a positive integer')).toBeTruthy(),
    );
    expect(toastElements()).toHaveLength(1);
    expect(toastElement('field')?.textContent).toContain('请修正以下字段');
    expect(toastElement('save')).toBeNull();
    expect(screen.getAllByText('请修正以下字段')).toHaveLength(1);
    expect(hasInlinePromptElement()).toBe(false);
  });

  it('renders TLS failure as a red code-bearing toast while the response keeps only the TLS chip', async () => {
    const emits: Array<(event: ExecutionEvent) => void> = [];
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (_params, onEvent) => {
      emits.push(onEvent);
      return { executionId: 'exec-tls' };
    });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(1));
    act(() => {
      emits[0]({
        type: 'failed',
        executionId: 'exec-tls',
        sequence: '1',
        timestamp,
        error: {
          code: 'TLS_ERROR',
          message: 'TLS handshake failed',
          retryable: false,
          fieldErrors: [],
          details: null,
        },
        durationMs: '6',
        bodySizeBytes: '0',
        httpStatus: null,
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
    });
    await waitFor(() => expect(toastElement('execute')).not.toBeNull());
    const toast = toastElement('execute');
    expect(toast?.getAttribute('data-toast-tone')).toBe('error');
    expect(toast?.getAttribute('role')).toBe('alert');
    expect(toast?.textContent).toContain('TLS 证书校验失败，未建立安全连接。');
    expect(toast?.textContent).toContain('(TLS_ERROR)');
    expect(toast?.textContent).not.toContain('网络传输失败');
    const chip = document.querySelector('.response-summary .status-chip');
    expect(chip?.textContent).toBe('TLS 错误');
    expect(chip?.className).toContain('tone-danger');
    expect(document.querySelector('.response-content')?.textContent ?? '').not.toContain(
      'TLS 证书校验失败',
    );
    expect(document.querySelector('.response-body')).toBeNull();
    expect(hasInlinePromptElement()).toBe(false);
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect(toastElement('execute')?.textContent).toContain('TLS certificate verification failed');
    expect(toastElement('execute')?.textContent).toContain('(TLS_ERROR)');
  });

  it('maps completed 3xx/4xx/5xx, cancelled and timeout chips to tones without success toasts', async () => {
    const emits: Array<(event: ExecutionEvent) => void> = [];
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (_params, onEvent) => {
      emits.push(onEvent);
      return { executionId: `exec-${emits.length}` };
    });
    await renderLoaded();
    const send = () => screen.getByRole('button', { name: '发送' });
    const waitSendEnabled = async () =>
      waitFor(() => expect((send() as HTMLButtonElement).disabled).toBe(false));

    fireEvent.click(send());
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(1));
    act(() => {
      emits[0](startedEvent('exec-1', 1));
      emits[0]({
        type: 'responseMetadata',
        executionId: 'exec-1',
        sequence: '2',
        timestamp,
        statusCode: 301,
        headers: [],
      });
      emits[0]({
        type: 'completed',
        executionId: 'exec-1',
        sequence: '3',
        timestamp,
        statusCode: 301,
        durationMs: '2',
        bodySizeBytes: '0',
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
    });
    await waitFor(() =>
      expect(document.querySelector('.response-summary .status-chip')?.className).toContain(
        'tone-info',
      ),
    );
    expect(document.querySelector('.response-summary .status-chip')?.textContent).toBe('已完成');
    expect(toastElements()).toHaveLength(0);
    await waitSendEnabled();

    fireEvent.click(send());
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(2));
    act(() => {
      emits[1](startedEvent('exec-2', 1));
      emits[1]({
        type: 'completed',
        executionId: 'exec-2',
        sequence: '2',
        timestamp,
        statusCode: 404,
        durationMs: '3',
        bodySizeBytes: '0',
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
    });
    await waitFor(() =>
      expect(document.querySelector('.response-summary .status-chip')?.className).toContain(
        'tone-warning',
      ),
    );
    expect(toastElements()).toHaveLength(0);
    await waitSendEnabled();

    fireEvent.click(send());
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(3));
    act(() => {
      emits[2](startedEvent('exec-3', 1));
      emits[2]({
        type: 'completed',
        executionId: 'exec-3',
        sequence: '2',
        timestamp,
        statusCode: 500,
        durationMs: '4',
        bodySizeBytes: '0',
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
    });
    await waitFor(() =>
      expect(document.querySelector('.response-summary .status-chip')?.className).toContain(
        'tone-danger',
      ),
    );
    expect(toastElements()).toHaveLength(0);
    await waitSendEnabled();

    fireEvent.click(send());
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(4));
    act(() => {
      emits[3](startedEvent('exec-4', 1));
      emits[3](cancelledEvent('exec-4', 2));
    });
    await waitFor(() => expect(screen.getByText('已取消')).toBeTruthy());
    expect(document.querySelector('.response-summary .status-chip')?.className).toContain(
      'tone-neutral',
    );
    expect(toastElement('response-cancelled')?.getAttribute('data-toast-tone')).toBe('info');
    expect(toastElement('response-cancelled')?.textContent).toContain('执行已取消');
    await waitSendEnabled();

    fireEvent.click(send());
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(5));
    act(() => {
      emits[4](startedEvent('exec-5', 1));
      emits[4]({
        type: 'failed',
        executionId: 'exec-5',
        sequence: '2',
        timestamp,
        error: {
          code: 'TIMEOUT',
          message: 'Request timed out',
          retryable: true,
          fieldErrors: [],
          details: null,
        },
        durationMs: '30000',
        bodySizeBytes: '0',
        httpStatus: null,
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
    });
    await waitFor(() => expect(screen.getByText('失败')).toBeTruthy());
    expect(document.querySelector('.response-summary .status-chip')?.className).toContain(
      'tone-danger',
    );
    expect(toastElement('execute')?.getAttribute('data-toast-tone')).toBe('error');
    expect(toastElement('execute')?.textContent).toContain('请求超时');
    expect(toastElement('execute')?.textContent).toContain('(TIMEOUT)');
    expect(toastElement('response-cancelled')).toBeNull();
    expect(hasInlinePromptElement()).toBe(false);
  });

  it('switches sidebar modules from the rail by mouse and keyboard while preserving draft and history state', async () => {
    const itemA = historyEntry('exec-9', 'http://127.0.0.1:8787/history-a');
    const itemB = historyEntry('exec-10', 'http://127.0.0.1:8787/history-b');
    vi.mocked(desktopClient.historyList)
      .mockResolvedValueOnce({ items: [itemA], nextCursor: 'cursor-1' })
      .mockResolvedValueOnce({ items: [itemB], nextCursor: null });
    vi.mocked(desktopClient.executionReadBody).mockResolvedValue({
      executionId: 'exec-9',
      offset: '0',
      returnedBytes: '5',
      totalBytes: '5',
      eof: true,
      utf8Valid: true,
      dataBase64: btoa('hello'),
    });
    await renderLoaded();
    const requestRail = screen.getByRole('button', { name: '请求工作区' });
    const historyRail = screen.getByRole('button', { name: '历史' });
    expect(requestRail.tagName).toBe('BUTTON');
    expect(requestRail.getAttribute('aria-current')).toBe('page');
    expect(historyRail.getAttribute('aria-current')).toBeNull();
    expect(document.querySelector('.rail')?.getAttribute('aria-label')).toBe('模块');
    expect(screen.getByRole('button', { name: '新建' })).toBeTruthy();
    expect(screen.getByRole('button', { name: /127\.0\.0\.1:8787\/ok/ })).toBeTruthy();
    expect(screen.queryByRole('button', { name: /HTTP 200/ })).toBeNull();

    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/edited' },
    });
    expect(screen.getByText('未保存')).toBeTruthy();

    historyRail.focus();
    expect(document.activeElement).toBe(historyRail);
    fireEvent.keyDown(historyRail, { key: 'Enter' });
    expect(historyRail.getAttribute('aria-current')).toBe('page');
    expect(requestRail.getAttribute('aria-current')).toBeNull();
    expect(screen.queryByRole('button', { name: '新建' })).toBeNull();
    const historyButtonA = await screen.findByRole('button', { name: /8787\/history-a/ });
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/edited',
    );
    expect(screen.getByText('未保存')).toBeTruthy();

    fireEvent.click(historyButtonA);
    await waitFor(() => expect(screen.getByText('hello')).toBeTruthy());
    expect(historyButtonA.className).toContain('selected');
    expect(toastElements()).toHaveLength(0);

    fireEvent.click(screen.getByRole('button', { name: '加载更多' }));
    await waitFor(() =>
      expect(screen.getByRole('button', { name: /8787\/history-b/ })).toBeTruthy(),
    );
    expect(desktopClient.historyList).toHaveBeenLastCalledWith({ cursor: 'cursor-1', limit: 20 });

    fireEvent.click(requestRail);
    expect(screen.getByRole('button', { name: '新建' })).toBeTruthy();
    expect(screen.getByRole('button', { name: /127\.0\.0\.1:8787\/ok/ })).toBeTruthy();
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/edited',
    );
    expect(screen.getByText('未保存')).toBeTruthy();

    const historyCallsBefore = vi.mocked(desktopClient.historyList).mock.calls.length;
    fireEvent.keyDown(historyRail, { key: ' ' });
    expect(historyRail.getAttribute('aria-current')).toBe('page');
    expect(screen.getByRole('button', { name: /8787\/history-a/ })).toBeTruthy();
    expect(screen.getByRole('button', { name: /8787\/history-b/ })).toBeTruthy();
    expect(vi.mocked(desktopClient.historyList).mock.calls.length).toBe(historyCallsBefore);

    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect(screen.getByRole('button', { name: 'Request workspace' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'History' })).toBeTruthy();
    expect(document.querySelector('.rail')?.getAttribute('aria-label')).toBe('Modules');
  });

  it('updates the sidebar summary after request_load returns a changed URL (R-015)', async () => {
    const workspaceOld: WorkspaceOpenResponse = {
      ...baseWorkspace,
      requests: [
        { id: 'req-1', method: 'GET', url: 'http://127.0.0.1:8787/old', revision: 'rev-old' },
      ],
    };
    const updated: RequestDefinition = {
      ...baseDefinition,
      revision: 'rev-new',
      method: 'POST',
      url: 'http://127.0.0.1:8787/external',
    };
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspaceOld);
    vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(updated);
    await renderLoaded('http://127.0.0.1:8787/external');
    await waitFor(() =>
      expect(screen.getByRole('button', { name: /8787\/external/ })).toBeTruthy(),
    );
    const summary = screen.getByRole('button', { name: /8787\/external/ });
    expect(summary.textContent).toContain('POST');
    expect(summary.textContent).not.toContain('8787/old');
    expect(screen.queryByRole('button', { name: /8787\/old/ })).toBeNull();
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/external',
    );
  });

  it('updates the sidebar summary after a conflict reload from disk (R-015)', async () => {
    const workspaceOld: WorkspaceOpenResponse = {
      ...baseWorkspace,
      requests: [
        { id: 'req-1', method: 'GET', url: 'http://127.0.0.1:8787/old', revision: 'rev-old' },
      ],
    };
    const firstDefinition: RequestDefinition = {
      ...baseDefinition,
      revision: 'rev-old',
      url: 'http://127.0.0.1:8787/old',
    };
    const externalDefinition: RequestDefinition = {
      ...baseDefinition,
      revision: 'rev-external',
      url: 'http://127.0.0.1:8787/external',
    };
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspaceOld);
    vi.mocked(desktopClient.requestLoad)
      .mockReset()
      .mockResolvedValueOnce(firstDefinition)
      .mockResolvedValueOnce(externalDefinition);
    vi.mocked(desktopClient.requestSave)
      .mockReset()
      .mockRejectedValueOnce({
        code: 'SAVE_CONFLICT',
        message: 'conflict',
        retryable: false,
        fieldErrors: [],
        details: { currentRevision: 'rev-external' },
      });
    await renderLoaded('http://127.0.0.1:8787/old');
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/stale' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    fireEvent.click(await screen.findByRole('button', { name: '重新加载最新版本' }));
    fireEvent.click(await screen.findByRole('button', { name: '确认重新加载（丢弃草稿）' }));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/external',
      ),
    );
    await waitFor(() =>
      expect(screen.getByRole('button', { name: /8787\/external/ })).toBeTruthy(),
    );
    expect(screen.queryByRole('button', { name: /8787\/old/ })).toBeNull();
    expect(screen.getByText('已保存')).toBeTruthy();
    expect(toastElement('reload')?.getAttribute('data-toast-tone')).toBe('success');
    expect(toastElement('reload')?.textContent).toContain('已重新加载最新版本');
    expect(toastElement('save')).toBeNull();
    expect(toastElement('confirm')).toBeNull();
  });

  it('binds the unsaved tab dot and dirty badge to the dirty state', async () => {
    const saved: RequestDefinition = {
      ...baseDefinition,
      revision: 'rev-2',
      url: 'http://127.0.0.1:8787/saved',
    };
    vi.mocked(desktopClient.requestSave).mockResolvedValueOnce(saved);
    await renderLoaded();
    expect(document.querySelector('.tab-dot')).toBeNull();
    expect(document.querySelector('.dirty-badge')?.className).not.toContain('is-dirty');
    expect(screen.getByText('已保存')).toBeTruthy();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/saved' },
    });
    expect(document.querySelector('.tab-dot.is-dirty')?.className).toContain('is-dirty');
    expect(document.querySelector('.dirty-badge')?.className).toContain('is-dirty');
    expect(screen.getByText('未保存')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(screen.getByText('已保存')).toBeTruthy());
    expect(document.querySelector('.tab-dot')).toBeNull();
    expect(document.querySelector('.dirty-badge')?.className).not.toContain('is-dirty');
  });

  it('announces history paging, binary, truncation and header notes once per entry and clears them on a new selection', async () => {
    const itemA = historyEntry('exec-9', 'http://127.0.0.1:8787/a', {
      bodySizeBytes: '20',
      previewTruncated: true,
    });
    const itemB = historyEntry('exec-10', 'http://127.0.0.1:8787/b');
    vi.mocked(desktopClient.historyList).mockResolvedValue({
      items: [itemA, itemB],
      nextCursor: null,
    });
    vi.mocked(desktopClient.executionReadBody)
      .mockResolvedValueOnce({
        executionId: 'exec-9',
        offset: '0',
        returnedBytes: '10',
        totalBytes: '20',
        eof: false,
        utf8Valid: false,
        dataBase64: btoa('0123456789'),
      })
      .mockResolvedValueOnce({
        executionId: 'exec-10',
        offset: '0',
        returnedBytes: '5',
        totalBytes: '5',
        eof: true,
        utf8Valid: true,
        dataBase64: btoa('hello'),
      });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '历史' }));
    fireEvent.click(await screen.findByRole('button', { name: /8787\/a/ }));
    await waitFor(() => expect(toastElement('history-page')).not.toBeNull());
    expect(toastElement('history-page')?.textContent).toContain('正文分页：已显示 10/20 字节');
    expect(toastElement('history-page')?.getAttribute('data-toast-tone')).toBe('info');
    expect(toastElement('history-binary')?.getAttribute('data-toast-tone')).toBe('warning');
    expect(toastElement('history-binary')?.textContent).toContain('本页字节不是合法 UTF-8');
    expect(toastElement('history-truncated')?.getAttribute('data-toast-tone')).toBe('info');
    expect(toastElement('history-truncated')?.textContent).toContain('预览已截断');
    expect(toastElements()).toHaveLength(3);
    expect(hasInlinePromptElement()).toBe(false);

    fireEvent.click(screen.getByRole('tab', { name: '响应头' }));
    await waitFor(() => expect(toastElement('history-headers')).not.toBeNull());
    expect(toastElement('history-headers')?.textContent).toContain('M0 历史不持久化响应头。');
    expect(toastElements()).toHaveLength(4);
    expect(toastElements().map((element) => element.getAttribute('data-toast-key'))).toEqual([
      'history-page',
      'history-binary',
      'history-truncated',
      'history-headers',
    ]);
    fireEvent.click(screen.getByRole('tab', { name: '响应正文' }));
    fireEvent.click(screen.getByRole('tab', { name: '响应头' }));
    expect(toastElements()).toHaveLength(4);
    expect(screen.getAllByText(/M0 历史不持久化响应头/)).toHaveLength(1);

    fireEvent.click(screen.getByRole('button', { name: /8787\/b/ }));
    await waitFor(() => expect(screen.getByText('hello')).toBeTruthy());
    expect(toastElement('history-page')).toBeNull();
    expect(toastElement('history-binary')).toBeNull();
    expect(toastElement('history-truncated')).toBeNull();
    expect(toastElement('history-headers')).toBeNull();
    expect(toastElements()).toHaveLength(0);
  });

  it('reports history detail failures as error toasts and keeps only an empty state in the response', async () => {
    const readable = historyEntry('exec-20', 'http://127.0.0.1:8787/bad');
    const noBodyFailed = historyEntry('exec-21', 'http://127.0.0.1:8787/tls', {
      status: 'transportFailed',
      httpStatus: null,
      errorCode: 'TLS_ERROR',
      errorMessage: 'TLS handshake failed',
      hasBody: false,
    });
    const plainNoBody = historyEntry('exec-22', 'http://127.0.0.1:8787/empty', {
      status: 'cancelled',
      httpStatus: null,
      hasBody: false,
    });
    vi.mocked(desktopClient.historyList).mockResolvedValue({
      items: [readable, noBodyFailed, plainNoBody],
      nextCursor: null,
    });
    vi.mocked(desktopClient.executionReadBody).mockRejectedValueOnce(
      apiError('STORAGE_ERROR', 'blob missing'),
    );
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '历史' }));
    fireEvent.click(await screen.findByRole('button', { name: /8787\/bad/ }));
    await waitFor(() => expect(toastElement('history-detail')).not.toBeNull());
    expect(toastElement('history-detail')?.getAttribute('data-toast-tone')).toBe('error');
    expect(toastElement('history-detail')?.textContent).toContain('历史正文加载失败');
    expect(toastElement('history-detail')?.textContent).toContain('blob missing');
    expect(toastElement('history-detail')?.textContent).toContain('(STORAGE_ERROR)');
    expect(screen.getByText('正文不可用')).toBeTruthy();
    expect(document.querySelector('.response-content')?.textContent).toBe('正文不可用');
    expect(hasInlinePromptElement()).toBe(false);

    fireEvent.click(screen.getByRole('button', { name: /8787\/tls/ }));
    await waitFor(() =>
      expect(toastElement('history-detail')?.textContent).toContain('TLS 证书校验失败'),
    );
    expect(toastElement('history-detail')?.textContent).toContain('(TLS_ERROR)');
    expect(screen.getByText('该执行没有正文')).toBeTruthy();
    expect(document.querySelector('.response-content')?.textContent).toBe('该执行没有正文');
    expect(screen.queryByText(/网络传输失败/)).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: /8787\/empty/ }));
    await waitFor(() => expect(screen.getByText('该执行没有正文')).toBeTruthy());
    expect(toastElement('history-detail')).toBeNull();
    expect(toastElements()).toHaveLength(0);
  });

  it('shows history list failures as an error toast and replaces it with a success toast on explicit refresh', async () => {
    vi.mocked(desktopClient.historyList)
      .mockRejectedValueOnce(apiError('STORAGE_ERROR', 'history db locked'))
      .mockResolvedValueOnce({ items: [], nextCursor: null });
    await renderLoaded();
    await waitFor(() => expect(toastElement('history')).not.toBeNull());
    expect(toastElement('history')?.getAttribute('data-toast-tone')).toBe('error');
    expect(toastElement('history')?.textContent).toContain('历史加载失败');
    expect(toastElement('history')?.textContent).toContain('history db locked');
    fireEvent.click(screen.getByRole('button', { name: '历史' }));
    expect(screen.queryByText(/history db locked/, { selector: '.sidebar-note' })).toBeNull();
    expect(hasInlinePromptElement()).toBe(false);
    fireEvent.click(screen.getByRole('button', { name: '刷新历史' }));
    await waitFor(() =>
      expect(toastElement('history')?.getAttribute('data-toast-tone')).toBe('success'),
    );
    expect(toastElement('history')?.textContent).toContain('历史已刷新');
    expect(screen.queryByText(/history db locked/)).toBeNull();
  });

  it('shows a health recovery toast only for an explicit retry from a non-ready state', async () => {
    vi.mocked(desktopClient.healthCheck)
      .mockReset()
      .mockRejectedValueOnce(new Error('IPC unavailable'))
      .mockResolvedValue(healthOk);
    render(<App />);
    await waitFor(() => expect(healthStatus().textContent).toContain('连接失败'));
    expect(toastElements()).toHaveLength(0);
    fireEvent.click(screen.getByRole('button', { name: '重试健康检查' }));
    await waitFor(() => expect(healthStatus().textContent).toContain('已连接'));
    await waitFor(() => expect(toastElement('health')).not.toBeNull());
    expect(toastElement('health')?.getAttribute('data-toast-tone')).toBe('success');
    expect(toastElement('health')?.textContent).toContain('内核连接已恢复');
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(1));
    const healthToast = toastElement('health');
    expect(healthToast).not.toBeNull();
    if (healthToast) {
      fireEvent.click(within(healthToast).getByRole('button', { name: '关闭通知' }));
    }
    expect(toastElement('health')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: '重试健康检查' }));
    await waitFor(() => expect(desktopClient.healthCheck).toHaveBeenCalledTimes(3));
    await act(async () => {
      await Promise.resolve();
    });
    expect(toastElement('health')).toBeNull();
  });

  it('shows workspace load failures as an error toast and clears it after a successful retry', async () => {
    vi.mocked(desktopClient.workspaceOpen)
      .mockReset()
      .mockRejectedValueOnce(apiError('STORAGE_ERROR', 'Failed to lock workspace'))
      .mockResolvedValue(baseWorkspace);
    render(<App />);
    await waitFor(() => expect(toastElement('workspace')).not.toBeNull());
    expect(toastElement('workspace')?.getAttribute('data-toast-tone')).toBe('error');
    expect(toastElement('workspace')?.textContent).toContain('工作区加载失败');
    expect(toastElement('workspace')?.textContent).toContain('Failed to lock workspace');
    expect(screen.getByText('尚未打开工作区')).toBeTruthy();
    expect(hasInlinePromptElement()).toBe(false);
    fireEvent.click(screen.getByRole('button', { name: '重试健康检查' }));
    await waitFor(() => expect(screen.getByText('Local Workspace')).toBeTruthy());
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/ok',
      ),
    );
    expect(toastElement('workspace')).toBeNull();
    expect(toastElement('health')).toBeNull();
  });

  it('does not show success toasts for theme/language switches, request selection or a successful HTTP response', async () => {
    let emit: ((event: ExecutionEvent) => void) | null = null;
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (_params, onEvent) => {
      emit = onEvent;
      return { executionId: 'exec-ok' };
    });
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('主题'), { target: { value: 'light' } });
    expect(document.querySelector('.app')?.getAttribute('data-theme')).toBe('light');
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    fireEvent.change(screen.getByLabelText('Language'), { target: { value: 'zh' } });
    const loadsBeforeSelect = vi.mocked(desktopClient.requestLoad).mock.calls.length;
    fireEvent.click(screen.getByRole('button', { name: /127\.0\.0\.1:8787\/ok/ }));
    await flushMicrotasks(4);
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(loadsBeforeSelect);
    expect(toastElements()).toHaveLength(0);
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(1));
    act(() => {
      emit?.(startedEvent('exec-ok', 1));
      emit?.(completedEvent('exec-ok', 2, 200));
    });
    await waitFor(() => expect(screen.getByText(/200 OK/)).toBeTruthy());
    expect(toastElements()).toHaveLength(0);
    expect(hasInlinePromptElement()).toBe(false);
  });

  it('shows a send-rejection toast and clears it when a new execution starts', async () => {
    vi.mocked(desktopClient.requestExecute)
      .mockReset()
      .mockRejectedValueOnce(apiError('STORAGE_ERROR', 'Failed to persist execution metadata'))
      .mockReturnValueOnce(new Promise<ExecuteResponse>(() => undefined));
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(toastElement('request')).not.toBeNull());
    expect(toastElement('request')?.getAttribute('data-toast-tone')).toBe('error');
    expect(toastElement('request')?.textContent).toContain('Failed to persist execution metadata');
    expect(toastElement('execute')).toBeNull();
    expect(screen.getByText('尚无响应')).toBeTruthy();
    expect(hasInlinePromptElement()).toBe(false);
    await waitFor(() =>
      expect((screen.getByRole('button', { name: '发送' }) as HTMLButtonElement).disabled).toBe(
        false,
      ),
    );
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(2));
    expect(responsePane().dataset.executionPhase).toBe('starting');
    expect(toastElement('request')).toBeNull();
    expect(toastElements()).toHaveLength(0);
  });

  it('shows a localized save-conflict toast with a reload action while keeping the draft unsaved', async () => {
    vi.mocked(desktopClient.requestSave).mockRejectedValueOnce({
      code: 'SAVE_CONFLICT',
      message: 'conflict',
      retryable: false,
      fieldErrors: [],
      details: { currentRevision: 'rev-other' },
    });
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/stale-toast' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(toastElement('save')).not.toBeNull());
    const toast = toastElement('save');
    expect(toast?.getAttribute('data-toast-tone')).toBe('error');
    expect(toast?.getAttribute('role')).toBe('alert');
    expect(toast?.textContent).toContain('保存失败');
    expect(toast?.textContent).toContain('保存冲突');
    expect(
      toast ? within(toast).getByRole('button', { name: '重新加载最新版本' }) : null,
    ).not.toBeNull();
    expect(toastElements()).toHaveLength(1);
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(screen.getByText('未保存')).toBeTruthy();
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/stale-toast',
    );
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(1);
    expect(hasInlinePromptElement()).toBe(false);
  });
});

describe('V0.1-001 request editor enhancements', () => {
  beforeEach(() => {
    vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(baseWorkspace);
    vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestExecute).mockReset().mockResolvedValue({
      executionId: 'exec-1',
    });
    vi.mocked(desktopClient.requestCancel).mockReset().mockResolvedValue({
      executionId: 'exec-1',
      outcome: 'requested',
    });
    vi.mocked(desktopClient.historyList)
      .mockReset()
      .mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.executionReadBody).mockReset();
    vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentCreate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentUpdate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentDelete).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetActive)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentClearSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.authList).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authCreate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authUpdate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authDelete).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authSetSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authClearSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.collectionCreate).mockReset();
    vi.mocked(desktopClient.collectionUpdate).mockReset();
    vi.mocked(desktopClient.collectionDelete).mockReset();
    vi.mocked(desktopClient.folderCreate).mockReset();
    vi.mocked(desktopClient.folderUpdate).mockReset();
    vi.mocked(desktopClient.folderDelete).mockReset();
    vi.mocked(desktopClient.treeMove).mockReset();
    vi.mocked(desktopClient.requestDelete).mockReset();
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: {},
    });
  });

  afterEach(() => {
    vi.useRealTimers();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('offers all seven HTTP methods and sends the selected method with its color class', async () => {
    const capture: { draft: RequestDraft | null } = { draft: null };
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (params) => {
      capture.draft = params.draft;
      return { executionId: 'exec-method' };
    });
    await renderLoaded();
    const methodSelect = screen.getByLabelText('方法') as HTMLSelectElement;
    expect(Array.from(methodSelect.options).map((option) => option.value)).toEqual([
      'GET',
      'POST',
      'PUT',
      'DELETE',
      'PATCH',
      'HEAD',
      'OPTIONS',
    ]);
    fireEvent.change(methodSelect, { target: { value: 'PATCH' } });
    expect(methodSelect.value).toBe('PATCH');
    expect(methodSelect.className).toContain('method-patch');
    fireEvent.change(methodSelect, { target: { value: 'OPTIONS' } });
    expect(methodSelect.className).toContain('method-options');
    fireEvent.change(methodSelect, { target: { value: 'PATCH' } });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(capture.draft?.method).toBe('PATCH'));
    expect(capture.draft?.bodyKind).toBe('none');
  });

  it('edits, disables and deletes form-urlencoded fields and preserves them in save/execute drafts', async () => {
    const capture: {
      saved: RequestDraft | null;
      executed: RequestDraft | null;
    } = { saved: null, executed: null };
    vi.mocked(desktopClient.requestSave).mockImplementation(async (params) => {
      capture.saved = params.draft;
      return {
        formatVersion: 1,
        id: 'req-2',
        revision: 'rev-2',
        method: params.draft.method,
        url: params.draft.url,
        query: params.draft.query,
        headers: params.draft.headers,
        bodyKind: params.draft.bodyKind,
        body: params.draft.body,
        formFields: params.draft.formFields,
        preRequestScript: params.draft.preRequestScript,
        postResponseScript: params.draft.postResponseScript,
        timeoutMs: params.draft.timeoutMs,
        authRef: params.draft.authRef,
        pathParams: [],
        multipartFields: [],
        bodyFileName: null,
        graphqlVariables: '',
        graphqlOperationName: null,
        variables: params.draft.variables,
      };
    });
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (params) => {
      capture.executed = params.draft;
      return { executionId: 'exec-form' };
    });
    await renderLoaded();
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    const bodyType = screen.getByLabelText('正文类型') as HTMLSelectElement;
    expect(Array.from(bodyType.options).map((option) => option.value)).toEqual([
      'none',
      'json',
      'raw',
      'xml',
      'graphql',
      'formData',
      'formUrlEncoded',
      'binary',
    ]);
    fireEvent.change(bodyType, { target: { value: 'formUrlEncoded' } });
    expect(screen.queryByLabelText('正文内容')).toBeNull();

    const addField = screen.getByRole('button', { name: '添加字段' });
    fireEvent.click(addField);
    fireEvent.click(addField);
    fireEvent.click(addField);
    fireEvent.click(addField);

    const keys = () => screen.getAllByLabelText(/字段名 \d+/) as HTMLInputElement[];
    const values = () => screen.getAllByLabelText(/字段值 \d+/) as HTMLInputElement[];
    const enabled = () => screen.getAllByLabelText(/启用 \d+/) as HTMLInputElement[];

    fireEvent.change(keys()[0], { target: { value: 'na me&=' } });
    fireEvent.change(values()[0], { target: { value: 'a b中文+%' } });
    fireEvent.change(keys()[1], { target: { value: 'off' } });
    fireEvent.change(values()[1], { target: { value: 'skip' } });
    fireEvent.click(enabled()[1]);
    expect(enabled()[1].checked).toBe(false);
    fireEvent.change(keys()[2], { target: { value: 'tag' } });
    fireEvent.change(values()[2], { target: { value: '1' } });
    fireEvent.change(keys()[3], { target: { value: 'delete-me' } });
    fireEvent.change(values()[3], { target: { value: 'gone' } });
    fireEvent.click(screen.getByRole('button', { name: '删除 4' }));
    expect(keys()).toHaveLength(3);

    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(capture.saved).not.toBeNull());
    expect(capture.saved?.bodyKind).toBe('formUrlEncoded');
    expect(capture.saved?.formFields).toEqual([
      { key: 'na me&=', value: 'a b中文+%', enabled: true },
      { key: 'off', value: 'skip', enabled: false },
      { key: 'tag', value: '1', enabled: true },
    ]);

    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(capture.executed).not.toBeNull());
    expect(capture.executed?.formFields).toEqual(capture.saved?.formFields);

    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect((screen.getByLabelText('Body type') as HTMLSelectElement).value).toBe('formUrlEncoded');
    expect(screen.getByText('URL Encoded')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Add field' })).toBeTruthy();
    expect(screen.getByLabelText('Field name 1')).toBeTruthy();
    expect(screen.getByLabelText('Field value 1')).toBeTruthy();
    expect(screen.getByLabelText('Enabled 1')).toBeTruthy();
  });

  it('toggles raw/formatted JSON for JSON responses without mutating execution preview data', async () => {
    const capture: { emit: ((event: ExecutionEvent) => void) | null } = { emit: null };
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (_params, onEvent) => {
      capture.emit = onEvent;
      return { executionId: 'exec-json' };
    });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    const compact = '{"ok":true,"nested":{"items":[1,2]}}';
    await waitFor(() => expect(capture.emit).not.toBeNull());
    act(() => {
      capture.emit?.(startedEvent('exec-json', 1));
      capture.emit?.({
        type: 'responseMetadata',
        executionId: 'exec-json',
        sequence: '2',
        timestamp,
        statusCode: 200,
        headers: [{ key: 'Content-Type', value: 'application/json; charset=utf-8', enabled: true }],
      });
      capture.emit?.(previewEvent('exec-json', 3, compact));
      capture.emit?.(completedEvent('exec-json', 4, 200));
    });
    await waitFor(() => expect(screen.getByText('已完成')).toBeTruthy());

    const rawButton = screen.getByRole('button', { name: '原文' });
    const formattedButton = screen.getByRole('button', { name: '格式化' });
    expect(rawButton.getAttribute('aria-pressed')).toBe('true');
    expect(formattedButton.getAttribute('aria-pressed')).toBe('false');
    const pre = () => document.querySelector('.response-body') as HTMLElement;
    expect(pre().textContent).toBe(compact);
    expect(pre().dataset.responseView).toBe('raw');

    fireEvent.click(formattedButton);
    expect(formattedButton.getAttribute('aria-pressed')).toBe('true');
    expect(rawButton.getAttribute('aria-pressed')).toBe('false');
    expect(pre().textContent).toBe(JSON.stringify(JSON.parse(compact), null, 2));
    expect(pre().dataset.responseView).toBe('formatted');

    fireEvent.click(rawButton);
    expect(pre().textContent).toBe(compact);
    expect(pre().dataset.responseView).toBe('raw');
    expect(toastElement('response-format')).toBeNull();
  });

  it('hides the format toggle for non-JSON content types even when the body parses as JSON', async () => {
    const capture: { emit: ((event: ExecutionEvent) => void) | null } = { emit: null };
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (_params, onEvent) => {
      capture.emit = onEvent;
      return { executionId: 'exec-text' };
    });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(capture.emit).not.toBeNull());
    act(() => {
      capture.emit?.(startedEvent('exec-text', 1));
      capture.emit?.({
        type: 'responseMetadata',
        executionId: 'exec-text',
        sequence: '2',
        timestamp,
        statusCode: 200,
        headers: [{ key: 'Content-Type', value: 'text/plain', enabled: true }],
      });
      capture.emit?.(previewEvent('exec-text', 3, '{"looks":"json"}'));
      capture.emit?.(completedEvent('exec-text', 4, 200));
    });
    await waitFor(() => expect(screen.getByText('已完成')).toBeTruthy());
    expect(screen.queryByRole('button', { name: '原文' })).toBeNull();
    expect(screen.queryByRole('button', { name: '格式化' })).toBeNull();
    expect(document.querySelector('.response-body')?.textContent).toBe('{"looks":"json"}');
  });

  it('falls back to raw text and surfaces the parse error when JSON formatting fails', async () => {
    const capture: { emit: ((event: ExecutionEvent) => void) | null } = { emit: null };
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (_params, onEvent) => {
      capture.emit = onEvent;
      return { executionId: 'exec-invalid-json' };
    });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(capture.emit).not.toBeNull());
    act(() => {
      capture.emit?.(startedEvent('exec-invalid-json', 1));
      capture.emit?.({
        type: 'responseMetadata',
        executionId: 'exec-invalid-json',
        sequence: '2',
        timestamp,
        statusCode: 200,
        headers: [{ key: 'Content-Type', value: 'application/json', enabled: true }],
      });
      capture.emit?.(previewEvent('exec-invalid-json', 3, '{"broken":'));
      capture.emit?.(completedEvent('exec-invalid-json', 4, 200));
    });
    await waitFor(() => expect(screen.getByText('已完成')).toBeTruthy());
    fireEvent.click(screen.getByRole('button', { name: '格式化' }));
    expect(screen.getByRole('button', { name: '原文' }).getAttribute('aria-pressed')).toBe('true');
    expect(document.querySelector('.response-body')?.textContent).toBe('{"broken":');
    const toast = toastElement('response-format');
    expect(toast?.getAttribute('data-toast-tone')).toBe('error');
    expect(toast?.textContent).toContain('JSON 格式化失败，已回退原文');
    expect((toast?.textContent ?? '').length).toBeGreaterThan(
      'JSON 格式化失败，已回退原文: '.length,
    );

    fireEvent.click(screen.getByRole('button', { name: '原文' }));
    expect(toastElement('response-format')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: '格式化' }));
    await waitFor(() => expect(toastElement('response-format')).not.toBeNull());
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect(screen.getByRole('button', { name: 'Raw' }).getAttribute('aria-pressed')).toBe('true');
    expect(screen.getByRole('button', { name: 'Formatted' })).toBeTruthy();
    expect(toastElement('response-format')?.textContent).toContain(
      'JSON formatting failed; showing raw text',
    );
  });

  it('formats a loaded history slice without issuing another body read', async () => {
    const compact = '{"ok":true,"items":[1,2]}';
    vi.mocked(desktopClient.historyList).mockResolvedValue({
      items: [historyEntry('exec-history-json', 'http://127.0.0.1:8787/ok')],
      nextCursor: null,
    });
    vi.mocked(desktopClient.executionReadBody).mockResolvedValue({
      executionId: 'exec-history-json',
      offset: '0',
      returnedBytes: String(compact.length),
      totalBytes: String(compact.length),
      eof: true,
      utf8Valid: true,
      dataBase64: btoa(compact),
    });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '历史' }));
    fireEvent.click(await screen.findByRole('button', { name: /8787\/ok/ }));
    await waitFor(() =>
      expect(document.querySelector('.response-body')?.textContent).toBe(compact),
    );
    expect(desktopClient.executionReadBody).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole('button', { name: '格式化' }));
    expect(document.querySelector('.response-body')?.textContent).toBe(
      JSON.stringify(JSON.parse(compact), null, 2),
    );
    expect(desktopClient.executionReadBody).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByRole('button', { name: '原文' }));
    expect(document.querySelector('.response-body')?.textContent).toBe(compact);
    expect(desktopClient.executionReadBody).toHaveBeenCalledTimes(1);
  });
});

describe('V0.1-002 environments and variables', () => {
  beforeEach(() => {
    vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(baseWorkspace);
    vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestExecute).mockReset().mockResolvedValue({
      executionId: 'exec-1',
    });
    vi.mocked(desktopClient.requestCancel).mockReset().mockResolvedValue({
      executionId: 'exec-1',
      outcome: 'requested',
    });
    vi.mocked(desktopClient.historyList)
      .mockReset()
      .mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.executionReadBody).mockReset();
    vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentCreate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentUpdate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentDelete).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetActive)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentClearSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.authList).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authCreate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authUpdate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authDelete).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authSetSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authClearSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.collectionCreate).mockReset();
    vi.mocked(desktopClient.collectionUpdate).mockReset();
    vi.mocked(desktopClient.collectionDelete).mockReset();
    vi.mocked(desktopClient.folderCreate).mockReset();
    vi.mocked(desktopClient.folderUpdate).mockReset();
    vi.mocked(desktopClient.folderDelete).mockReset();
    vi.mocked(desktopClient.treeMove).mockReset();
    vi.mocked(desktopClient.requestDelete).mockReset();
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: {},
    });
  });

  afterEach(() => {
    vi.useRealTimers();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('loads environments, switches from the selector, and shows active variables in the panel', async () => {
    const staging = {
      id: 'env-staging',
      name: 'Staging',
      revision: 'env-rev-2',
      variables: [
        {
          key: 'host',
          enabled: true,
          valueKind: 'plain' as const,
          value: 'staging.local',
          secretRef: null,
          secretConfigured: false,
        },
        {
          key: 'disabledFlag',
          enabled: false,
          valueKind: 'plain' as const,
          value: 'off',
          secretRef: null,
          secretConfigured: false,
        },
      ],
    };
    const twoEnvironments: EnvironmentListResponse = {
      environments: [baseEnvironmentList.environments[0], staging],
      activeEnvironmentId: 'env-default',
    };
    const switched: EnvironmentListResponse = {
      ...twoEnvironments,
      activeEnvironmentId: 'env-staging',
    };
    vi.mocked(desktopClient.environmentList).mockResolvedValue(twoEnvironments);
    vi.mocked(desktopClient.environmentSetActive).mockResolvedValue(switched);
    await renderLoaded();
    const select = (await screen.findByLabelText('环境')) as HTMLSelectElement;
    expect(Array.from(select.options).map((option) => option.textContent)).toEqual([
      'Default',
      'Staging',
    ]);
    expect(select.value).toBe('env-default');

    fireEvent.change(select, { target: { value: 'env-staging' } });
    await waitFor(() =>
      expect(desktopClient.environmentSetActive).toHaveBeenCalledWith({
        environmentId: 'env-staging',
      }),
    );
    await waitFor(() => expect(select.value).toBe('env-staging'));
    fireEvent.click(screen.getByRole('button', { name: '管理环境' }));
    expect(screen.getByRole('dialog', { name: '环境与变量' })).toBeTruthy();
    expect((screen.getByLabelText('环境名称') as HTMLInputElement).value).toBe('Staging');
    expect((screen.getByLabelText('变量名 1') as HTMLInputElement).value).toBe('host');
    expect((screen.getByLabelText('变量值 1') as HTMLInputElement).value).toBe('staging.local');
    expect((screen.getByLabelText('启用 2') as HTMLInputElement).checked).toBe(false);
  });

  it('shows empty state, creates, renames, edits variables and saves the active environment', async () => {
    const emptyList: EnvironmentListResponse = { environments: [], activeEnvironmentId: null };
    const created: EnvironmentListResponse = {
      environments: [{ id: 'env-new', name: 'QA', revision: 'env-rev-9', variables: [] }],
      activeEnvironmentId: 'env-new',
    };
    const saved: EnvironmentListResponse = {
      environments: [
        {
          id: 'env-new',
          name: 'QA Plus',
          revision: 'env-rev-10',
          variables: [
            {
              key: 'base_url',
              enabled: true,
              valueKind: 'plain' as const,
              value: 'https://qa.example',
              secretRef: null,
              secretConfigured: false,
            },
          ],
        },
      ],
      activeEnvironmentId: 'env-new',
    };
    vi.mocked(desktopClient.environmentList).mockResolvedValue(emptyList);
    vi.mocked(desktopClient.environmentCreate).mockResolvedValue(created);
    vi.mocked(desktopClient.environmentUpdate).mockResolvedValue(saved);
    await renderLoaded();
    const select = (await screen.findByLabelText('环境')) as HTMLSelectElement;
    expect(select.disabled).toBe(true);
    expect(select.selectedOptions[0].textContent).toBe('无环境');
    fireEvent.click(screen.getByRole('button', { name: '新建环境' }));
    const createInput = screen.getByLabelText('新环境名称') as HTMLInputElement;
    await waitFor(() => expect(document.activeElement).toBe(createInput));
    expect(screen.getByText('尚无环境')).toBeTruthy();

    fireEvent.change(createInput, { target: { value: '  QA  ' } });
    fireEvent.click(screen.getByRole('button', { name: '创建环境' }));
    await waitFor(() =>
      expect(desktopClient.environmentCreate).toHaveBeenCalledWith({ name: 'QA' }),
    );
    await waitFor(() =>
      expect((screen.getByLabelText('环境名称') as HTMLInputElement).value).toBe('QA'),
    );
    expect(select.disabled).toBe(false);
    expect(select.value).toBe('env-new');
    expect(toastElement('environment')?.textContent).toContain('环境已创建');

    fireEvent.change(screen.getByLabelText('环境名称'), { target: { value: 'QA Plus' } });
    expect(screen.getByText('环境未保存')).toBeTruthy();
    expect((screen.getByRole('button', { name: '保存环境' }) as HTMLButtonElement).disabled).toBe(
      false,
    );
    fireEvent.click(screen.getByRole('button', { name: '添加变量' }));
    fireEvent.change(screen.getByLabelText('变量名 1'), {
      target: { value: 'base_url' },
    });
    fireEvent.change(screen.getByLabelText('变量值 1'), {
      target: { value: 'https://qa.example' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存环境' }));
    await waitFor(() =>
      expect(desktopClient.environmentUpdate).toHaveBeenCalledWith({
        environmentId: 'env-new',
        name: 'QA Plus',
        variables: [
          {
            key: 'base_url',
            enabled: true,
            valueKind: 'plain' as const,
            value: 'https://qa.example',
            secretRef: null,
            secretConfigured: false,
          },
        ],
        baseRevision: 'env-rev-9',
      }),
    );
    await waitFor(() =>
      expect(document.querySelector('.environment-dirty-badge')?.textContent).toBe('环境已保存'),
    );
    expect((screen.getByRole('button', { name: '保存环境' }) as HTMLButtonElement).disabled).toBe(
      true,
    );
    expect((screen.getByLabelText('环境名称') as HTMLInputElement).value).toBe('QA Plus');
  });

  it('blocks switching and creation while dirty and reverts edits', async () => {
    const staging = {
      id: 'env-staging',
      name: 'Staging',
      revision: 'env-rev-2',
      variables: [],
    };
    const twoEnvironments: EnvironmentListResponse = {
      environments: [baseEnvironmentList.environments[0], staging],
      activeEnvironmentId: 'env-default',
    };
    vi.mocked(desktopClient.environmentList).mockResolvedValue(twoEnvironments);
    await renderLoaded();
    const select = (await screen.findByLabelText('环境')) as HTMLSelectElement;
    fireEvent.click(screen.getByRole('button', { name: '管理环境' }));
    fireEvent.change(screen.getByLabelText('环境名称'), { target: { value: 'Changed' } });
    expect(screen.getByText('环境未保存')).toBeTruthy();

    fireEvent.change(select, { target: { value: 'env-staging' } });
    expect(desktopClient.environmentSetActive).not.toHaveBeenCalled();
    expect(toastElement('environment')?.textContent).toContain('请先保存或还原环境编辑再切换');
    expect(select.value).toBe('env-default');
    expect((screen.getByLabelText('新环境名称') as HTMLInputElement).disabled).toBe(true);

    fireEvent.click(screen.getByRole('button', { name: '还原' }));
    expect((screen.getByLabelText('环境名称') as HTMLInputElement).value).toBe('Default');
    expect(screen.getByText('环境已保存')).toBeTruthy();
    expect((screen.getByLabelText('新环境名称') as HTMLInputElement).disabled).toBe(false);
  });

  it('confirms deletion on the safe option, supports Escape/Tab, deletes and applies fallback', async () => {
    const staging = {
      id: 'env-staging',
      name: 'Staging',
      revision: 'env-rev-2',
      variables: [],
    };
    const twoEnvironments: EnvironmentListResponse = {
      environments: [baseEnvironmentList.environments[0], staging],
      activeEnvironmentId: 'env-default',
    };
    const afterDelete: EnvironmentListResponse = {
      environments: [staging],
      activeEnvironmentId: 'env-staging',
    };
    vi.mocked(desktopClient.environmentList).mockResolvedValue(twoEnvironments);
    vi.mocked(desktopClient.environmentDelete).mockResolvedValue(afterDelete);
    await renderLoaded();
    fireEvent.click(await screen.findByRole('button', { name: '管理环境' }));
    const deleteButton = screen.getByRole('button', { name: '删除环境' }) as HTMLButtonElement;
    fireEvent.click(deleteButton);
    const dialog = await screen.findByRole('alertdialog', { name: /删除环境会移除/ });
    const cancel = within(dialog).getByRole('button', { name: '取消删除' });
    const confirm = within(dialog).getByRole('button', { name: '确认删除环境' });
    await waitFor(() => expect(document.activeElement).toBe(cancel));
    expect(dialog.textContent).toContain('Default');
    fireEvent.keyDown(dialog, { key: 'Tab' });
    expect(document.activeElement).toBe(confirm);
    fireEvent.keyDown(dialog, { key: 'Tab' });
    expect(document.activeElement).toBe(cancel);

    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(toastElement('env-confirm')).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(deleteButton));
    expect(desktopClient.environmentDelete).not.toHaveBeenCalled();

    fireEvent.click(deleteButton);
    const reopened = await screen.findByRole('alertdialog', { name: /删除环境会移除/ });
    fireEvent.click(within(reopened).getByRole('button', { name: '确认删除环境' }));
    await waitFor(() =>
      expect(desktopClient.environmentDelete).toHaveBeenCalledWith({
        environmentId: 'env-default',
      }),
    );
    await waitFor(() =>
      expect((screen.getByLabelText('环境') as HTMLSelectElement).value).toBe('env-staging'),
    );
    await waitFor(() =>
      expect((screen.getByLabelText('环境名称') as HTMLInputElement).value).toBe('Staging'),
    );
    expect(toastElement('env-confirm')).toBeNull();
    expect(toastElement('environment')?.textContent).toContain('环境已删除');
  });

  it('keeps edits dirty on SAVE_CONFLICT and refreshes the saved baseline list', async () => {
    const latest: EnvironmentListResponse = {
      environments: [
        {
          id: 'env-default',
          name: 'Default Remote',
          revision: 'env-rev-2',
          variables: [],
        },
      ],
      activeEnvironmentId: 'env-default',
    };
    vi.mocked(desktopClient.environmentList)
      .mockResolvedValueOnce(baseEnvironmentList)
      .mockResolvedValueOnce(latest);
    vi.mocked(desktopClient.environmentUpdate).mockRejectedValue(
      apiError('SAVE_CONFLICT', 'conflict'),
    );
    await renderLoaded();
    fireEvent.click(await screen.findByRole('button', { name: '管理环境' }));
    fireEvent.change(screen.getByLabelText('环境名称'), { target: { value: 'Renamed' } });
    fireEvent.click(screen.getByRole('button', { name: '保存环境' }));
    await waitFor(() => expect(toastElement('environment')?.textContent).toContain('保存冲突'));
    expect(screen.getByText('环境未保存')).toBeTruthy();
    expect((screen.getByLabelText('环境名称') as HTMLInputElement).value).toBe('Renamed');
    await waitFor(() => expect(desktopClient.environmentList).toHaveBeenCalledTimes(2));
  });

  it('shows only unresolved variable names in field toasts for save and execute', async () => {
    const unresolved: ApiError = {
      code: 'VARIABLE_UNRESOLVED',
      message: 'Unresolved variable: host',
      retryable: false,
      fieldErrors: [{ field: 'url', message: 'Unresolved variable: host' }],
      details: null,
    };
    vi.mocked(desktopClient.requestSave).mockRejectedValueOnce(unresolved);
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://{{host}}/{{missing}}' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(toastElement('field')).not.toBeNull());
    const saveToast = toastElement('field') as HTMLElement;
    expect(saveToast.textContent).toContain('存在未解析的变量');
    expect(saveToast.textContent).toContain('url: Unresolved variable: host');
    expect(saveToast.textContent).not.toContain('http://');
    expect(saveToast.textContent).not.toContain('missing');

    vi.mocked(desktopClient.requestExecute).mockRejectedValueOnce(unresolved);
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(toastElement('field')?.textContent).toContain('存在未解析的变量'));
    expect(toastElement('field')?.textContent).toContain('url: Unresolved variable: host');
  });

  it('reports switching failure and keeps the previous active environment', async () => {
    const staging = {
      id: 'env-staging',
      name: 'Staging',
      revision: 'env-rev-2',
      variables: [],
    };
    const twoEnvironments: EnvironmentListResponse = {
      environments: [baseEnvironmentList.environments[0], staging],
      activeEnvironmentId: 'env-default',
    };
    vi.mocked(desktopClient.environmentList).mockResolvedValue(twoEnvironments);
    vi.mocked(desktopClient.environmentSetActive).mockRejectedValue(
      apiError('ENVIRONMENT_NOT_FOUND', 'environment missing'),
    );
    await renderLoaded();
    const select = (await screen.findByLabelText('环境')) as HTMLSelectElement;
    fireEvent.change(select, { target: { value: 'env-staging' } });
    await waitFor(() => expect(toastElement('environment')?.textContent).toContain('切换环境失败'));
    expect(toastElement('environment')?.textContent).toContain('环境不存在或已被删除');
    expect(select.value).toBe('env-default');
  });

  it('keeps the workspace usable when environments fail and localizes the empty state in English', async () => {
    vi.mocked(desktopClient.environmentList).mockRejectedValueOnce(apiError('INTERNAL', 'boom'));
    await renderLoaded();
    expect(toastElement('environment')?.textContent).toContain('环境加载失败');
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect(toastElement('environment')?.textContent).toContain('Failed to load environments');
    expect(screen.getByLabelText('Environment')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: 'New environment' }));
    const dialog = screen.getByRole('dialog', { name: 'Environments & variables' });
    expect(within(dialog).getByText('No environments yet')).toBeTruthy();
    expect(within(dialog).getByLabelText('New environment name')).toBeTruthy();
    fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(screen.queryByRole('dialog', { name: 'Environments & variables' })).toBeNull();
  });

  it('localizes the active environment editor and variable editor in English', async () => {
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    fireEvent.click(await screen.findByRole('button', { name: 'Manage environments' }));
    const dialog = screen.getByRole('dialog', { name: 'Environments & variables' });
    expect(within(dialog).getByText('Environment variables')).toBeTruthy();
    expect((within(dialog).getByLabelText('Environment name') as HTMLInputElement).value).toBe(
      'Default',
    );
    expect((within(dialog).getByLabelText('Variable name 1') as HTMLInputElement).value).toBe(
      'host',
    );
    expect(within(dialog).getByRole('button', { name: 'Save environment' })).toBeTruthy();
    expect(within(dialog).getByRole('button', { name: 'Delete environment' })).toBeTruthy();
    fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(screen.queryByRole('dialog', { name: 'Environments & variables' })).toBeNull();
  });
});

describe('V0.1-003 authentication and keychain', () => {
  const bearerAuth: AuthConfig = {
    id: 'auth-0123456789abcdef0123456789abcdef',
    name: 'GitHub',
    type: 'bearer',
    revision: 'auth-rev-1',
    tokenSecretRef: 'keychain://apix-rust/auth/auth-0123456789abcdef0123456789abcdef/token',
    username: null,
    passwordSecretRef: null,
    apiKeyName: null,
    apiKeyLocation: null,
    apiKeyValueSecretRef: null,
    secretConfigured: false,
  };
  const basicAuth: AuthConfig = {
    id: 'auth-11111111111111111111111111111111',
    name: 'Basic auth',
    type: 'basic',
    revision: 'auth-rev-1',
    tokenSecretRef: null,
    username: 'alice',
    passwordSecretRef: 'keychain://apix-rust/auth/auth-11111111111111111111111111111111/password',
    apiKeyName: null,
    apiKeyLocation: null,
    apiKeyValueSecretRef: null,
    secretConfigured: false,
  };
  const apiKeyAuth: AuthConfig = {
    id: 'auth-22222222222222222222222222222222',
    name: 'Header key',
    type: 'apiKey',
    revision: 'auth-rev-1',
    tokenSecretRef: null,
    username: null,
    passwordSecretRef: null,
    apiKeyName: 'X-Api-Key',
    apiKeyLocation: 'header',
    apiKeyValueSecretRef: 'keychain://apix-rust/auth/auth-22222222222222222222222222222222/apiKey',
    secretConfigured: false,
  };

  function authListOf(...configs: AuthConfig[]): AuthListResponse {
    return { authConfigs: configs };
  }

  function authRow(authId: string): HTMLElement {
    const row = document.querySelector(`.auth-item[data-auth-id="${authId}"]`);
    if (!(row instanceof HTMLElement)) throw new Error(`missing auth row ${authId}`);
    return row;
  }

  beforeEach(() => {
    vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(baseWorkspace);
    vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestExecute).mockReset().mockResolvedValue({
      executionId: 'exec-1',
    });
    vi.mocked(desktopClient.requestCancel).mockReset().mockResolvedValue({
      executionId: 'exec-1',
      outcome: 'requested',
    });
    vi.mocked(desktopClient.historyList)
      .mockReset()
      .mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.executionReadBody).mockReset();
    vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentCreate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentUpdate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentDelete).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetActive)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentClearSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.authList).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authCreate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authUpdate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authDelete).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authSetSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authClearSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.collectionCreate).mockReset();
    vi.mocked(desktopClient.collectionUpdate).mockReset();
    vi.mocked(desktopClient.collectionDelete).mockReset();
    vi.mocked(desktopClient.folderCreate).mockReset();
    vi.mocked(desktopClient.folderUpdate).mockReset();
    vi.mocked(desktopClient.folderDelete).mockReset();
    vi.mocked(desktopClient.treeMove).mockReset();
    vi.mocked(desktopClient.requestDelete).mockReset();
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: {},
    });
  });

  afterEach(() => {
    vi.useRealTimers();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('lists auth configs in the request dropdown, sends authRef, and localizes in English', async () => {
    vi.mocked(desktopClient.authList).mockResolvedValue(authListOf(bearerAuth));
    const capture: { executed: RequestDraft | null } = { executed: null };
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (params) => {
      capture.executed = params.draft;
      return { executionId: 'exec-auth' };
    });
    await renderLoaded();
    expect(desktopClient.authList).toHaveBeenCalledTimes(1);
    const select = screen.getByLabelText('请求认证') as HTMLSelectElement;
    expect(Array.from(select.options).map((option) => [option.value, option.textContent])).toEqual([
      ['inherit', '继承上级'],
      ['none', '无认证'],
      ['config', '认证配置'],
    ]);
    expect(select.value).toBe('none');
    fireEvent.change(select, { target: { value: 'config' } });
    const configSelect = screen.getByLabelText('选择认证配置') as HTMLSelectElement;
    fireEvent.change(configSelect, { target: { value: bearerAuth.id } });
    expect(select.value).toBe('config');
    expect(configSelect.value).toBe(bearerAuth.id);
    expect(screen.getByText('未保存')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(capture.executed?.authRef).toBe(bearerAuth.id));

    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    const englishSelect = screen.getByLabelText('Request auth') as HTMLSelectElement;
    expect(englishSelect.value).toBe('config');
    expect(Array.from(englishSelect.options).map((option) => option.textContent)).toEqual([
      'Inherit from parent',
      'No auth',
      'Auth config',
    ]);
    expect(screen.getByRole('button', { name: 'Manage auth' })).toBeTruthy();
  });

  it('opens the auth panel, creates bearer/basic/apiKey configs, and closes with Escape', async () => {
    vi.mocked(desktopClient.authCreate).mockResolvedValueOnce(authListOf(bearerAuth));
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '管理认证' }));
    const dialog = screen.getByRole('dialog', { name: '认证配置' });
    expect(within(dialog).getByText('尚无认证配置')).toBeTruthy();
    expect(document.activeElement).toBe(within(dialog).getByLabelText('认证名称'));

    fireEvent.change(within(dialog).getByLabelText('认证名称'), {
      target: { value: 'GitHub' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建认证' }));
    await waitFor(() =>
      expect(desktopClient.authCreate).toHaveBeenCalledWith({
        name: 'GitHub',
        type: 'bearer',
        username: null,
        apiKeyName: null,
        apiKeyLocation: null,
      }),
    );
    await waitFor(() => expect(toastElement('auth')?.textContent).toContain('认证已创建'));
    const bearerRow = authRow(bearerAuth.id);
    expect(within(bearerRow).getByText('GitHub')).toBeTruthy();
    expect(within(bearerRow).getByText('Bearer')).toBeTruthy();
    expect(within(bearerRow).getByText('未设置')).toBeTruthy();

    vi.mocked(desktopClient.authCreate).mockResolvedValueOnce(authListOf(bearerAuth, basicAuth));
    fireEvent.change(within(dialog).getByLabelText('认证类型'), { target: { value: 'basic' } });
    fireEvent.change(within(dialog).getByLabelText('认证名称'), {
      target: { value: 'Basic auth' },
    });
    fireEvent.change(within(dialog).getByLabelText('用户名'), { target: { value: 'alice' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建认证' }));
    await waitFor(() =>
      expect(desktopClient.authCreate).toHaveBeenLastCalledWith({
        name: 'Basic auth',
        type: 'basic',
        username: 'alice',
        apiKeyName: null,
        apiKeyLocation: null,
      }),
    );
    await waitFor(() => expect(authRow(basicAuth.id)).not.toBeNull());

    vi.mocked(desktopClient.authCreate).mockResolvedValueOnce(
      authListOf(bearerAuth, basicAuth, apiKeyAuth),
    );
    fireEvent.change(within(dialog).getByLabelText('认证类型'), { target: { value: 'apiKey' } });
    fireEvent.change(within(dialog).getByLabelText('认证名称'), {
      target: { value: 'Header key' },
    });
    fireEvent.change(within(dialog).getByLabelText('API Key 名称'), {
      target: { value: 'X-Api-Key' },
    });
    fireEvent.change(within(dialog).getByLabelText('注入位置'), { target: { value: 'query' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建认证' }));
    await waitFor(() =>
      expect(desktopClient.authCreate).toHaveBeenLastCalledWith({
        name: 'Header key',
        type: 'apiKey',
        username: null,
        apiKeyName: 'X-Api-Key',
        apiKeyLocation: 'query',
      }),
    );
    await waitFor(() => expect(authRow(apiKeyAuth.id)).not.toBeNull());
    expect(within(authRow(apiKeyAuth.id)).getByText('API Key')).toBeTruthy();

    fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(screen.queryByRole('dialog', { name: '认证配置' })).toBeNull();
  });

  it('renames with baseRevision, confirms deletion through a focus-trapped Toast, and clears selection', async () => {
    const renamed: AuthConfig = {
      ...bearerAuth,
      name: 'GitHub Prod',
      revision: 'auth-rev-2',
      secretConfigured: true,
    };
    vi.mocked(desktopClient.authList).mockResolvedValue(authListOf(bearerAuth, basicAuth));
    vi.mocked(desktopClient.authUpdate).mockResolvedValue(authListOf(renamed, basicAuth));
    vi.mocked(desktopClient.authDelete).mockResolvedValue(authListOf(renamed));
    await renderLoaded();

    const select = screen.getByLabelText('请求认证') as HTMLSelectElement;
    fireEvent.change(select, { target: { value: 'config' } });
    fireEvent.change(screen.getByLabelText('选择认证配置'), {
      target: { value: basicAuth.id },
    });
    fireEvent.click(screen.getByRole('button', { name: '管理认证' }));
    const dialog = screen.getByRole('dialog', { name: '认证配置' });
    const bearerRow = authRow(bearerAuth.id);
    fireEvent.click(within(bearerRow).getByRole('button', { name: '编辑' }));
    fireEvent.change(within(bearerRow).getByLabelText('认证名称'), {
      target: { value: 'GitHub Prod' },
    });
    fireEvent.click(within(bearerRow).getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(desktopClient.authUpdate).toHaveBeenCalledWith({
        authId: bearerAuth.id,
        name: 'GitHub Prod',
        type: 'bearer',
        username: null,
        apiKeyName: null,
        apiKeyLocation: null,
        baseRevision: 'auth-rev-1',
      }),
    );
    await waitFor(() => expect(toastElement('auth')?.textContent).toContain('认证已保存'));
    expect(within(authRow(bearerAuth.id)).getByText('GitHub Prod')).toBeTruthy();
    expect(within(authRow(bearerAuth.id)).getByText('已设置')).toBeTruthy();

    const deleteButton = within(authRow(basicAuth.id)).getByRole('button', {
      name: '删除',
    }) as HTMLButtonElement;
    deleteButton.focus();
    fireEvent.click(deleteButton);
    const confirmToast = toastElement('auth-confirm') as HTMLElement;
    expect(confirmToast).not.toBeNull();
    expect(confirmToast.getAttribute('role')).toBe('alertdialog');
    expect(confirmToast.textContent).toContain('删除认证会同时清理');
    expect(confirmToast.textContent).toContain('Basic auth');
    const cancelButton = within(confirmToast).getByRole('button', { name: '取消删除' });
    expect(document.activeElement).toBe(cancelButton);
    fireEvent.keyDown(confirmToast, { key: 'Tab' });
    expect(document.activeElement).toBe(
      within(confirmToast).getByRole('button', { name: '确认删除认证' }),
    );
    fireEvent.keyDown(confirmToast, { key: 'Tab' });
    expect(document.activeElement).toBe(cancelButton);

    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(toastElement('auth-confirm')).toBeNull());
    expect(desktopClient.authDelete).not.toHaveBeenCalled();
    await waitFor(() => expect(document.activeElement).toBe(deleteButton));

    fireEvent.click(deleteButton);
    fireEvent.click(
      within(toastElement('auth-confirm') as HTMLElement).getByRole('button', {
        name: '确认删除认证',
      }),
    );
    await waitFor(() =>
      expect(desktopClient.authDelete).toHaveBeenCalledWith({ authId: basicAuth.id }),
    );
    await waitFor(() => expect(toastElement('auth')?.textContent).toContain('认证已删除'));
    expect(document.querySelector(`.auth-item[data-auth-id="${basicAuth.id}"]`)).toBeNull();
    await waitFor(() =>
      expect((screen.getByLabelText('请求认证') as HTMLSelectElement).value).toBe('none'),
    );
    expect(dialog).toBeTruthy();
  });

  it('saves, updates and clears secrets while showing only configured status and never the plaintext', async () => {
    const configured: AuthConfig = { ...bearerAuth, secretConfigured: true };
    vi.mocked(desktopClient.authList).mockResolvedValue(authListOf(bearerAuth));
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '管理认证' }));
    const dialog = screen.getByRole('dialog', { name: '认证配置' });
    expect(dialog).toBeTruthy();

    let row = authRow(bearerAuth.id);
    expect(within(row).getByText('未设置')).toBeTruthy();
    expect(
      (within(row).getByRole('button', { name: '清除密钥' }) as HTMLButtonElement).disabled,
    ).toBe(true);
    const secretInput = within(row).getByLabelText('密钥 GitHub') as HTMLInputElement;
    expect(secretInput.type).toBe('password');

    const firstSecret = 'synthetic-ui-secret-one';
    fireEvent.change(secretInput, { target: { value: firstSecret } });
    vi.mocked(desktopClient.authSetSecret).mockResolvedValueOnce(authListOf(configured));
    fireEvent.click(within(row).getByRole('button', { name: '保存密钥' }));
    await waitFor(() =>
      expect(desktopClient.authSetSecret).toHaveBeenCalledWith({
        authId: bearerAuth.id,
        value: firstSecret,
      }),
    );
    await waitFor(() => expect(toastElement('auth')?.textContent).toContain('密钥已保存'));
    expect(document.body.textContent).not.toContain(firstSecret);
    expect(document.body.innerHTML).not.toContain(firstSecret);
    row = authRow(bearerAuth.id);
    expect(within(row).getByText('已设置')).toBeTruthy();
    const clearedInput = within(row).getByLabelText('密钥 GitHub') as HTMLInputElement;
    expect(clearedInput.value).toBe('');
    expect(
      (within(row).getByRole('button', { name: '清除密钥' }) as HTMLButtonElement).disabled,
    ).toBe(false);

    const secondSecret = 'synthetic-ui-secret-two';
    fireEvent.change(clearedInput, { target: { value: secondSecret } });
    vi.mocked(desktopClient.authSetSecret).mockResolvedValueOnce(authListOf(configured));
    fireEvent.click(within(row).getByRole('button', { name: '保存密钥' }));
    await waitFor(() =>
      expect(desktopClient.authSetSecret).toHaveBeenLastCalledWith({
        authId: bearerAuth.id,
        value: secondSecret,
      }),
    );
    await waitFor(() =>
      expect(
        (within(authRow(bearerAuth.id)).getByLabelText('密钥 GitHub') as HTMLInputElement).value,
      ).toBe(''),
    );
    expect(document.body.innerHTML).not.toContain(secondSecret);

    row = authRow(bearerAuth.id);
    vi.mocked(desktopClient.authClearSecret).mockResolvedValueOnce(authListOf(bearerAuth));
    fireEvent.click(within(row).getByRole('button', { name: '清除密钥' }));
    await waitFor(() =>
      expect(desktopClient.authClearSecret).toHaveBeenCalledWith({ authId: bearerAuth.id }),
    );
    await waitFor(() => expect(toastElement('auth')?.textContent).toContain('密钥已清除'));
    expect(within(authRow(bearerAuth.id)).getByText('未设置')).toBeTruthy();

    vi.mocked(desktopClient.authSetSecret).mockRejectedValueOnce(
      apiError('KEYCHAIN_UNAVAILABLE', 'OS keychain is unavailable'),
    );
    row = authRow(bearerAuth.id);
    const thirdSecret = 'synthetic-ui-secret-three';
    fireEvent.change(within(row).getByLabelText('密钥 GitHub'), {
      target: { value: thirdSecret },
    });
    fireEvent.click(within(row).getByRole('button', { name: '保存密钥' }));
    await waitFor(() =>
      expect(toastElement('auth')?.textContent).toContain('系统 Keychain 不可用，密钥未写入'),
    );
    expect(toastElement('auth')?.textContent).not.toContain(thirdSecret);
    expect(document.body.textContent).not.toContain(thirdSecret);
    // A failed save keeps the user's typed value only inside the masked password input.
    const failedInput = within(authRow(bearerAuth.id)).getByLabelText(
      '密钥 GitHub',
    ) as HTMLInputElement;
    expect(failedInput.type).toBe('password');
  });

  it('shows localized auth header conflict and secret error mappings', async () => {
    const conflict: ApiError = {
      code: 'INVALID_INPUT',
      message: 'Request validation failed',
      retryable: false,
      fieldErrors: [{ field: 'headers[1].value', message: 'Header conflicts with authentication' }],
      details: null,
    };
    vi.mocked(desktopClient.authList).mockResolvedValue(authListOf(bearerAuth));
    vi.mocked(desktopClient.requestLoad).mockResolvedValue({
      ...baseDefinition,
      headers: [
        { key: 'Accept', value: 'application/json', enabled: true },
        { key: 'Authorization', value: 'Bearer manual', enabled: true },
      ],
    });
    vi.mocked(desktopClient.requestSave).mockRejectedValueOnce(conflict);
    vi.mocked(desktopClient.requestExecute).mockRejectedValueOnce(conflict);
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求认证'), { target: { value: bearerAuth.id } });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(toastElement('field')).not.toBeNull());
    expect(toastElement('field')?.textContent).toContain('请求头与认证注入冲突');
    expect(toastElement('field')?.textContent).toContain('headers[1].value: 请求头与认证注入冲突');

    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(1));
    await waitFor(() =>
      expect(toastElement('field')?.textContent).toContain('请求头与认证注入冲突'),
    );

    vi.mocked(desktopClient.requestExecute).mockRejectedValueOnce(
      apiError('SECRET_NOT_FOUND', 'Secret was not found'),
    );
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(toastElement('request')?.textContent).toContain('未找到密钥，请先写入密钥'),
    );

    vi.mocked(desktopClient.requestExecute).mockRejectedValueOnce(
      apiError('AUTH_NOT_FOUND', 'Authentication configuration was not found'),
    );
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(toastElement('request')?.textContent).toContain('认证配置不存在或已被删除'),
    );
  });

  it('localizes the auth panel and delete confirmation in English', async () => {
    vi.mocked(desktopClient.authList).mockResolvedValue(
      authListOf({ ...bearerAuth, secretConfigured: true }),
    );
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    fireEvent.click(screen.getByRole('button', { name: 'Manage auth' }));
    const dialog = screen.getByRole('dialog', { name: 'Authentication' });
    expect(within(dialog).getByRole('button', { name: 'Create auth' })).toBeTruthy();
    const row = authRow(bearerAuth.id);
    expect(within(row).getByText('Configured')).toBeTruthy();
    expect(within(row).getByLabelText('Secret GitHub')).toBeTruthy();
    fireEvent.click(within(row).getByRole('button', { name: 'Delete' }));
    const confirmToast = toastElement('auth-confirm') as HTMLElement;
    expect(confirmToast.textContent).toContain(
      'Deleting this auth config also removes its secret from the OS keychain',
    );
    expect(within(confirmToast).getByRole('button', { name: 'Cancel' })).toBeTruthy();
    expect(within(confirmToast).getByRole('button', { name: 'Delete auth' })).toBeTruthy();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Close authentication panel' }));
    expect(screen.queryByRole('dialog', { name: 'Authentication' })).toBeNull();
  });

  it('closes the auth panel when the environment panel opens', async () => {
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '管理认证' }));
    expect(screen.getByRole('dialog', { name: '认证配置' })).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '管理环境' }));
    expect(screen.queryByRole('dialog', { name: '认证配置' })).toBeNull();
    expect(screen.getByRole('dialog', { name: '环境与变量' })).toBeTruthy();
  });
});

describe('V0.1-004 secret environment variables', () => {
  const secretRefUri = 'keychain://apix-rust/env/env-default/api_token';
  const plainHost = {
    key: 'host',
    enabled: true,
    valueKind: 'plain' as const,
    value: '127.0.0.1',
    secretRef: null,
    secretConfigured: false,
  };
  const secretToken = {
    key: 'api_token',
    enabled: true,
    valueKind: 'secret' as const,
    value: null,
    secretRef: secretRefUri,
    secretConfigured: false,
  };

  function listWith(
    revision: string,
    variables: EnvironmentListResponse['environments'][number]['variables'],
  ): EnvironmentListResponse {
    return {
      environments: [{ id: 'env-default', name: 'Default', revision, variables }],
      activeEnvironmentId: 'env-default',
    };
  }

  beforeEach(() => {
    vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(baseWorkspace);
    vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestExecute).mockReset().mockResolvedValue({
      executionId: 'exec-1',
    });
    vi.mocked(desktopClient.requestCancel).mockReset().mockResolvedValue({
      executionId: 'exec-1',
      outcome: 'requested',
    });
    vi.mocked(desktopClient.historyList)
      .mockReset()
      .mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.executionReadBody).mockReset();
    vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentCreate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentUpdate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentDelete).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetActive)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentClearSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.authList).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authCreate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authUpdate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authDelete).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authSetSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authClearSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.collectionCreate).mockReset();
    vi.mocked(desktopClient.collectionUpdate).mockReset();
    vi.mocked(desktopClient.collectionDelete).mockReset();
    vi.mocked(desktopClient.folderCreate).mockReset();
    vi.mocked(desktopClient.folderUpdate).mockReset();
    vi.mocked(desktopClient.folderDelete).mockReset();
    vi.mocked(desktopClient.treeMove).mockReset();
    vi.mocked(desktopClient.requestDelete).mockReset();
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: {},
    });
  });

  afterEach(() => {
    vi.useRealTimers();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('toggles plain/secret rows, never echoes secrets and writes/updates/clears through IPC', async () => {
    const savedList = listWith('env-rev-2', [plainHost, secretToken]);
    const configuredList = listWith('env-rev-3', [
      plainHost,
      { ...secretToken, secretConfigured: true },
    ]);
    vi.mocked(desktopClient.environmentUpdate).mockResolvedValueOnce(savedList);
    await renderLoaded();
    fireEvent.click(await screen.findByRole('button', { name: '管理环境' }));
    const dialog = screen.getByRole('dialog', { name: '环境与变量' });

    fireEvent.click(within(dialog).getByRole('button', { name: '添加变量' }));
    fireEvent.change(within(dialog).getByLabelText('变量名 2'), {
      target: { value: 'api_token' },
    });
    fireEvent.change(within(dialog).getByLabelText('变量类型 2'), {
      target: { value: 'secret' },
    });
    expect(within(dialog).queryByLabelText('变量值 2')).toBeNull();
    const passwordInput = within(dialog).getByLabelText('密钥值 api_token') as HTMLInputElement;
    expect(passwordInput.type).toBe('password');
    expect(within(dialog).getByText('未设置')).toBeTruthy();
    expect(dialog.querySelector('.env-var-lock')).not.toBeNull();
    expect(
      (within(dialog).getByRole('button', { name: '保存密钥' }) as HTMLButtonElement).disabled,
    ).toBe(true);
    expect(
      (within(dialog).getByRole('button', { name: '清除密钥' }) as HTMLButtonElement).disabled,
    ).toBe(true);

    // Switching back to plain restores the plaintext value editor; switching to secret again.
    fireEvent.change(within(dialog).getByLabelText('变量类型 2'), {
      target: { value: 'plain' },
    });
    expect(within(dialog).getByLabelText('变量值 2')).toBeTruthy();
    expect(within(dialog).queryByLabelText('密钥值 api_token')).toBeNull();
    fireEvent.change(within(dialog).getByLabelText('变量类型 2'), {
      target: { value: 'secret' },
    });
    expect(within(dialog).getByLabelText('密钥值 api_token')).toBeTruthy();

    fireEvent.click(within(dialog).getByRole('button', { name: '保存环境' }));
    await waitFor(() =>
      expect(desktopClient.environmentUpdate).toHaveBeenCalledWith({
        environmentId: 'env-default',
        name: 'Default',
        variables: [
          {
            key: 'host',
            enabled: true,
            valueKind: 'plain',
            value: '127.0.0.1',
            secretRef: null,
            secretConfigured: false,
          },
          {
            key: 'api_token',
            enabled: true,
            valueKind: 'secret',
            value: null,
            secretRef: null,
            secretConfigured: false,
          },
        ],
        baseRevision: 'env-rev-1',
      }),
    );
    await waitFor(() => expect(within(dialog).getByText('环境已保存')).toBeTruthy());
    const secretInput = within(dialog).getByLabelText('密钥值 api_token') as HTMLInputElement;
    expect(secretInput.value).toBe('');
    expect(
      (within(dialog).getByRole('button', { name: '清除密钥' }) as HTMLButtonElement).disabled,
    ).toBe(true);

    const firstSecret = 'synthetic-ui-env-secret-one';
    fireEvent.change(secretInput, { target: { value: firstSecret } });
    expect(
      (within(dialog).getByRole('button', { name: '保存密钥' }) as HTMLButtonElement).disabled,
    ).toBe(false);
    vi.mocked(desktopClient.environmentSetSecret).mockResolvedValueOnce(configuredList);
    fireEvent.click(within(dialog).getByRole('button', { name: '保存密钥' }));
    await waitFor(() =>
      expect(desktopClient.environmentSetSecret).toHaveBeenCalledWith({
        environmentId: 'env-default',
        key: 'api_token',
        value: firstSecret,
      }),
    );
    await waitFor(() => expect(toastElement('environment')?.textContent).toContain('密钥已保存'));
    expect(document.body.textContent).not.toContain(firstSecret);
    expect(document.body.innerHTML).not.toContain(firstSecret);
    expect(within(dialog).getByText('已设置')).toBeTruthy();
    const clearedInput = within(dialog).getByLabelText('密钥值 api_token') as HTMLInputElement;
    expect(clearedInput.value).toBe('');
    expect(
      (within(dialog).getByRole('button', { name: '清除密钥' }) as HTMLButtonElement).disabled,
    ).toBe(false);

    const secondSecret = 'synthetic-ui-env-secret-two';
    fireEvent.change(clearedInput, { target: { value: secondSecret } });
    vi.mocked(desktopClient.environmentSetSecret).mockResolvedValueOnce(configuredList);
    fireEvent.click(within(dialog).getByRole('button', { name: '保存密钥' }));
    await waitFor(() =>
      expect(desktopClient.environmentSetSecret).toHaveBeenLastCalledWith({
        environmentId: 'env-default',
        key: 'api_token',
        value: secondSecret,
      }),
    );
    await waitFor(() =>
      expect((within(dialog).getByLabelText('密钥值 api_token') as HTMLInputElement).value).toBe(
        '',
      ),
    );
    expect(document.body.innerHTML).not.toContain(secondSecret);

    vi.mocked(desktopClient.environmentClearSecret).mockResolvedValueOnce(savedList);
    fireEvent.click(within(dialog).getByRole('button', { name: '清除密钥' }));
    await waitFor(() =>
      expect(desktopClient.environmentClearSecret).toHaveBeenCalledWith({
        environmentId: 'env-default',
        key: 'api_token',
      }),
    );
    await waitFor(() => expect(toastElement('environment')?.textContent).toContain('密钥已清除'));
    expect(within(dialog).getByText('未设置')).toBeTruthy();

    vi.mocked(desktopClient.environmentSetSecret).mockRejectedValueOnce(
      apiError('KEYCHAIN_UNAVAILABLE', 'OS keychain is unavailable'),
    );
    const thirdSecret = 'synthetic-ui-env-secret-three';
    fireEvent.change(within(dialog).getByLabelText('密钥值 api_token'), {
      target: { value: thirdSecret },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: '保存密钥' }));
    await waitFor(() =>
      expect(toastElement('environment')?.textContent).toContain(
        '系统 Keychain 不可用，密钥未写入',
      ),
    );
    expect(toastElement('environment')?.textContent).not.toContain(thirdSecret);
    expect(document.body.textContent).not.toContain(thirdSecret);
    const failedInput = within(dialog).getByLabelText('密钥值 api_token') as HTMLInputElement;
    expect(failedInput.type).toBe('password');
    expect(failedInput.value).toBe(thirdSecret);
  });

  it('uses a keychain-aware confirm toast when deleting an environment with secrets', async () => {
    const withSecret = listWith('env-rev-2', [
      plainHost,
      { ...secretToken, secretConfigured: true },
    ]);
    const afterDelete: EnvironmentListResponse = {
      environments: [],
      activeEnvironmentId: null,
    };
    vi.mocked(desktopClient.environmentList).mockResolvedValue(withSecret);
    vi.mocked(desktopClient.environmentDelete).mockResolvedValue(afterDelete);
    await renderLoaded();
    fireEvent.click(await screen.findByRole('button', { name: '管理环境' }));
    const deleteButton = screen.getByRole('button', { name: '删除环境' }) as HTMLButtonElement;
    fireEvent.click(deleteButton);
    const confirmToast = toastElement('env-confirm') as HTMLElement;
    expect(confirmToast).not.toBeNull();
    expect(confirmToast.getAttribute('role')).toBe('alertdialog');
    expect(confirmToast.textContent).toContain('清理系统 Keychain 中该环境的密钥');
    expect(confirmToast.textContent).toContain('Default');
    const cancel = within(confirmToast).getByRole('button', { name: '取消删除' });
    const accept = within(confirmToast).getByRole('button', { name: '确认删除环境' });
    expect(document.activeElement).toBe(cancel);
    fireEvent.keyDown(confirmToast, { key: 'Tab' });
    expect(document.activeElement).toBe(accept);
    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(toastElement('env-confirm')).toBeNull());
    expect(desktopClient.environmentDelete).not.toHaveBeenCalled();
    await waitFor(() => expect(document.activeElement).toBe(deleteButton));

    fireEvent.click(deleteButton);
    fireEvent.click(
      within(toastElement('env-confirm') as HTMLElement).getByRole('button', {
        name: '确认删除环境',
      }),
    );
    await waitFor(() =>
      expect(desktopClient.environmentDelete).toHaveBeenCalledWith({
        environmentId: 'env-default',
      }),
    );
    await waitFor(() => expect(toastElement('environment')?.textContent).toContain('环境已删除'));
  });

  it('localizes secret variable controls and secret errors in English', async () => {
    const withSecret = listWith('env-rev-2', [plainHost, secretToken]);
    vi.mocked(desktopClient.environmentList).mockResolvedValue(withSecret);
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    fireEvent.click(await screen.findByRole('button', { name: 'Manage environments' }));
    const dialog = screen.getByRole('dialog', { name: 'Environments & variables' });
    expect(within(dialog).getByLabelText('Variable type 2')).toBeTruthy();
    expect((within(dialog).getByLabelText('Secret value api_token') as HTMLInputElement).type).toBe(
      'password',
    );
    expect(within(dialog).getByText('Not set')).toBeTruthy();
    expect(within(dialog).getByRole('button', { name: 'Save secret' })).toBeTruthy();
    expect(within(dialog).getByRole('button', { name: 'Clear secret' })).toBeTruthy();
    fireEvent.click(within(dialog).getByRole('button', { name: 'Delete environment' }));
    const confirmToast = toastElement('env-confirm') as HTMLElement;
    expect(confirmToast.textContent).toContain('clears its secrets from the OS keychain');
    fireEvent.keyDown(document, { key: 'Escape' });

    vi.mocked(desktopClient.requestExecute).mockRejectedValueOnce(
      apiError('SECRET_NOT_FOUND', 'Secret was not found'),
    );
    fireEvent.click(screen.getByRole('button', { name: 'Send' }));
    await waitFor(() =>
      expect(toastElement('request')?.textContent).toContain(
        'Secret was not found; set it in the OS keychain first',
      ),
    );

    vi.mocked(desktopClient.environmentSetSecret).mockRejectedValueOnce(
      apiError('KEYCHAIN_UNAVAILABLE', 'OS keychain is unavailable'),
    );
    fireEvent.change(within(dialog).getByLabelText('Secret value api_token'), {
      target: { value: 'synthetic-english-secret' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: 'Save secret' }));
    await waitFor(() =>
      expect(toastElement('environment')?.textContent).toContain(
        'OS keychain is unavailable; the secret was not stored',
      ),
    );
    expect(document.body.textContent).not.toContain('synthetic-english-secret');
  });

  it('maps secret failures on save and execute to localized warnings', async () => {
    await renderLoaded();
    vi.mocked(desktopClient.requestExecute).mockRejectedValueOnce(
      apiError('SECRET_NOT_FOUND', 'Secret was not found'),
    );
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(toastElement('request')?.textContent).toContain('未找到密钥，请先写入密钥'),
    );
    expect(toastElement('request')?.textContent).not.toContain('Secret was not found');

    vi.mocked(desktopClient.requestSave).mockRejectedValueOnce(
      apiError('KEYCHAIN_UNAVAILABLE', 'OS keychain is unavailable'),
    );
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/ok?token={{api_token}}' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(toastElement('save')?.textContent).toContain('系统 Keychain 不可用，密钥未写入'),
    );
  });
});

describe('IDE workbench layout', () => {
  beforeEach(() => {
    vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(baseWorkspace);
    vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.requestExecute).mockReset().mockResolvedValue({
      executionId: 'exec-1',
    });
    vi.mocked(desktopClient.requestCancel).mockReset().mockResolvedValue({
      executionId: 'exec-1',
      outcome: 'requested',
    });
    vi.mocked(desktopClient.historyList)
      .mockReset()
      .mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.executionReadBody).mockReset();
    vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentCreate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentUpdate).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentDelete).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetActive)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentSetSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.environmentClearSecret)
      .mockReset()
      .mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.authList).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authCreate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authUpdate).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authDelete).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authSetSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.authClearSecret).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.collectionCreate).mockReset();
    vi.mocked(desktopClient.collectionUpdate).mockReset();
    vi.mocked(desktopClient.collectionDelete).mockReset();
    vi.mocked(desktopClient.folderCreate).mockReset();
    vi.mocked(desktopClient.folderUpdate).mockReset();
    vi.mocked(desktopClient.folderDelete).mockReset();
    vi.mocked(desktopClient.treeMove).mockReset();
    vi.mocked(desktopClient.requestDelete).mockReset();
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: {},
    });
    window.localStorage.removeItem('apix.workbench.splitRatio');
  });

  afterEach(() => {
    vi.useRealTimers();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
    window.localStorage.removeItem('apix.workbench.splitRatio');
  });

  it('renders request tab identity, close/new tab controls and response TPS/Cookies tabs', async () => {
    const calls = mockDeferredExecute();
    await renderLoaded();
    expect(screen.getByRole('tab', { name: /8787\/ok/ })).toBeTruthy();
    expect(screen.getByRole('button', { name: '关闭标签页' })).toBeTruthy();
    expect(screen.getByRole('button', { name: '新建标签页' })).toBeTruthy();
    expect(screen.getByRole('tab', { name: '实时吞吐 (TPS)' })).toBeTruthy();
    expect(screen.getByRole('tab', { name: 'Cookies' })).toBeTruthy();
    fireEvent.click(screen.getByRole('tab', { name: '实时吞吐 (TPS)' }));
    expect(screen.getByText('暂无吞吐数据')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-1' });
      await Promise.resolve();
    });
    act(() => {
      calls[0].onEvent(startedEvent('exec-1', 1));
      calls[0].onEvent({
        type: 'responseMetadata',
        executionId: 'exec-1',
        sequence: '2',
        timestamp: '2026-12-21T00:00:00Z',
        statusCode: 200,
        headers: [{ key: 'Set-Cookie', value: 'sid=demo; Path=/', enabled: true }],
      });
      calls[0].onEvent({
        type: 'completed',
        executionId: 'exec-1',
        sequence: '3',
        timestamp: '2026-12-21T00:00:00Z',
        statusCode: 200,
        durationMs: '10',
        bodySizeBytes: '2048',
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
    });
    await waitFor(() => expect(screen.getByText(/200 OK/)).toBeTruthy());
    fireEvent.click(screen.getByRole('tab', { name: 'Cookies' }));
    expect(screen.getByText('Set-Cookie')).toBeTruthy();
    expect(screen.getByText('sid=demo; Path=/')).toBeTruthy();
    fireEvent.click(screen.getByRole('tab', { name: '实时吞吐 (TPS)' }));
    expect(screen.getByText('100.00')).toBeTruthy();
    expect(screen.getByText('200.0 KB/s')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: '新建标签页' }));
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe('');
  });

  it('persists splitter ratio via keyboard/pointer and supports Enter to append grid rows', async () => {
    await renderLoaded();
    const splitter = screen.getByRole('separator', { name: '调整请求与响应区域高度' });
    expect(splitter.getAttribute('aria-valuenow')).toBe('48');
    fireEvent.keyDown(splitter, { key: 'ArrowDown' });
    expect(splitter.getAttribute('aria-valuenow')).toBe('52');
    expect(window.localStorage.getItem('apix.workbench.splitRatio')).toBe('0.5200');
    fireEvent.pointerDown(splitter, { button: 0, clientY: 100 });
    fireEvent.pointerMove(window, { clientY: 220 });
    fireEvent.pointerUp(window);
    expect(Number(window.localStorage.getItem('apix.workbench.splitRatio'))).toBeGreaterThan(0.52);

    const firstHeader = screen.getByLabelText('请求头名称 1') as HTMLInputElement;
    firstHeader.focus();
    fireEvent.keyDown(firstHeader, { key: 'Enter' });
    await waitFor(() => expect(screen.getByLabelText('请求头名称 2')).toBeTruthy());
    expect(document.activeElement).toBe(screen.getByLabelText('请求头名称 2'));
  });
});

describe('V0.1-005 collection tree', () => {
  const folderAuth = 'fld-11111111111111111111111111111111';
  const folderLogin = 'fld-22222222222222222222222222222222';
  const folderEmpty = 'fld-33333333333333333333333333333333';

  const treeDefinitions: Record<string, RequestDefinition> = {
    'req-1': {
      ...baseDefinition,
      id: 'req-1',
      name: 'Sign in',
      revision: 'rev-r1',
      method: 'POST',
      url: 'http://127.0.0.1:8787/login',
    },
    'req-2': {
      ...baseDefinition,
      id: 'req-2',
      name: undefined,
      revision: 'rev-r2',
      method: 'GET',
      url: 'http://127.0.0.1:8787/me',
    },
    'req-3': {
      ...baseDefinition,
      id: 'req-3',
      name: 'A very long request name that must stay on one line with a readable title',
      revision: 'rev-r3',
      method: 'DELETE',
      url: 'http://127.0.0.1:8787/items',
    },
    'req-new': {
      ...baseDefinition,
      id: 'req-new',
      name: undefined,
      revision: 'rev-new',
      method: 'POST',
      url: 'http://127.0.0.1:8787/new',
    },
  };

  const treeWorkspace: WorkspaceOpenResponse = {
    workspaceId: 'ws-1',
    workspaceName: 'Local Workspace',
    formatVersion: 1,
    collections: [
      {
        id: 'col-default',
        name: 'Default',
        revision: 'rev-col-1',
        nodes: [
          {
            kind: 'folder',
            id: folderAuth,
            name: 'Auth',
            children: [
              {
                kind: 'folder',
                id: folderLogin,
                name: 'Login',
                children: [{ kind: 'request', requestId: 'req-1' }],
              },
              { kind: 'request', requestId: 'req-2' },
            ],
          },
          { kind: 'request', requestId: 'req-3' },
        ],
        requestIds: ['req-1', 'req-2', 'req-3'],
      },
    ],
    requests: [
      {
        id: 'req-1',
        name: 'Sign in',
        method: 'POST',
        url: 'http://127.0.0.1:8787/login',
        revision: 'rev-r1',
      },
      { id: 'req-2', method: 'GET', url: 'http://127.0.0.1:8787/me', revision: 'rev-r2' },
      {
        id: 'req-3',
        name: 'A very long request name that must stay on one line with a readable title',
        method: 'DELETE',
        url: 'http://127.0.0.1:8787/items',
        revision: 'rev-r3',
      },
    ],
  };

  function mockTreeClient(workspace: WorkspaceOpenResponse = treeWorkspace): void {
    vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspace);
    vi.mocked(desktopClient.requestLoad)
      .mockReset()
      .mockImplementation(async ({ requestId }) => treeDefinitions[requestId]);
    vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.historyList)
      .mockReset()
      .mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(baseEnvironmentList);
    vi.mocked(desktopClient.authList).mockReset().mockResolvedValue(baseAuthList);
    vi.mocked(desktopClient.collectionCreate).mockReset();
    vi.mocked(desktopClient.collectionUpdate).mockReset();
    vi.mocked(desktopClient.collectionDelete).mockReset();
    vi.mocked(desktopClient.folderCreate).mockReset();
    vi.mocked(desktopClient.folderUpdate).mockReset();
    vi.mocked(desktopClient.folderDelete).mockReset();
    vi.mocked(desktopClient.treeMove).mockReset();
    vi.mocked(desktopClient.requestDelete).mockReset();
  }

  function treeItem(key: string): HTMLElement {
    const element = document.querySelector<HTMLElement>(`[data-tree-key="${key}"]`);
    if (element === null) throw new Error(`missing tree item ${key}`);
    return element;
  }
  function treeMore(key: string): HTMLElement {
    const element = document.querySelector<HTMLElement>(
      `[data-tree-key="${key}"] > .tree-row .tree-more`,
    );
    if (element === null) throw new Error(`missing more button for ${key}`);
    return element;
  }

  function treeLabel(key: string, selector: string): HTMLElement {
    const element = document.querySelector<HTMLElement>(
      `[data-tree-key="${key}"] > .tree-row ${selector}`,
    );
    if (element === null) throw new Error(`missing label for ${key}`);
    return element;
  }

  async function renderTree(): Promise<void> {
    render(<App />);
    await waitFor(() => expect(healthStatus().textContent).toContain('已连接'));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/login',
      ),
    );
  }

  beforeEach(() => {
    mockTreeClient();
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: {},
    });
    window.localStorage.removeItem('apix.tree.collapsed');
    window.localStorage.removeItem('apix.workbench.splitRatio');
  });

  afterEach(() => {
    vi.useRealTimers();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
    window.localStorage.removeItem('apix.tree.collapsed');
    window.localStorage.removeItem('apix.workbench.splitRatio');
  });

  it('renders the collapsible tree, fallback labels, titles and arrow-key/F2 keyboard navigation', async () => {
    await renderTree();
    const tree = screen.getByRole('tree', { name: '集合' });
    expect(tree).toBeTruthy();
    expect(screen.getAllByRole('treeitem').length).toBe(6);
    expect(treeItem('collection:col-default').getAttribute('aria-level')).toBe('1');
    expect(treeItem('collection:col-default').getAttribute('aria-expanded')).toBe('true');
    expect(treeItem(`folder:${folderAuth}`).getAttribute('aria-level')).toBe('2');
    expect(treeItem(`request:req-2`).getAttribute('aria-level')).toBe('3');
    expect(screen.getAllByText('Sign in').length).toBeGreaterThan(0);
    expect(screen.getByRole('button', { name: /GET.*8787\/me/ })).toBeTruthy();
    const longButton = screen.getByRole('button', {
      name: /A very long request name/,
    });
    expect(longButton.getAttribute('title')).toBe(
      'A very long request name that must stay on one line with a readable title',
    );
    const longName = longButton.querySelector('.tree-name, .item-url');
    expect(longName?.textContent).toContain('A very long request name');

    // Collapse via arrow button hides descendants; ArrowRight expands and enters first child.
    fireEvent.click(screen.getAllByRole('button', { name: '折叠 Default' })[0]);
    expect(treeItem('collection:col-default').getAttribute('aria-expanded')).toBe('false');
    expect(screen.queryByText('Auth')).toBeNull();
    const collectionItem = treeItem('collection:col-default');
    collectionItem.focus();
    fireEvent.keyDown(collectionItem, { key: 'ArrowRight' });
    await waitFor(() => expect(screen.getByText('Auth')).toBeTruthy());
    await waitFor(() =>
      expect((document.activeElement as HTMLElement).dataset.treeKey).toBe(`folder:${folderAuth}`),
    );
    // ArrowDown navigates visible nodes, ArrowLeft collapses folder, second ArrowLeft goes parent.
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'ArrowDown' });
    await waitFor(() =>
      expect((document.activeElement as HTMLElement).dataset.treeKey).toBe(`folder:${folderLogin}`),
    );
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'ArrowLeft' });
    expect(treeItem(`folder:${folderLogin}`).getAttribute('aria-expanded')).toBe('false');
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'ArrowLeft' });
    await waitFor(() =>
      expect((document.activeElement as HTMLElement).dataset.treeKey).toBe(`folder:${folderAuth}`),
    );
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'ArrowRight' });
    await waitFor(() =>
      expect((document.activeElement as HTMLElement).dataset.treeKey).toBe(`folder:${folderLogin}`),
    );
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'ArrowRight' });
    await waitFor(() =>
      expect((document.activeElement as HTMLElement).dataset.treeKey).toBe('request:req-1'),
    );
    // Enter activates the focused request; an already-open request stays in its existing tab.
    const loadCallsBefore = vi.mocked(desktopClient.requestLoad).mock.calls.length;
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'Enter' });
    await flushMicrotasks(4);
    expect(vi.mocked(desktopClient.requestLoad).mock.calls.length).toBe(loadCallsBefore);
    expect(document.querySelectorAll('.tab-strip [role="tab"]').length).toBe(1);
    // F2 opens the inline rename input prefilled with the request name; Escape cancels.
    fireEvent.keyDown(treeItem('request:req-1'), { key: 'F2' });
    const renameInput = await screen.findByLabelText('重命名');
    expect((renameInput as HTMLInputElement).value).toBe('Sign in');
    fireEvent.keyDown(renameInput, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByLabelText('重命名')).toBeNull());
    expect((document.activeElement as HTMLElement).dataset.treeKey).toBe('request:req-1');
  });

  it('creates collections/folders and saves a new request with placement context', async () => {
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(baseWorkspace);
    vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
    const workCollectionId = 'col-0123456789abcdef0123456789abcdef';
    const newFolderId = 'fld-0123456789abcdef0123456789abcdef';
    const afterCollection: WorkspaceOpenResponse = {
      ...baseWorkspace,
      collections: [
        ...baseWorkspace.collections,
        {
          id: workCollectionId,
          name: 'Work',
          revision: 'rev-work-1',
          nodes: [],
          requestIds: [],
        },
      ],
    };
    const afterFolder: WorkspaceOpenResponse = {
      ...afterCollection,
      collections: [
        baseWorkspace.collections[0],
        {
          id: workCollectionId,
          name: 'Work',
          revision: 'rev-work-2',
          nodes: [
            {
              kind: 'folder',
              id: newFolderId,
              name: 'Auth',
              children: [],
            },
          ],
          requestIds: [],
        },
      ],
    };
    const createdDefinition: RequestDefinition = {
      ...treeDefinitions['req-new'],
      url: 'http://127.0.0.1:8787/new',
    };
    const afterSave: WorkspaceOpenResponse = {
      ...afterFolder,
      collections: [
        baseWorkspace.collections[0],
        {
          id: workCollectionId,
          name: 'Work',
          revision: 'rev-work-3',
          nodes: [
            {
              kind: 'folder',
              id: newFolderId,
              name: 'Auth',
              children: [{ kind: 'request', requestId: 'req-new' }],
            },
          ],
          requestIds: ['req-new'],
        },
      ],
      requests: [
        ...baseWorkspace.requests,
        {
          id: 'req-new',
          method: 'POST',
          url: 'http://127.0.0.1:8787/new',
          revision: 'rev-new',
        },
      ],
    };
    vi.mocked(desktopClient.collectionCreate).mockResolvedValueOnce(afterCollection);
    vi.mocked(desktopClient.folderCreate).mockResolvedValueOnce(afterFolder);
    vi.mocked(desktopClient.requestSave).mockResolvedValueOnce(createdDefinition);
    await renderLoaded();

    // New collection dialog.
    fireEvent.click(screen.getByRole('button', { name: '新建集合' }));
    const collectionDialog = await screen.findByRole('dialog', { name: '新建集合' });
    fireEvent.change(within(collectionDialog).getByLabelText('名称'), {
      target: { value: 'Work' },
    });
    fireEvent.click(within(collectionDialog).getByRole('button', { name: '创建' }));
    await waitFor(() =>
      expect(desktopClient.collectionCreate).toHaveBeenCalledWith({ name: 'Work' }),
    );
    await waitFor(() => expect(screen.getByText('Work')).toBeTruthy());
    expect(toastElement('tree')?.textContent).toContain('集合已创建');

    // New folder in the selected collection context.
    fireEvent.click(screen.getByRole('button', { name: '新建文件夹' }));
    const folderDialog = await screen.findByRole('dialog', { name: '新建文件夹' });
    fireEvent.change(within(folderDialog).getByLabelText('名称'), {
      target: { value: 'Auth' },
    });
    fireEvent.click(within(folderDialog).getByRole('button', { name: '创建' }));
    await waitFor(() =>
      expect(desktopClient.folderCreate).toHaveBeenCalledWith({
        collectionId: workCollectionId,
        parentFolderId: null,
        name: 'Auth',
        baseRevision: 'rev-work-1',
      }),
    );
    await waitFor(() => expect(screen.getByText('Auth')).toBeTruthy());

    // Select the folder as the new-request context; the save includes placement.
    fireEvent.click(treeLabel(`folder:${newFolderId}`, '.folder-label'));
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValueOnce(afterSave);
    fireEvent.click(screen.getByRole('button', { name: '新建' }));
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/new' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(desktopClient.requestSave).toHaveBeenCalledWith({
        draft: expect.objectContaining({
          id: null,
          baseRevision: null,
          url: 'http://127.0.0.1:8787/new',
        }),
        placement: {
          collectionId: workCollectionId,
          parentFolderId: newFolderId,
          index: null,
          baseRevision: 'rev-work-2',
        },
      }),
    );
    await waitFor(() => expect(treeItem('request:req-new')).toBeTruthy());
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/new',
    );
  });

  it('renames collections, folders and requests through menu/F2 and shows success toasts', async () => {
    await renderTree();
    // Folder rename via F2.
    const afterFolder: WorkspaceOpenResponse = {
      ...treeWorkspace,
      collections: [
        {
          ...treeWorkspace.collections[0],
          revision: 'rev-col-2',
          nodes: [
            {
              kind: 'folder',
              id: folderAuth,
              name: '认证',
              children:
                treeWorkspace.collections[0].nodes[0].kind === 'folder'
                  ? treeWorkspace.collections[0].nodes[0].children
                  : [],
            },
            { kind: 'request', requestId: 'req-3' },
          ],
        },
      ],
    };
    vi.mocked(desktopClient.folderUpdate).mockResolvedValueOnce(afterFolder);
    const authItem = treeItem(`folder:${folderAuth}`);
    authItem.focus();
    fireEvent.keyDown(authItem, { key: 'F2' });
    const renameInput = await screen.findByLabelText('重命名');
    expect((renameInput as HTMLInputElement).value).toBe('Auth');
    fireEvent.change(renameInput, { target: { value: '认证' } });
    const renameForm = renameInput.closest('form') as HTMLFormElement;
    fireEvent.submit(renameForm);
    await waitFor(() =>
      expect(desktopClient.folderUpdate).toHaveBeenCalledWith({
        collectionId: 'col-default',
        folderId: folderAuth,
        name: '认证',
        baseRevision: 'rev-col-1',
      }),
    );
    await waitFor(() => expect(treeItem(`folder:${folderAuth}`).textContent).toContain('认证'));
    expect(toastElement('tree')?.textContent).toContain('文件夹已重命名');

    // Collection rename via actions menu.
    const afterCollection: WorkspaceOpenResponse = {
      ...treeWorkspace,
      collections: [{ ...treeWorkspace.collections[0], name: 'Primary', revision: 'rev-col-2' }],
    };
    vi.mocked(desktopClient.collectionUpdate).mockResolvedValueOnce(afterCollection);
    fireEvent.click(treeMore('collection:col-default'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '重命名' }));
    const collectionRename = await screen.findByLabelText('重命名');
    fireEvent.change(collectionRename, { target: { value: 'Primary' } });
    fireEvent.submit(collectionRename.closest('form') as HTMLFormElement);
    await waitFor(() =>
      expect(desktopClient.collectionUpdate).toHaveBeenCalledWith({
        collectionId: 'col-default',
        name: 'Primary',
        baseRevision: 'rev-col-2',
      }),
    );
    await waitFor(() => expect(screen.getByText('Primary')).toBeTruthy());

    // Request rename via actions menu: loads definition, saves with request baseRevision,
    // and refreshes the workspace summary.
    cleanup();
    mockTreeClient();
    await renderLoaded('http://127.0.0.1:8787/login');
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(treeWorkspace);
    vi.mocked(desktopClient.requestLoad).mockImplementation(
      async ({ requestId }) => treeDefinitions[requestId],
    );
    vi.mocked(desktopClient.requestSave).mockResolvedValueOnce({
      ...treeDefinitions['req-2'],
      name: 'My Profile',
      revision: 'rev-r2b',
    });
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue({
      ...treeWorkspace,
      requests: treeWorkspace.requests.map((request) =>
        request.id === 'req-2' ? { ...request, name: 'My Profile', revision: 'rev-r2b' } : request,
      ),
    });
    fireEvent.click(treeMore('request:req-2'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '重命名' }));
    const requestRename = await screen.findByLabelText('重命名');
    expect((requestRename as HTMLInputElement).value).toBe('');
    fireEvent.change(requestRename, { target: { value: 'My Profile' } });
    fireEvent.submit(requestRename.closest('form') as HTMLFormElement);
    await waitFor(() =>
      expect(desktopClient.requestSave).toHaveBeenCalledWith({
        draft: expect.objectContaining({
          id: 'req-2',
          baseRevision: 'rev-r2',
          name: 'My Profile',
        }),
      }),
    );
    await waitFor(() => expect(screen.getByText('My Profile')).toBeTruthy());
    expect(toastElement('tree')?.textContent).toContain('请求已重命名');
  });

  it('keeps the active unsaved draft when renaming via the actions menu', async () => {
    await renderLoaded('http://127.0.0.1:8787/login');
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/menu-draft' },
    });
    fireEvent.change(screen.getByLabelText('请求头值 1'), {
      target: { value: 'text/plain' },
    });
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'raw' } });
    fireEvent.change(screen.getByLabelText('正文内容'), { target: { value: '{"draft":true}' } });
    expect(screen.getByText('未保存')).toBeTruthy();

    const renamed: RequestDefinition = {
      ...treeDefinitions['req-1'],
      name: 'Menu Rename',
      revision: 'rev-r1b',
    };
    const savedDraft: RequestDefinition = {
      ...renamed,
      revision: 'rev-r1c',
      url: 'http://127.0.0.1:8787/menu-draft',
      headers: [{ key: 'Accept', value: 'text/plain', enabled: true }],
      bodyKind: 'raw',
      body: '{"draft":true}',
    };
    vi.mocked(desktopClient.requestSave)
      .mockResolvedValueOnce(renamed)
      .mockResolvedValueOnce(savedDraft);
    fireEvent.click(treeMore('request:req-1'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '重命名' }));
    const renameInput = await screen.findByLabelText('重命名');
    expect((renameInput as HTMLInputElement).value).toBe('Sign in');
    fireEvent.change(renameInput, { target: { value: 'Menu Rename' } });
    fireEvent.submit(renameInput.closest('form') as HTMLFormElement);
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));
    expect(desktopClient.requestSave).toHaveBeenNthCalledWith(1, {
      draft: expect.objectContaining({
        id: 'req-1',
        baseRevision: 'rev-r1',
        name: 'Menu Rename',
        url: 'http://127.0.0.1:8787/login',
      }),
    });
    await waitFor(() => expect(toastElement('tree')?.textContent).toContain('请求已重命名'));
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/menu-draft',
    );
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).toBe('{"draft":true}');
    fireEvent.click(screen.getByRole('tab', { name: '请求头' }));
    expect((screen.getByLabelText('请求头值 1') as HTMLInputElement).value).toBe('text/plain');
    expect(screen.getByText('未保存')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(2));
    expect(desktopClient.requestSave).toHaveBeenNthCalledWith(2, {
      draft: expect.objectContaining({
        id: 'req-1',
        baseRevision: 'rev-r1b',
        name: 'Menu Rename',
        url: 'http://127.0.0.1:8787/menu-draft',
        headers: [{ key: 'Accept', value: 'text/plain', enabled: true }],
        bodyKind: 'raw',
        body: '{"draft":true}',
      }),
    });
    await waitFor(() => expect(screen.getByText('已保存')).toBeTruthy());
  });

  it('keeps the active unsaved draft when renaming via F2', async () => {
    await renderLoaded('http://127.0.0.1:8787/login');
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/f2-draft' },
    });
    fireEvent.change(screen.getByLabelText('请求头值 1'), {
      target: { value: 'application/xml' },
    });
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'raw' } });
    fireEvent.change(screen.getByLabelText('正文内容'), { target: { value: '<draft/>' } });
    expect(screen.getByText('未保存')).toBeTruthy();

    const renamed: RequestDefinition = {
      ...treeDefinitions['req-1'],
      name: 'F2 Rename',
      revision: 'rev-r1b',
    };
    const savedDraft: RequestDefinition = {
      ...renamed,
      revision: 'rev-r1c',
      url: 'http://127.0.0.1:8787/f2-draft',
      headers: [{ key: 'Accept', value: 'application/xml', enabled: true }],
      bodyKind: 'raw',
      body: '<draft/>',
    };
    vi.mocked(desktopClient.requestSave)
      .mockResolvedValueOnce(renamed)
      .mockResolvedValueOnce(savedDraft);
    const requestItem = treeItem('request:req-1');
    requestItem.focus();
    fireEvent.keyDown(requestItem, { key: 'F2' });
    const renameInput = await screen.findByLabelText('重命名');
    expect((renameInput as HTMLInputElement).value).toBe('Sign in');
    fireEvent.change(renameInput, { target: { value: 'F2 Rename' } });
    fireEvent.submit(renameInput.closest('form') as HTMLFormElement);
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(toastElement('tree')?.textContent).toContain('请求已重命名'));
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/f2-draft',
    );
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).toBe('<draft/>');
    fireEvent.click(screen.getByRole('tab', { name: '请求头' }));
    expect((screen.getByLabelText('请求头值 1') as HTMLInputElement).value).toBe('application/xml');
    expect(screen.getByText('未保存')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(2));
    expect(desktopClient.requestSave).toHaveBeenNthCalledWith(2, {
      draft: expect.objectContaining({
        id: 'req-1',
        baseRevision: 'rev-r1b',
        name: 'F2 Rename',
        url: 'http://127.0.0.1:8787/f2-draft',
        headers: [{ key: 'Accept', value: 'application/xml', enabled: true }],
        bodyKind: 'raw',
        body: '<draft/>',
      }),
    });
    await waitFor(() => expect(screen.getByText('已保存')).toBeTruthy());
  });

  it('keeps edits made while a request rename is in flight', async () => {
    await renderLoaded('http://127.0.0.1:8787/login');
    const pendingRename = deferred<RequestDefinition>();
    const savedDraft: RequestDefinition = {
      ...treeDefinitions['req-1'],
      name: 'In Flight',
      revision: 'rev-r1c',
      url: 'http://127.0.0.1:8787/during-rename',
      headers: [{ key: 'Accept', value: 'text/event-stream', enabled: true }],
      bodyKind: 'raw',
      body: 'after-rename',
    };
    vi.mocked(desktopClient.requestSave)
      .mockReturnValueOnce(pendingRename.promise)
      .mockResolvedValueOnce(savedDraft);
    fireEvent.click(treeMore('request:req-1'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '重命名' }));
    const renameInput = await screen.findByLabelText('重命名');
    fireEvent.change(renameInput, { target: { value: 'In Flight' } });
    fireEvent.submit(renameInput.closest('form') as HTMLFormElement);
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));

    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/during-rename' },
    });
    fireEvent.change(screen.getByLabelText('请求头值 1'), {
      target: { value: 'text/event-stream' },
    });
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'raw' } });
    fireEvent.change(screen.getByLabelText('正文内容'), { target: { value: 'after-rename' } });
    expect(screen.getByText('未保存')).toBeTruthy();

    await act(async () => {
      pendingRename.resolve({
        ...treeDefinitions['req-1'],
        name: 'In Flight',
        revision: 'rev-r1b',
      });
      await Promise.resolve();
    });
    await waitFor(() => expect(toastElement('tree')?.textContent).toContain('请求已重命名'));
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/during-rename',
    );
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).toBe('after-rename');
    fireEvent.click(screen.getByRole('tab', { name: '请求头' }));
    expect((screen.getByLabelText('请求头值 1') as HTMLInputElement).value).toBe(
      'text/event-stream',
    );
    expect(screen.getByText('未保存')).toBeTruthy();

    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(2));
    expect(desktopClient.requestSave).toHaveBeenNthCalledWith(2, {
      draft: expect.objectContaining({
        id: 'req-1',
        baseRevision: 'rev-r1b',
        name: 'In Flight',
        url: 'http://127.0.0.1:8787/during-rename',
        headers: [{ key: 'Accept', value: 'text/event-stream', enabled: true }],
        bodyKind: 'raw',
        body: 'after-rename',
      }),
    });
    await waitFor(() => expect(screen.getByText('已保存')).toBeTruthy());
  });

  it('leaves the active draft untouched when renaming an inactive request and still refreshes clean active renames', async () => {
    await renderLoaded('http://127.0.0.1:8787/login');
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/keep-active' },
    });
    expect(screen.getByText('未保存')).toBeTruthy();

    vi.mocked(desktopClient.requestSave).mockResolvedValueOnce({
      ...treeDefinitions['req-2'],
      name: 'My Profile',
      revision: 'rev-r2b',
    });
    fireEvent.click(treeMore('request:req-2'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '重命名' }));
    const renameInput = await screen.findByLabelText('重命名');
    fireEvent.change(renameInput, { target: { value: 'My Profile' } });
    fireEvent.submit(renameInput.closest('form') as HTMLFormElement);
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));
    expect(desktopClient.requestSave).toHaveBeenCalledWith({
      draft: expect.objectContaining({
        id: 'req-2',
        baseRevision: 'rev-r2',
        name: 'My Profile',
      }),
    });
    await waitFor(() => expect(toastElement('tree')?.textContent).toContain('请求已重命名'));
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/keep-active',
    );
    expect(treeItem('request:req-1').getAttribute('aria-selected')).toBe('true');
    expect(treeItem('request:req-2').getAttribute('aria-selected')).toBe('false');
    expect(screen.getByText('未保存')).toBeTruthy();

    // Active clean rename still replaces the draft with the saved definition and clears dirty.
    cleanup();
    mockTreeClient();
    await renderLoaded('http://127.0.0.1:8787/login');
    vi.mocked(desktopClient.requestSave).mockResolvedValueOnce({
      ...treeDefinitions['req-1'],
      name: 'Clean Rename',
      revision: 'rev-r1b',
    });
    fireEvent.click(treeMore('request:req-1'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '重命名' }));
    const cleanRenameInput = await screen.findByLabelText('重命名');
    fireEvent.change(cleanRenameInput, { target: { value: 'Clean Rename' } });
    fireEvent.submit(cleanRenameInput.closest('form') as HTMLFormElement);
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(toastElement('tree')?.textContent).toContain('请求已重命名'));
    expect(desktopClient.requestSave).toHaveBeenCalledWith({
      draft: expect.objectContaining({
        id: 'req-1',
        baseRevision: 'rev-r1',
        name: 'Clean Rename',
      }),
    });
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/login',
    );
    expect(screen.getByText('已保存')).toBeTruthy();
  });

  it('moves nodes up/down and opens the move dialog with descendants excluded', async () => {
    await renderTree();
    // Move req-3 up at root: index 1 -> targetIndex 0 (post-removal semantics).
    const afterUp: WorkspaceOpenResponse = {
      ...treeWorkspace,
      collections: [
        {
          ...treeWorkspace.collections[0],
          revision: 'rev-col-2',
          nodes: [{ kind: 'request', requestId: 'req-3' }, treeWorkspace.collections[0].nodes[0]],
        },
      ],
    };
    vi.mocked(desktopClient.treeMove).mockResolvedValueOnce(afterUp);
    fireEvent.click(treeMore('request:req-3'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '上移' }));
    await waitFor(() =>
      expect(desktopClient.treeMove).toHaveBeenCalledWith({
        collectionId: 'col-default',
        nodeKind: 'request',
        nodeId: 'req-3',
        targetParentFolderId: null,
        targetIndex: 0,
        baseRevision: 'rev-col-1',
      }),
    );
    expect(toastElement('tree')?.textContent).toContain('已移动');

    // Move Login folder down inside Auth: index 0 -> targetIndex 1.
    cleanup();
    mockTreeClient();
    await renderLoaded('http://127.0.0.1:8787/login');
    vi.mocked(desktopClient.treeMove).mockResolvedValueOnce(treeWorkspace);
    fireEvent.click(treeMore(`folder:${folderLogin}`));
    fireEvent.click(await screen.findByRole('menuitem', { name: '下移' }));
    await waitFor(() =>
      expect(desktopClient.treeMove).toHaveBeenCalledWith({
        collectionId: 'col-default',
        nodeKind: 'folder',
        nodeId: folderLogin,
        targetParentFolderId: folderAuth,
        targetIndex: 1,
        baseRevision: 'rev-col-1',
      }),
    );

    // Move req-1 into the root; the target list excludes nothing for requests and appends.
    cleanup();
    mockTreeClient();
    await renderLoaded('http://127.0.0.1:8787/login');
    vi.mocked(desktopClient.treeMove).mockResolvedValueOnce(treeWorkspace);
    fireEvent.click(treeMore('request:req-1'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '移入…' }));
    const moveDialog = await screen.findByRole('dialog', { name: '移入文件夹' });
    const select = within(moveDialog).getByLabelText('目标位置') as HTMLSelectElement;
    const optionLabels = Array.from(select.options).map((option) => option.textContent);
    expect(optionLabels).toContain('根层');
    expect(optionLabels).toContain('Auth');
    fireEvent.change(select, { target: { value: '' } });
    fireEvent.click(within(moveDialog).getByRole('button', { name: '移动' }));
    await waitFor(() =>
      expect(desktopClient.treeMove).toHaveBeenCalledWith({
        collectionId: 'col-default',
        nodeKind: 'request',
        nodeId: 'req-1',
        targetParentFolderId: null,
        targetIndex: 2,
        baseRevision: 'rev-col-1',
      }),
    );

    // Moving a folder excludes itself and its descendants from target folders.
    cleanup();
    mockTreeClient();
    await renderLoaded('http://127.0.0.1:8787/login');
    fireEvent.click(treeMore(`folder:${folderAuth}`));
    fireEvent.click(await screen.findByRole('menuitem', { name: '移入…' }));
    const folderMoveDialog = await screen.findByRole('dialog', { name: '移入文件夹' });
    const folderSelect = within(folderMoveDialog).getByLabelText('目标位置') as HTMLSelectElement;
    const folderOptions = Array.from(folderSelect.options).map((option) => option.textContent);
    expect(folderOptions).toEqual(['根层']);
    fireEvent.keyDown(folderMoveDialog, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('dialog', { name: '移入文件夹' })).toBeNull());
  });

  it('appends same-parent move dialog targets using the post-removal index', async () => {
    const moveWorkspace: WorkspaceOpenResponse = {
      ...treeWorkspace,
      collections: [
        {
          id: 'col-default',
          name: 'Default',
          revision: 'rev-col-1',
          nodes: [
            {
              kind: 'folder',
              id: folderAuth,
              name: 'Auth',
              children: [
                { kind: 'request', requestId: 'req-1' },
                { kind: 'request', requestId: 'req-2' },
                { kind: 'folder', id: folderLogin, name: 'Login', children: [] },
              ],
            },
            { kind: 'request', requestId: 'req-3' },
            { kind: 'folder', id: folderEmpty, name: 'Empty', children: [] },
          ],
          requestIds: ['req-1', 'req-2', 'req-3'],
        },
      ],
    };
    const openMoveAndConfirm = async (key: string, targetValue: string) => {
      fireEvent.click(treeMore(key));
      fireEvent.click(await screen.findByRole('menuitem', { name: '移入…' }));
      const dialog = await screen.findByRole('dialog', { name: '移入文件夹' });
      const select = within(dialog).getByLabelText('目标位置') as HTMLSelectElement;
      fireEvent.change(select, { target: { value: targetValue } });
      fireEvent.click(within(dialog).getByRole('button', { name: '移动' }));
    };

    // 1. Root request moved to root: root has 3 siblings, post-removal append index is 2.
    mockTreeClient(moveWorkspace);
    await renderLoaded('http://127.0.0.1:8787/login');
    vi.mocked(desktopClient.treeMove).mockResolvedValueOnce(moveWorkspace);
    await openMoveAndConfirm('request:req-3', '');
    await waitFor(() =>
      expect(desktopClient.treeMove).toHaveBeenCalledWith({
        collectionId: 'col-default',
        nodeKind: 'request',
        nodeId: 'req-3',
        targetParentFolderId: null,
        targetIndex: 2,
        baseRevision: 'rev-col-1',
      }),
    );
    await waitFor(() => expect(toastElement('tree')?.textContent).toContain('已移动'));

    // 2. Root folder moved to root: same parent, append index is siblingCount - 1 = 2.
    cleanup();
    mockTreeClient(moveWorkspace);
    await renderLoaded('http://127.0.0.1:8787/login');
    vi.mocked(desktopClient.treeMove).mockResolvedValueOnce(moveWorkspace);
    await openMoveAndConfirm(`folder:${folderEmpty}`, '');
    await waitFor(() =>
      expect(desktopClient.treeMove).toHaveBeenCalledWith({
        collectionId: 'col-default',
        nodeKind: 'folder',
        nodeId: folderEmpty,
        targetParentFolderId: null,
        targetIndex: 2,
        baseRevision: 'rev-col-1',
      }),
    );

    // 3. Request moved to its current folder: that folder has 3 children, append index is 2.
    cleanup();
    mockTreeClient(moveWorkspace);
    await renderLoaded('http://127.0.0.1:8787/login');
    vi.mocked(desktopClient.treeMove).mockResolvedValueOnce(moveWorkspace);
    await openMoveAndConfirm('request:req-1', folderAuth);
    await waitFor(() =>
      expect(desktopClient.treeMove).toHaveBeenCalledWith({
        collectionId: 'col-default',
        nodeKind: 'request',
        nodeId: 'req-1',
        targetParentFolderId: folderAuth,
        targetIndex: 2,
        baseRevision: 'rev-col-1',
      }),
    );

    // 4. Different parent still appends at the target's current direct child count (root = 3).
    cleanup();
    mockTreeClient(moveWorkspace);
    await renderLoaded('http://127.0.0.1:8787/login');
    vi.mocked(desktopClient.treeMove).mockResolvedValueOnce(moveWorkspace);
    await openMoveAndConfirm('request:req-2', '');
    await waitFor(() =>
      expect(desktopClient.treeMove).toHaveBeenCalledWith({
        collectionId: 'col-default',
        nodeKind: 'request',
        nodeId: 'req-2',
        targetParentFolderId: null,
        targetIndex: 3,
        baseRevision: 'rev-col-1',
      }),
    );

    // 5. SAVE_CONFLICT stays localized and keeps the move dialog open.
    cleanup();
    mockTreeClient(moveWorkspace);
    await renderLoaded('http://127.0.0.1:8787/login');
    vi.mocked(desktopClient.treeMove).mockRejectedValueOnce(apiError('SAVE_CONFLICT', 'conflict'));
    await openMoveAndConfirm('request:req-3', '');
    await waitFor(() => expect(toastElement('tree')?.textContent).toContain('保存冲突'));
    expect(screen.getByRole('dialog', { name: '移入文件夹' })).toBeTruthy();
  });

  it('confirms active dirty request deletion via safe Toast, handles Escape/Tab and falls back to next request', async () => {
    const simpleWorkspace: WorkspaceOpenResponse = {
      ...treeWorkspace,
      collections: [
        {
          id: 'col-default',
          name: 'Default',
          revision: 'rev-col-1',
          nodes: [
            { kind: 'request', requestId: 'req-1' },
            { kind: 'request', requestId: 'req-2' },
          ],
          requestIds: ['req-1', 'req-2'],
        },
      ],
      requests: treeWorkspace.requests.filter((request) => request.id !== 'req-3'),
    };
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(simpleWorkspace);
    await renderLoaded('http://127.0.0.1:8787/login');
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/dirty' },
    });
    expect(screen.getByText('未保存')).toBeTruthy();
    fireEvent.click(treeMore('request:req-1'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '删除' }));
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('未保存');
    expect(dialog.textContent).toContain('Sign in');
    const cancel = within(dialog).getByRole('button', { name: '取消删除' });
    const accept = within(dialog).getByRole('button', { name: '确认删除请求' });
    expect(document.activeElement).toBe(cancel);
    fireEvent.keyDown(dialog, { key: 'Tab' });
    expect(document.activeElement).toBe(accept);
    fireEvent.keyDown(dialog, { key: 'Tab' });
    expect(document.activeElement).toBe(cancel);
    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    await waitFor(() =>
      expect((document.activeElement as HTMLElement).dataset.treeKey).toBe('request:req-1'),
    );
    expect(desktopClient.requestDelete).not.toHaveBeenCalled();
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/dirty',
    );
    expect(screen.getByText('未保存')).toBeTruthy();

    const afterDelete: WorkspaceOpenResponse = {
      ...simpleWorkspace,
      collections: [
        {
          ...simpleWorkspace.collections[0],
          revision: 'rev-col-2',
          nodes: [{ kind: 'request', requestId: 'req-2' }],
          requestIds: ['req-2'],
        },
      ],
      requests: simpleWorkspace.requests.filter((request) => request.id === 'req-2'),
    };
    vi.mocked(desktopClient.requestDelete).mockResolvedValueOnce(afterDelete);
    fireEvent.click(treeMore('request:req-1'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '删除' }));
    const secondDialog = await screen.findByRole('alertdialog');
    fireEvent.click(within(secondDialog).getByRole('button', { name: '确认删除请求' }));
    await waitFor(() =>
      expect(desktopClient.requestDelete).toHaveBeenCalledWith({ requestId: 'req-1' }),
    );
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/me',
      ),
    );
    expect(toastElement('tree')?.textContent).toContain('请求已删除');
    expect(screen.getByText('已保存')).toBeTruthy();

    // Deleting the last remaining active request clears the workbench to the empty state.
    const emptyView: WorkspaceOpenResponse = {
      ...afterDelete,
      collections: [
        {
          ...afterDelete.collections[0],
          revision: 'rev-col-3',
          nodes: [],
          requestIds: [],
        },
      ],
      requests: [],
    };
    vi.mocked(desktopClient.requestDelete).mockResolvedValueOnce(emptyView);
    fireEvent.click(treeMore('request:req-2'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '删除' }));
    const lastDialog = await screen.findByRole('alertdialog');
    fireEvent.click(within(lastDialog).getByRole('button', { name: '确认删除请求' }));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(''),
    );
    expect(screen.getByText('暂无请求')).toBeTruthy();
  });

  it('blocks non-empty/last deletes locally, handles conflicts, refresh and load failures', async () => {
    const emptyLastWorkspace: WorkspaceOpenResponse = {
      ...treeWorkspace,
      collections: [{ ...treeWorkspace.collections[0], nodes: [], requestIds: [] }],
      requests: [],
    };
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(emptyLastWorkspace);
    vi.mocked(desktopClient.requestLoad).mockReset();
    render(<App />);
    await waitFor(() => expect(healthStatus().textContent).toContain('已连接'));
    await waitFor(() => expect(screen.getByRole('tree')).toBeTruthy());
    fireEvent.click(treeMore('collection:col-default'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '删除' }));
    expect(toastElement('tree')?.textContent).toContain('工作区至少保留一个集合');
    expect(desktopClient.collectionDelete).not.toHaveBeenCalled();

    // Non-empty folder and collection are blocked with localized toasts.
    cleanup();
    mockTreeClient();
    await renderLoaded('http://127.0.0.1:8787/login');
    fireEvent.click(treeMore(`folder:${folderAuth}`));
    fireEvent.click(await screen.findByRole('menuitem', { name: '删除' }));
    expect(toastElement('tree')?.textContent).toContain('文件夹非空，无法删除');
    expect(desktopClient.folderDelete).not.toHaveBeenCalled();
    fireEvent.click(treeMore('collection:col-default'));
    fireEvent.click(await screen.findByRole('menuitem', { name: '删除' }));
    expect(toastElement('tree')?.textContent).toContain('集合非空，无法删除');
    expect(desktopClient.collectionDelete).not.toHaveBeenCalled();

    // Empty folder delete succeeds.
    const withEmptyFolder: WorkspaceOpenResponse = {
      ...treeWorkspace,
      collections: [
        {
          ...treeWorkspace.collections[0],
          nodes: [
            ...treeWorkspace.collections[0].nodes,
            { kind: 'folder', id: folderEmpty, name: 'Empty', children: [] },
          ],
        },
      ],
    };
    cleanup();
    mockTreeClient(withEmptyFolder);
    await renderLoaded('http://127.0.0.1:8787/login');
    const afterEmptyDelete: WorkspaceOpenResponse = {
      ...withEmptyFolder,
      collections: [
        {
          ...withEmptyFolder.collections[0],
          revision: 'rev-col-2',
          nodes: treeWorkspace.collections[0].nodes,
        },
      ],
    };
    vi.mocked(desktopClient.folderDelete).mockResolvedValueOnce(afterEmptyDelete);
    fireEvent.click(treeMore(`folder:${folderEmpty}`));
    fireEvent.click(await screen.findByRole('menuitem', { name: '删除' }));
    await waitFor(() =>
      expect(desktopClient.folderDelete).toHaveBeenCalledWith({
        collectionId: 'col-default',
        folderId: folderEmpty,
        baseRevision: 'rev-col-1',
      }),
    );
    await waitFor(() => expect(screen.queryByText('Empty')).toBeNull());
    expect(toastElement('tree')?.textContent).toContain('文件夹已删除');

    // SAVE_CONFLICT on a tree operation is localized and does not overwrite state.
    cleanup();
    mockTreeClient();
    await renderLoaded('http://127.0.0.1:8787/login');
    vi.mocked(desktopClient.collectionCreate).mockRejectedValueOnce(
      apiError('SAVE_CONFLICT', 'conflict'),
    );
    fireEvent.click(screen.getByRole('button', { name: '新建集合' }));
    const dialog = await screen.findByRole('dialog', { name: '新建集合' });
    fireEvent.change(within(dialog).getByLabelText('名称'), { target: { value: 'Conflict' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建' }));
    await waitFor(() => expect(toastElement('tree')?.textContent).toContain('保存冲突'));
    expect(screen.getByRole('dialog', { name: '新建集合' })).toBeTruthy();
    fireEvent.keyDown(screen.getByRole('dialog', { name: '新建集合' }), { key: 'Escape' });

    // Refresh failure keeps the current draft and dirty state, with localized storage error.
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/dirty-refresh' },
    });
    vi.mocked(desktopClient.workspaceOpen).mockRejectedValueOnce(
      apiError('STORAGE_ERROR', 'Failed to read collection file'),
    );
    fireEvent.click(screen.getByRole('button', { name: '刷新工作区' }));
    const refreshConfirm = await screen.findByRole('alertdialog');
    fireEvent.click(within(refreshConfirm).getByRole('button', { name: '确认刷新' }));
    await waitFor(() => expect(toastElement('tree')?.textContent).toContain('存储操作失败'));
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/dirty-refresh',
    );
    expect(screen.getByText('未保存')).toBeTruthy();
    await waitFor(() =>
      expect(
        (screen.getByRole('button', { name: '刷新工作区' }) as HTMLButtonElement).disabled,
      ).toBe(false),
    );

    // Localized not-found and locked errors for tree operations.
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValueOnce(treeWorkspace);
    fireEvent.click(screen.getByRole('button', { name: '刷新工作区' }));
    const refreshConfirm2 = await screen.findByRole('alertdialog');
    fireEvent.click(within(refreshConfirm2).getByRole('button', { name: '确认刷新' }));
    await waitFor(() => expect(toastElement('tree')?.textContent).toContain('工作区已刷新'));
    await waitFor(() => expect(toastElement('tree')?.textContent).toContain('工作区已刷新'));
    vi.mocked(desktopClient.collectionCreate).mockRejectedValueOnce(
      apiError('COLLECTION_NOT_FOUND', 'Collection was not found'),
    );
    fireEvent.click(screen.getByRole('button', { name: '新建集合' }));
    const dialog2 = await screen.findByRole('dialog', { name: '新建集合' });
    fireEvent.change(within(dialog2).getByLabelText('名称'), { target: { value: 'Missing' } });
    fireEvent.click(within(dialog2).getByRole('button', { name: '创建' }));
    await waitFor(() =>
      expect(toastElement('tree')?.textContent).toContain('集合不存在或已被删除'),
    );
    fireEvent.keyDown(dialog2, { key: 'Escape' });
    vi.mocked(desktopClient.folderCreate).mockRejectedValueOnce(
      apiError('WORKSPACE_LOCKED', 'Workspace is locked by another process'),
    );
    fireEvent.click(screen.getByRole('button', { name: '新建文件夹' }));
    const dialog3 = await screen.findByRole('dialog', { name: '新建文件夹' });
    fireEvent.change(within(dialog3).getByLabelText('名称'), { target: { value: 'Locked' } });
    fireEvent.click(within(dialog3).getByRole('button', { name: '创建' }));
    await waitFor(() =>
      expect(toastElement('tree')?.textContent).toContain('工作区被其他进程占用'),
    );
  });
});
