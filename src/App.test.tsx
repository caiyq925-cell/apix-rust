import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import {
  type ApiError,
  type CancelResponse,
  type ExecuteResponse,
  type ExecutionEvent,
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

async function renderLoaded(expectedUrl = 'http://127.0.0.1:8787/ok') {
  render(<App />);
  await waitFor(() => expect(screen.getByRole('status').textContent).toContain('已连接'));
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
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('连接失败'));
    fireEvent.click(screen.getByRole('button', { name: '重试健康检查' }));
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('已连接'));
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalled());
    expect(desktopClient.healthCheck).toHaveBeenCalledTimes(2);
  });

  it('marks browser-only preview as non-desktop and never invokes IPC', async () => {
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
    render(<App />);
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('未连接桌面宿主'));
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
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('连接失败'));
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

    // Failed TLS history is chipped as a TLS error, not generic transport-failed or success.
    const historyChip = await screen.findByText('TLS 错误');
    expect(historyChip.className).toContain('status-transportFailed');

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
