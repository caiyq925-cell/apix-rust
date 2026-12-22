import { act, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import {
  type ApiError,
  type CancelResponse,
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
  preRequestScript: null,
  postResponseScript: null,
  timeoutMs: '30000',
};

const baseWorkspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-1',
  workspaceName: 'Local Workspace',
  formatVersion: 1,
  collections: [{ id: 'col-default', name: 'Default', requestIds: ['req-1'] }],
  requests: [{ id: 'req-1', method: 'GET', url: 'http://127.0.0.1:8787/ok', revision: 'rev-1' }],
};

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
      collections: [{ id: 'col-default', name: 'Default', requestIds: ['req-1', 'req-2'] }],
      requests: [
        { id: 'req-1', method: 'GET', url: 'http://127.0.0.1:8787/a', revision: 'rev-a' },
        { id: 'req-2', method: 'POST', url: 'http://127.0.0.1:8787/b', revision: 'rev-b' },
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
    const slowA = deferred<RequestDefinition>();
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspace);
    vi.mocked(desktopClient.requestLoad)
      .mockReset()
      .mockResolvedValueOnce(defA)
      .mockReturnValueOnce(slowA.promise)
      .mockResolvedValueOnce(defB);
    const savedB: RequestDefinition = { ...defB, revision: 'rev-b2' };
    vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValueOnce(savedB);

    await renderLoaded('http://127.0.0.1:8787/a');
    const requestA = screen.getByRole('button', { name: /http:\/\/127\.0\.0\.1:8787\/a/ });
    const requestB = screen.getByRole('button', { name: /http:\/\/127\.0\.0\.1:8787\/b/ });

    fireEvent.click(requestA);
    await waitFor(() => expect(desktopClient.requestLoad).toHaveBeenCalledTimes(2));
    fireEvent.click(requestB);
    await waitFor(() => expect(desktopClient.requestLoad).toHaveBeenCalledTimes(3));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/b',
      ),
    );
    expect((screen.getByLabelText('方法') as HTMLSelectElement).value).toBe('POST');

    // The stale A response arrives after B was already selected and rendered.
    await act(async () => {
      slowA.resolve(defA);
      await Promise.resolve();
    });
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/b',
      ),
    );
    expect((screen.getByLabelText('方法') as HTMLSelectElement).value).toBe('POST');

    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/b-edited' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(desktopClient.requestSave).toHaveBeenCalledWith({
        draft: expect.objectContaining({
          id: 'req-2',
          baseRevision: 'rev-b',
          url: 'http://127.0.0.1:8787/b-edited',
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
    expect(screen.getByText(/状态码 200/)).toBeTruthy();
    expect(screen.getByText(/耗时 12ms/)).toBeTruthy();
    expect(screen.getByText(/大小 1048576 字节/)).toBeTruthy();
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
    expect(screen.getByText(/状态码 404/)).toBeTruthy();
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
    expect(screen.getByText(/状态码 200/)).toBeTruthy();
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
    expect(screen.getByText('Request workbench')).toBeTruthy();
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
      collections: [{ id: 'col-default', name: 'Default', requestIds: ['req-1', 'req-2'] }],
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

    // The stale failure belongs to A and must not appear on B.
    expect(screen.queryByText(/disk full while saving A/)).toBeNull();
    expect(screen.queryByText(/保存失败/)).toBeNull();
    expect(screen.queryByText(/stale field issue/)).toBeNull();
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/b',
    );
    expect(screen.getByText('已保存')).toBeTruthy();
    expect(screen.queryByRole('alert')).toBeNull();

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
    expect(document.querySelector('.tab-dot')?.className).not.toContain('is-dirty');
    expect(document.querySelector('.dirty-badge')?.className).not.toContain('is-dirty');
    expect(screen.getByText('已保存')).toBeTruthy();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/saved' },
    });
    expect(document.querySelector('.tab-dot')?.className).toContain('is-dirty');
    expect(document.querySelector('.dirty-badge')?.className).toContain('is-dirty');
    expect(screen.getByText('未保存')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(screen.getByText('已保存')).toBeTruthy());
    expect(document.querySelector('.tab-dot')?.className).not.toContain('is-dirty');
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
    fireEvent.click(screen.getByRole('button', { name: /127\.0\.0\.1:8787\/ok/ }));
    await waitFor(() => expect(desktopClient.requestLoad).toHaveBeenCalledTimes(2));
    expect(toastElements()).toHaveLength(0);
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalledTimes(1));
    act(() => {
      emit?.(startedEvent('exec-ok', 1));
      emit?.(completedEvent('exec-ok', 2, 200));
    });
    await waitFor(() => expect(screen.getByText(/状态码 200/)).toBeTruthy());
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
