import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from '../../App';
import { desktopClient } from '../../contract/client';
import type {
  HistoryItem,
  RequestDefinition,
  WorkspaceOpenResponse,
} from '../../contract/generated';
import {
  closeButton,
  completedEvent,
  deferred,
  flushMicrotasks,
  healthOk,
  mockExecutions,
  openViaTree,
  renderApp,
  startedEvent,
  tabByTitle,
  tabElements,
  toastByKey,
  urlInput,
  workspaceFixture,
} from './tabsTestSupport';

vi.mock('../../contract/client', () => ({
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
    treeAuthUpdate: vi.fn(),
    authOAuth2Begin: vi.fn(),
    authOAuth2Complete: vi.fn(),
    authOAuth2Acquire: vi.fn(),
    authOAuth2Refresh: vi.fn(),
    authOAuth2Clear: vi.fn(),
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
    globalsLoad: vi.fn(),
    globalsUpdate: vi.fn(),
    collectionVariablesLoad: vi.fn(),
    collectionVariablesUpdate: vi.fn(),
    networkLoad: vi.fn(),
    networkUpdate: vi.fn(),
    networkCertificateSet: vi.fn(),
    networkCertificateClear: vi.fn(),
    cookieJarList: vi.fn(),
    cookieJarClear: vi.fn(),
    importPlanCreate: vi.fn(),
    importPlanDiscard: vi.fn(),
    importApply: vi.fn(),
    requestExportCurl: vi.fn(),
  },
  createEventChannel: vi.fn(),
}));

function scopeOf(collectionId: string) {
  return collectionId === 'col-a'
    ? {
        variables: [{ key: 'a_key', value: 'a_value', enabled: true }],
        revision: 'rev-a-vars',
      }
    : {
        variables: [{ key: 'b_key', value: 'b_value', enabled: true }],
        revision: 'rev-b-vars',
      };
}

function controlledFile(name: string, type = 'application/octet-stream') {
  const bytes = deferred<ArrayBuffer>();
  const file = {
    name,
    type,
    size: 5,
    arrayBuffer: () => bytes.promise,
  } as unknown as File;
  return {
    file,
    resolve: (text: string) => bytes.resolve(new TextEncoder().encode(text).buffer),
    reject: (error: unknown) => bytes.reject(error),
  };
}

function selectFile(input: HTMLElement, file: File) {
  Object.defineProperty(input, 'files', { value: [file], configurable: true });
  fireEvent.change(input);
}

function historyItem(executionId: string, url: string): HistoryItem {
  return {
    executionId,
    requestId: 'req-a',
    method: 'GET',
    url,
    headers: [],
    status: 'success',
    httpStatus: 200,
    errorCode: null,
    errorMessage: null,
    startedAt: '2026-12-24T00:00:00Z',
    finishedAt: '2026-12-24T00:00:01Z',
    durationMs: '5',
    bodySizeBytes: '2',
    previewTruncated: false,
    hasBody: false,
  };
}

beforeEach(() => {
  vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
  vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspaceFixture());
  vi.mocked(desktopClient.requestLoad)
    .mockReset()
    .mockImplementation(async ({ requestId }) => {
      const found = definitionsForTests()[requestId];
      if (found === undefined) throw new Error(`missing request ${requestId}`);
      return found;
    });
  vi.mocked(desktopClient.requestSave)
    .mockReset()
    .mockImplementation(async ({ draft }) => ({
      ...(definitionsForTests()['req-a'] as RequestDefinition),
      ...draft,
      id: draft.id ?? 'req-new',
      name: draft.name,
      revision: 'rev-saved',
    }));
  vi.mocked(desktopClient.requestExecute).mockReset().mockResolvedValue({ executionId: 'exec-1' });
  vi.mocked(desktopClient.requestCancel).mockReset().mockResolvedValue({
    executionId: 'exec-1',
    outcome: 'requested',
  });
  vi.mocked(desktopClient.historyList)
    .mockReset()
    .mockResolvedValue({ items: [], nextCursor: null });
  vi.mocked(desktopClient.executionReadBody).mockReset();
  vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue({
    environments: [],
    activeEnvironmentId: null,
  });
  vi.mocked(desktopClient.authList).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.exampleList)
    .mockReset()
    .mockImplementation(async ({ requestId }) => ({
      requestId,
      examples: [],
    }));
  vi.mocked(desktopClient.exampleDelete).mockReset();
  vi.mocked(desktopClient.globalsLoad)
    .mockReset()
    .mockResolvedValue({ variables: [], revision: null });
  vi.mocked(desktopClient.collectionVariablesLoad)
    .mockReset()
    .mockImplementation(async ({ collectionId }) => scopeOf(collectionId));
  vi.mocked(desktopClient.collectionVariablesUpdate)
    .mockReset()
    .mockImplementation(async ({ variables }) => ({ variables, revision: 'rev-saved' }));
  vi.mocked(desktopClient.globalsUpdate)
    .mockReset()
    .mockImplementation(async ({ variables }) => ({ variables, revision: 'rev-saved' }));
  vi.mocked(desktopClient.networkLoad)
    .mockReset()
    .mockResolvedValue({
      revision: null,
      settings: {
        followRedirects: true,
        maxRedirects: 5,
        preserveMethodOnRedirect: false,
        preserveAuthorizationOnCrossHost: false,
        removeRefererOnRedirect: true,
        retry: {
          maxAttempts: 1,
          backoffMs: '100',
          maxBackoffMs: '1000',
          jitter: false,
          totalDeadlineMs: null,
          allowNonIdempotent: false,
        },
        tls: { insecureSkipVerify: false },
        proxy: { mode: 'none', url: null, noProxy: [] },
        cookieJar: { enabled: true, domainsAllowlist: [] },
      },
      certificates: { caConfigured: false, clientIdentityConfigured: false },
    });
  vi.mocked(desktopClient.cookieJarList).mockReset().mockResolvedValue({ cookies: [] });
  vi.mocked(desktopClient.requestDelete).mockReset();
  Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
  window.localStorage.removeItem('apix.workbench.splitRatio');
  window.localStorage.removeItem('apix.tree.collapsed');
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  window.localStorage.removeItem('apix.workbench.splitRatio');
  window.localStorage.removeItem('apix.tree.collapsed');
});

function definitionsForTests(): Record<string, RequestDefinition> {
  const base: RequestDefinition = {
    formatVersion: 1,
    id: 'req-a',
    name: 'Alpha',
    revision: 'rev-a',
    method: 'GET',
    url: 'http://api.test/a',
    query: [],
    headers: [],
    bodyKind: 'none',
    body: '',
    formFields: [],
    preRequestScript: null,
    postResponseScript: null,
    timeoutMs: '30000',
    authRef: null,
    authMode: 'inherit',
    pathParams: [],
    multipartFields: [],
    bodyFileName: null,
    graphqlVariables: '',
    graphqlOperationName: null,
    variables: [],
  };
  return {
    'req-a': base,
    'req-b': {
      ...base,
      id: 'req-b',
      name: undefined,
      method: 'POST',
      url: 'http://api.test/b',
      revision: 'rev-b',
    },
    'req-c': {
      ...base,
      id: 'req-c',
      name: undefined,
      method: 'PUT',
      url: 'http://api.test/c',
      revision: 'rev-c',
    },
    'req-d': {
      ...base,
      id: 'req-d',
      name: undefined,
      method: 'DELETE',
      url: 'http://api.test/d',
      revision: 'rev-d',
    },
    'req-e': {
      ...base,
      id: 'req-e',
      name: undefined,
      method: 'PATCH',
      url: 'http://api.test/e',
      revision: 'rev-e',
    },
  };
}

vi.setConfig({ testTimeout: 30000 });

describe('V0.1-012 S2a R1 regressions', () => {
  it('C1 follows the active collection when the panel is closed, pins while open, and resyncs after close', async () => {
    await renderApp();
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    await openViaTree(/api\.test\/c/, 'http://api.test/c');
    fireEvent.click(tabByTitle(/api\.test\/a/));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/a'));
    vi.mocked(desktopClient.collectionVariablesLoad).mockClear();

    // Opening the panel first render loads only the current active collection.
    fireEvent.click(screen.getByRole('button', { name: '变量' }));
    const panel = await screen.findByRole('dialog', { name: '变量作用域' });
    fireEvent.click(within(panel).getByRole('tab', { name: '集合' }));
    await waitFor(() =>
      expect((within(panel).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('a_key'),
    );
    expect(vi.mocked(desktopClient.collectionVariablesLoad).mock.calls).toEqual([
      [{ collectionId: 'col-a' }],
    ]);
    fireEvent.change(within(panel).getByLabelText('变量值 1'), {
      target: { value: 'a_edited' },
    });
    await waitFor(() => expect(within(panel).getByText('变量未保存')).toBeTruthy());

    // Switching and closing tabs while open keeps the pinned col-a context and draft.
    fireEvent.click(tabByTitle(/api\.test\/b/));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/b'));
    fireEvent.click(closeButton(tabByTitle(/api\.test\/c/)));
    await waitFor(() => expect(tabElements()).toHaveLength(2));
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(vi.mocked(desktopClient.collectionVariablesLoad).mock.calls).toHaveLength(1);
    expect((within(panel).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('a_key');
    expect((within(panel).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a_edited');
    expect(within(panel).getByText('变量未保存')).toBeTruthy();

    // Closing the panel and reopening on B loads col-b once, with no stale col-a call.
    fireEvent.click(within(panel).getByRole('button', { name: '关闭变量面板' }));
    const confirm = await screen.findByRole('alertdialog');
    fireEvent.click(within(confirm).getByRole('button', { name: '放弃修改' }));
    await waitFor(() => expect(screen.queryByRole('dialog', { name: '变量作用域' })).toBeNull());
    fireEvent.click(screen.getByRole('button', { name: '变量' }));
    const reopened = await screen.findByRole('dialog', { name: '变量作用域' });
    fireEvent.click(within(reopened).getByRole('tab', { name: '集合' }));
    await waitFor(() =>
      expect((within(reopened).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('b_key'),
    );
    expect(
      vi.mocked(desktopClient.collectionVariablesLoad).mock.calls.map((call) => call[0]),
    ).toEqual([{ collectionId: 'col-a' }, { collectionId: 'col-b' }]);
    expect((within(reopened).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('b_value');
  });

  it('C2 binary file read writes only the originating tab and drops after close or reload', async () => {
    await renderApp();
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    fireEvent.click(tabByTitle(/api\.test\/a/));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/a'));
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'binary' } });
    const first = controlledFile('first.bin');
    const input = screen.getByLabelText('选择二进制文件');
    selectFile(input, first.file);
    fireEvent.click(tabByTitle(/api\.test\/b/));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/b'));
    expect(tabByTitle(/api\.test\/b/).getAttribute('data-dirty')).toBe('false');
    await act(async () => {
      first.resolve('hello');
      await flushMicrotasks(2);
    });
    expect(tabByTitle(/api\.test\/b/).getAttribute('data-dirty')).toBe('false');
    expect(urlInput().value).toBe('http://api.test/b');
    fireEvent.click(tabByTitle(/api\.test\/a/));
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-dirty')).toBe('true');
    expect(document.querySelector('.body-binary-meta')?.textContent).toContain('first.bin');

    // Reloading the originating tab while the read is pending discards the result.
    vi.mocked(desktopClient.requestSave).mockRejectedValueOnce({
      code: 'SAVE_CONFLICT',
      message: 'conflict',
      retryable: false,
      fieldErrors: [],
      details: null,
    });
    const second = controlledFile('second.bin');
    selectFile(screen.getByLabelText('选择二进制文件'), second.file);
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(toastByKey('save')?.textContent).toContain('保存冲突'));
    fireEvent.click(screen.getByRole('button', { name: '重新加载最新版本' }));
    const confirm = await screen.findByRole('alertdialog');
    fireEvent.click(within(confirm).getByRole('button', { name: '确认重新加载（丢弃草稿）' }));
    await waitFor(() => expect(screen.getByText('已保存')).toBeTruthy());
    await act(async () => {
      second.resolve('reloaded');
      await flushMicrotasks(2);
    });
    expect(document.querySelector('.body-binary-meta')?.textContent ?? '').not.toContain(
      'second.bin',
    );
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-dirty')).toBe('false');

    // Closing the originating tab while a read is pending drops the result without touching B.
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'binary' } });
    const third = controlledFile('third.bin');
    selectFile(screen.getByLabelText('选择二进制文件'), third.file);
    fireEvent.click(closeButton(tabByTitle(/api\.test\/a/)));
    const closeConfirm = await screen.findByRole('alertdialog');
    fireEvent.click(within(closeConfirm).getByRole('button', { name: '确认关闭标签' }));
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    await act(async () => {
      third.resolve('closed');
      await flushMicrotasks(2);
    });
    expect(tabByTitle(/api\.test\/b/).getAttribute('data-dirty')).toBe('false');
    expect(urlInput().value).toBe('http://api.test/b');
    expect(screen.queryByText(/third\.bin/)).toBeNull();
  });

  it('C2 multipart file read writes only the originating row/tab and drops after close', async () => {
    await renderApp();
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    fireEvent.click(tabByTitle(/api\.test\/a/));
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'formData' } });
    fireEvent.click(screen.getByRole('button', { name: /添加文件字段/ }));
    const pending = controlledFile('multi.txt', 'text/plain');
    selectFile(screen.getByLabelText('选择文件 1'), pending.file);
    fireEvent.click(tabByTitle(/api\.test\/b/));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/b'));
    await act(async () => {
      pending.resolve('multipart');
      await flushMicrotasks(2);
    });
    expect(tabByTitle(/api\.test\/b/).getAttribute('data-dirty')).toBe('false');
    expect(urlInput().value).toBe('http://api.test/b');
    fireEvent.click(tabByTitle(/api\.test\/a/));
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-dirty')).toBe('true');
    expect(document.querySelector('.multipart-file-meta')?.textContent).toContain('multi.txt');

    const closing = controlledFile('closing.txt', 'text/plain');
    selectFile(screen.getByLabelText('选择文件 1'), closing.file);
    fireEvent.click(closeButton(tabByTitle(/api\.test\/a/)));
    const confirm = await screen.findByRole('alertdialog');
    fireEvent.click(within(confirm).getByRole('button', { name: '确认关闭标签' }));
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    await act(async () => {
      closing.resolve('late');
      await flushMicrotasks(2);
    });
    expect(tabByTitle(/api\.test\/b/).getAttribute('data-dirty')).toBe('false');
    expect(screen.queryByText(/closing\.txt/)).toBeNull();
  });

  it('C3 closing a running tab triggers history and cookie refresh once before removal', async () => {
    const calls = mockExecutions();
    await renderApp();
    const historyBefore = vi.mocked(desktopClient.historyList).mock.calls.length;
    const cookiesBefore = vi.mocked(desktopClient.cookieJarList).mock.calls.length;
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-close' });
      await Promise.resolve();
    });
    act(() => calls[0].onEvent(startedEvent('exec-close', 1)));
    await waitFor(() =>
      expect(tabByTitle(/api\.test\/a/).getAttribute('data-running')).toBe('true'),
    );
    fireEvent.click(closeButton(tabByTitle(/api\.test\/a/)));
    const confirm = await screen.findByRole('alertdialog');
    fireEvent.click(within(confirm).getByRole('button', { name: '确认关闭标签' }));
    await waitFor(() => expect(desktopClient.requestCancel).toHaveBeenCalledTimes(1));
    act(() =>
      calls[0].onEvent({ ...completedEvent('exec-close', 3), type: 'cancelled', httpStatus: null }),
    );
    await waitFor(() =>
      expect(vi.mocked(desktopClient.historyList).mock.calls.length).toBe(historyBefore + 1),
    );
    await waitFor(() =>
      expect(vi.mocked(desktopClient.cookieJarList).mock.calls.length).toBe(cookiesBefore + 1),
    );
    expect(tabElements()).toHaveLength(1);
    expect(urlInput().value).toBe('');
    act(() =>
      calls[0].onEvent({ ...completedEvent('exec-close', 4), type: 'cancelled', httpStatus: null }),
    );
    await flushMicrotasks();
    expect(vi.mocked(desktopClient.historyList).mock.calls.length).toBe(historyBefore + 1);
    expect(vi.mocked(desktopClient.cookieJarList).mock.calls.length).toBe(cookiesBefore + 1);
  });

  it('C3 cancel failure retry terminal and workspace-reset late terminal trigger side effects once', async () => {
    const calls = mockExecutions();
    vi.mocked(desktopClient.requestCancel).mockRejectedValueOnce(new Error('cancel down'));
    await renderApp();
    const historyBefore = vi.mocked(desktopClient.historyList).mock.calls.length;
    const cookiesBefore = vi.mocked(desktopClient.cookieJarList).mock.calls.length;
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-retry' });
      await Promise.resolve();
    });
    act(() => calls[0].onEvent(startedEvent('exec-retry', 1)));
    await waitFor(() =>
      expect(tabByTitle(/api\.test\/a/).getAttribute('data-running')).toBe('true'),
    );
    fireEvent.click(screen.getByRole('button', { name: '取消' }));
    await waitFor(() => expect(vi.mocked(desktopClient.requestCancel).mock.calls.length).toBe(1));
    await waitFor(() => expect(toastByKey('request')).not.toBeNull());
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-running')).toBe('true');
    vi.mocked(desktopClient.requestCancel).mockResolvedValueOnce({
      executionId: 'exec-retry',
      outcome: 'requested',
    });
    fireEvent.click(screen.getByRole('button', { name: '取消' }));
    await waitFor(() => expect(vi.mocked(desktopClient.requestCancel).mock.calls.length).toBe(2));
    act(() =>
      calls[0].onEvent({ ...completedEvent('exec-retry', 2), type: 'cancelled', httpStatus: null }),
    );
    await waitFor(() =>
      expect(vi.mocked(desktopClient.historyList).mock.calls.length).toBe(historyBefore + 1),
    );
    await waitFor(() =>
      expect(vi.mocked(desktopClient.cookieJarList).mock.calls.length).toBe(cookiesBefore + 1),
    );

    // Reset workspace while a new execution is running; its late terminal triggers side effects only.
    const resetCalls = mockExecutions();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(resetCalls).toHaveLength(1));
    await act(async () => {
      resetCalls[0].resolve({ executionId: 'exec-reset' });
      await Promise.resolve();
    });
    act(() => resetCalls[0].onEvent(startedEvent('exec-reset', 1)));
    await waitFor(() =>
      expect(tabByTitle(/api\.test\/a/).getAttribute('data-running')).toBe('true'),
    );
    const switched: WorkspaceOpenResponse = {
      ...workspaceFixture(),
      workspaceId: 'ws-r1-reset-2',
      requests: [
        {
          id: 'req-b',
          name: undefined,
          method: 'POST',
          url: 'http://api.test/b',
          revision: 'rev-b',
        },
      ],
      collections: [
        {
          id: 'col-b',
          name: 'Collection B',
          revision: 'rev-col-b',
          nodes: [{ kind: 'request', requestId: 'req-b' }],
          requestIds: ['req-b'],
        },
      ],
    };
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValueOnce(switched);
    const historyAfterRetry = vi.mocked(desktopClient.historyList).mock.calls.length;
    const cookiesAfterRetry = vi.mocked(desktopClient.cookieJarList).mock.calls.length;
    fireEvent.click(screen.getByRole('button', { name: '刷新工作区' }));
    const refreshConfirm = await screen.findByRole('alertdialog');
    fireEvent.click(within(refreshConfirm).getByRole('button', { name: '确认刷新' }));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/b'));
    expect(tabElements()).toHaveLength(1);
    act(() => resetCalls[0].onEvent(completedEvent('exec-reset', 2)));
    await waitFor(() =>
      expect(vi.mocked(desktopClient.historyList).mock.calls.length).toBe(historyAfterRetry + 1),
    );
    await waitFor(() =>
      expect(vi.mocked(desktopClient.cookieJarList).mock.calls.length).toBe(cookiesAfterRetry + 1),
    );
    expect(tabElements()).toHaveLength(1);
    expect(tabByTitle(/api\.test\/b/).getAttribute('aria-selected')).toBe('true');
    expect(toastByKey('execute')).toBeNull();
    act(() => resetCalls[0].onEvent(completedEvent('exec-reset', 3)));
    await flushMicrotasks();
    expect(vi.mocked(desktopClient.historyList).mock.calls.length).toBe(historyAfterRetry + 1);
  });

  it('C4 delayed startup loads the first request exactly once after env/auth/history', async () => {
    const env = deferred<{ environments: []; activeEnvironmentId: null }>();
    const auth = deferred<{ authConfigs: [] }>();
    vi.mocked(desktopClient.environmentList).mockReturnValueOnce(env.promise);
    vi.mocked(desktopClient.authList).mockReturnValueOnce(auth.promise);
    render(<App />);
    await waitFor(() => expect(desktopClient.environmentList).toHaveBeenCalledTimes(1));
    expect(desktopClient.requestLoad).not.toHaveBeenCalled();
    expect(screen.queryByLabelText('请求 URL')).toBeNull();
    expect(document.querySelector('main.content .sidebar-note')?.textContent).toContain(
      '正在打开工作区',
    );
    await act(async () => {
      env.resolve({ environments: [], activeEnvironmentId: null });
      await Promise.resolve();
    });
    await waitFor(() => expect(desktopClient.authList).toHaveBeenCalledTimes(1));
    expect(desktopClient.requestLoad).not.toHaveBeenCalled();
    await act(async () => {
      auth.resolve({ authConfigs: [] });
      await Promise.resolve();
    });
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/a'));
    await flushMicrotasks();
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(1);
    expect(tabElements()).toHaveLength(1);
    expect(tabByTitle(/api\.test\/a/).getAttribute('aria-selected')).toBe('true');
  });

  it('C5 history refresh uses latest-request guards for out-of-order success and failure', async () => {
    const calls = mockExecutions();
    await renderApp();
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    fireEvent.click(screen.getByRole('button', { name: '历史' }));
    const item = (id: string, url: string) => historyItem(id, url);
    const queue: Array<ReturnType<typeof deferred<{ items: HistoryItem[]; nextCursor: null }>>> =
      [];
    vi.mocked(desktopClient.historyList).mockImplementation(() => {
      const next = deferred<{ items: HistoryItem[]; nextCursor: null }>();
      queue.push(next);
      return next.promise;
    });

    // A and B run concurrently, then both terminal events trigger non-appended refreshes.
    fireEvent.click(tabByTitle(/api\.test\/a/));
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-a' });
      await Promise.resolve();
    });
    act(() => calls[0].onEvent(startedEvent('exec-a', 1)));
    fireEvent.click(tabByTitle(/api\.test\/b/));
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(2));
    await act(async () => {
      calls[1].resolve({ executionId: 'exec-b' });
      await Promise.resolve();
    });
    act(() => calls[1].onEvent(startedEvent('exec-b', 1)));
    act(() => {
      calls[0].onEvent(completedEvent('exec-a', 2));
      calls[1].onEvent(completedEvent('exec-b', 2));
    });
    await waitFor(() => expect(queue).toHaveLength(2));
    // Newer (second) request resolves first with both items; older resolves later with one.
    await act(async () => {
      queue[1].resolve({
        items: [item('exec-a', 'http://api.test/a'), item('exec-b', 'http://api.test/b')],
        nextCursor: null,
      });
      await Promise.resolve();
    });
    await waitFor(() =>
      expect(screen.getAllByRole('button', { name: /HTTP 200/ })).toHaveLength(2),
    );
    const refreshButton = screen.getByRole('button', { name: '刷新历史' }) as HTMLButtonElement;
    expect(refreshButton.disabled).toBe(false);
    await act(async () => {
      queue[0].resolve({ items: [item('exec-stale', 'http://api.test/stale')], nextCursor: null });
      await Promise.resolve();
    });
    await flushMicrotasks();
    expect(screen.getAllByRole('button', { name: /HTTP 200/ })).toHaveLength(2);
    expect(screen.queryByText(/api\.test\/stale/)).toBeNull();
    expect(refreshButton.disabled).toBe(false);

    // Second pair: newer succeeds, older fails; stale error must not toast or clear loading.
    queue.length = 0;
    fireEvent.click(tabByTitle(/api\.test\/a/));
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(3));
    await act(async () => {
      calls[2].resolve({ executionId: 'exec-a2' });
      await Promise.resolve();
    });
    act(() => calls[2].onEvent(startedEvent('exec-a2', 1)));
    fireEvent.click(tabByTitle(/api\.test\/b/));
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(4));
    await act(async () => {
      calls[3].resolve({ executionId: 'exec-b2' });
      await Promise.resolve();
    });
    act(() => calls[3].onEvent(startedEvent('exec-b2', 1)));
    act(() => {
      calls[2].onEvent(completedEvent('exec-a2', 2));
      calls[3].onEvent(completedEvent('exec-b2', 2));
    });
    await waitFor(() => expect(queue).toHaveLength(2));
    await act(async () => {
      queue[1].resolve({
        items: [item('exec-a2', 'http://api.test/a2'), item('exec-b2', 'http://api.test/b2')],
        nextCursor: null,
      });
      await Promise.resolve();
    });
    await waitFor(() =>
      expect(screen.getAllByRole('button', { name: /HTTP 200/ })).toHaveLength(2),
    );
    await act(async () => {
      queue[0].reject(new Error('stale history failure'));
      await Promise.resolve();
    });
    await flushMicrotasks();
    expect(toastByKey('history')).toBeNull();
    expect(screen.getAllByRole('button', { name: /HTTP 200/ })).toHaveLength(2);
    expect((screen.getByRole('button', { name: '刷新历史' }) as HTMLButtonElement).disabled).toBe(
      false,
    );
  });
});
