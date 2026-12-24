import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import {
  type ApiError,
  type EnvironmentListResponse,
  IPC_CONTRACT_VERSION,
  type NetworkLoadResponse,
  type RequestDefinition,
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

const healthOk = {
  status: 'ready' as const,
  contractVersion: IPC_CONTRACT_VERSION,
  timestamp: '2026-12-24T00:00:00Z',
};

const baseDefinition: RequestDefinition = {
  formatVersion: 1,
  id: 'req-login',
  revision: 'rev-login',
  method: 'POST',
  url: 'https://api.test/auth/login',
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

const workspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-search-1',
  workspaceName: 'Local Workspace',
  formatVersion: 1,
  collections: [
    {
      id: 'col-payments',
      name: 'Payments',
      revision: null,
      requestIds: ['req-login', 'req-refresh', 'req-health'],
      nodes: [
        {
          kind: 'folder',
          id: 'f-auth',
          name: 'Auth',
          children: [
            {
              kind: 'folder',
              id: 'f-login',
              name: 'Login',
              children: [{ kind: 'request', requestId: 'req-login' }],
            },
            { kind: 'request', requestId: 'req-refresh' },
          ],
        },
        { kind: 'request', requestId: 'req-health' },
      ],
    },
    {
      id: 'col-users',
      name: 'Users',
      revision: null,
      requestIds: ['req-users'],
      nodes: [
        {
          kind: 'folder',
          id: 'f-admin',
          name: 'Admin Tools',
          children: [{ kind: 'request', requestId: 'req-users' }],
        },
      ],
    },
  ],
  requests: [
    {
      id: 'req-login',
      name: 'Sign in',
      method: 'POST',
      url: 'https://api.test/auth/login',
      revision: 'rev-login',
    },
    {
      id: 'req-refresh',
      name: 'Refresh Session',
      method: 'POST',
      url: 'https://api.test/auth/refresh',
      revision: 'rev-refresh',
    },
    { id: 'req-health', method: 'GET', url: 'https://api.test/health', revision: 'rev-health' },
    {
      id: 'req-users',
      name: '用户 列表',
      method: 'GET',
      url: 'https://api.test/users',
      revision: 'rev-users',
    },
  ],
};

function definitionFor(requestId: string): RequestDefinition {
  const summary = workspace.requests.find((item) => item.id === requestId);
  return {
    ...baseDefinition,
    id: requestId,
    revision: summary?.revision ?? 'rev-unknown',
    name: summary?.name,
    method: summary?.method ?? 'GET',
    url: summary?.url ?? 'https://api.test/unknown',
  };
}

const environmentList: EnvironmentListResponse = {
  environments: [{ id: 'env-default', name: 'Default', revision: 'env-rev-1', variables: [] }],
  activeEnvironmentId: 'env-default',
};

const networkLoadResponse: NetworkLoadResponse = {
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

function searchInput(): HTMLInputElement {
  return screen.getByRole('searchbox', { name: '搜索请求' }) as HTMLInputElement;
}

function methodSelect(): HTMLSelectElement {
  return screen.getByRole('combobox', { name: '方法过滤' }) as HTMLSelectElement;
}

function countText(): string {
  const count = document.querySelector('.collection-search-count');
  return count?.textContent ?? '';
}

async function renderReadyApp(): Promise<void> {
  render(<App />);
  await waitFor(() =>
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'https://api.test/auth/login',
    ),
  );
}

function resultButton(name: RegExp): HTMLElement {
  return screen.getByRole('button', { name });
}

describe('V0.1-012 S1 collection sidebar search and method filter', () => {
  beforeEach(() => {
    vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspace);
    vi.mocked(desktopClient.requestLoad)
      .mockReset()
      .mockImplementation((params) => Promise.resolve(definitionFor(params.requestId)));
    vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.historyList)
      .mockReset()
      .mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(environmentList);
    vi.mocked(desktopClient.authList).mockReset().mockResolvedValue({ authConfigs: [] });
    vi.mocked(desktopClient.networkLoad).mockReset().mockResolvedValue(networkLoadResponse);
    vi.mocked(desktopClient.cookieJarList).mockReset().mockResolvedValue({ cookies: [] });
    vi.mocked(desktopClient.exampleList)
      .mockReset()
      .mockResolvedValue({ requestId: 'req-login', examples: [] });
    Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
    window.localStorage.removeItem('apix.tree.collapsed');
    window.localStorage.removeItem('apix.workbench.splitRatio');
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
    window.localStorage.removeItem('apix.tree.collapsed');
    window.localStorage.removeItem('apix.workbench.splitRatio');
  });

  it('filters by text and method, shows count/empty state, and clear restores the collapsed tree', async () => {
    await renderReadyApp();
    const input = searchInput();
    const select = methodSelect();
    expect(select.value).toBe('all');
    expect(Array.from(select.options).map((option) => option.value)).toEqual([
      'all',
      'GET',
      'POST',
      'PUT',
      'PATCH',
      'DELETE',
      'HEAD',
      'OPTIONS',
    ]);
    expect(screen.getByRole('search', { name: '集合搜索与过滤' })).toBeTruthy();

    // Collapse a deep ancestor; filtered results must still find descendants.
    fireEvent.click(screen.getByRole('button', { name: '折叠 Auth' }));
    expect(
      document.querySelector('[data-tree-key="folder:f-auth"]')?.getAttribute('aria-expanded'),
    ).toBe('false');
    expect(screen.queryByText('Sign in')).toBeNull();

    fireEvent.change(input, { target: { value: '  SIGN  ' } });
    await waitFor(() =>
      expect(resultButton(/POST Sign in · Payments \/ Auth \/ Login/)).toBeTruthy(),
    );
    expect(
      within(screen.getByRole('list', { name: '搜索结果' })).getAllByRole('button'),
    ).toHaveLength(1);
    expect(countText()).toBe('结果 1/4');
    expect(screen.getByText('Payments / Auth / Login')).toBeTruthy();

    fireEvent.change(select, { target: { value: 'GET' } });
    await waitFor(() => expect(screen.getByText('没有匹配的请求')).toBeTruthy());
    expect(countText()).toBe('结果 0/4');
    expect(screen.queryByRole('list', { name: '搜索结果' })).toBeNull();

    fireEvent.click(screen.getByRole('button', { name: '清除过滤' }));
    await waitFor(() => expect(input.value).toBe(''));
    expect(methodSelect().value).toBe('all');
    expect(document.querySelector('.collection-search-count')).toBeNull();
    expect(screen.getByRole('tree', { name: '集合' })).toBeTruthy();
    expect(
      document.querySelector('[data-tree-key="folder:f-auth"]')?.getAttribute('aria-expanded'),
    ).toBe('false');
    expect(screen.queryByText('Sign in')).toBeNull();

    fireEvent.change(input, { target: { value: 'admin tools' } });
    await waitFor(() => expect(resultButton(/GET 用户 列表 · Users \/ Admin Tools/)).toBeTruthy());
    expect(screen.getByText('Users / Admin Tools')).toBeTruthy();

    fireEvent.change(input, { target: { value: 'auth' } });
    fireEvent.change(methodSelect(), { target: { value: 'POST' } });
    await waitFor(() =>
      expect(
        within(screen.getByRole('list', { name: '搜索结果' })).getAllByRole('button'),
      ).toHaveLength(2),
    );
    expect(countText()).toBe('结果 2/4');

    fireEvent.change(methodSelect(), { target: { value: 'DELETE' } });
    await waitFor(() => expect(screen.getByText('没有匹配的请求')).toBeTruthy());
    fireEvent.click(screen.getByRole('button', { name: '清除过滤' }));
    await waitFor(() => expect(screen.getByRole('tree', { name: '集合' })).toBeTruthy());
  });

  it('opens filtered results by click with existing dirty-draft confirmation, preserving filters on cancel', async () => {
    await renderReadyApp();
    const loadCount = vi.mocked(desktopClient.requestLoad).mock.calls.length;
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'https://api.test/dirty-draft' },
    });
    expect(screen.getByText('未保存')).toBeTruthy();
    fireEvent.change(searchInput(), { target: { value: 'Refresh' } });
    const result = await waitFor(() => resultButton(/POST Refresh Session/));

    fireEvent.click(result);
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('重新加载会丢弃当前未保存草稿');
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(loadCount);
    expect(searchInput().value).toBe('Refresh');
    expect(countText()).toBe('结果 1/4');
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'https://api.test/dirty-draft',
    );

    fireEvent.click(screen.getByRole('button', { name: '保留草稿（取消重新加载）' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(loadCount);
    expect(searchInput().value).toBe('Refresh');
    expect(resultButton(/POST Refresh Session/)).toBeTruthy();
    expect(countText()).toBe('结果 1/4');
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'https://api.test/dirty-draft',
    );
    expect(screen.getByText('未保存')).toBeTruthy();
    await waitFor(() => expect(document.activeElement).toBe(result));

    fireEvent.click(resultButton(/POST Refresh Session/));
    await screen.findByRole('alertdialog');
    fireEvent.click(screen.getByRole('button', { name: '确认重新加载（丢弃草稿）' }));
    await waitFor(() => expect(desktopClient.requestLoad).toHaveBeenCalledTimes(loadCount + 1));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'https://api.test/auth/refresh',
      ),
    );
    expect(searchInput().value).toBe('Refresh');
    expect(resultButton(/POST Refresh Session/)).toBeTruthy();
    expect(screen.getByText('已保存')).toBeTruthy();
  });

  it('opens results with keyboard Enter and keeps filter state while loading', async () => {
    await renderReadyApp();
    const loadCount = vi.mocked(desktopClient.requestLoad).mock.calls.length;
    fireEvent.change(searchInput(), { target: { value: '用户' } });
    const result = await waitFor(() => resultButton(/GET 用户 列表/));
    result.focus();
    expect(document.activeElement).toBe(result);
    fireEvent.keyDown(result, { key: 'Enter' });
    await waitFor(() => expect(desktopClient.requestLoad).toHaveBeenCalledTimes(loadCount + 1));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'https://api.test/users',
      ),
    );
    expect(searchInput().value).toBe('用户');
    expect(resultButton(/GET 用户 列表/)).toBeTruthy();
    expect(screen.getByText('已保存')).toBeTruthy();
  });

  it('lets loadSeq discard a late response and keeps the dirty draft when a result load fails', async () => {
    await renderReadyApp();
    const first = deferred<RequestDefinition>();
    const second = deferred<RequestDefinition>();
    vi.mocked(desktopClient.requestLoad)
      .mockReset()
      .mockImplementationOnce(() => first.promise)
      .mockImplementationOnce(() => second.promise);
    const baseCount = 0;

    fireEvent.change(searchInput(), { target: { value: 'auth' } });
    fireEvent.click(await waitFor(() => resultButton(/POST Sign in/)));
    await waitFor(() => expect(desktopClient.requestLoad).toHaveBeenCalledTimes(baseCount + 1));
    fireEvent.change(searchInput(), { target: { value: 'refresh' } });
    fireEvent.click(await waitFor(() => resultButton(/POST Refresh Session/)));
    await waitFor(() => expect(desktopClient.requestLoad).toHaveBeenCalledTimes(baseCount + 2));

    await act(async () => {
      first.resolve({
        ...definitionFor('req-login'),
        url: 'https://api.test/late-login-response',
      });
      await Promise.resolve();
    });
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'https://api.test/auth/login',
    );
    expect(searchInput().value).toBe('refresh');

    await act(async () => {
      second.resolve(definitionFor('req-refresh'));
      await Promise.resolve();
    });
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'https://api.test/auth/refresh',
      ),
    );

    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'https://api.test/dirty-keep' },
    });
    expect(screen.getByText('未保存')).toBeTruthy();
    vi.mocked(desktopClient.requestLoad)
      .mockReset()
      .mockRejectedValueOnce(apiError('STORAGE_ERROR', 'failed to load request'));
    fireEvent.change(searchInput(), { target: { value: '用户' } });
    fireEvent.click(await waitFor(() => resultButton(/GET 用户 列表/)));
    await screen.findByRole('alertdialog');
    fireEvent.click(screen.getByRole('button', { name: '确认重新加载（丢弃草稿）' }));
    await waitFor(() => expect(document.body.textContent).toContain('加载失败'));
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'https://api.test/dirty-keep',
    );
    expect(screen.getByText('未保存')).toBeTruthy();
    expect(searchInput().value).toBe('用户');
    expect(resultButton(/GET 用户 列表/)).toBeTruthy();
  });

  it('keeps filters across same-workspace refresh, clears them on workspace change, and never writes storage', async () => {
    await renderReadyApp();
    const setItemSpy = vi.spyOn(Storage.prototype, 'setItem');
    fireEvent.change(searchInput(), { target: { value: 'auth' } });
    fireEvent.change(methodSelect(), { target: { value: 'POST' } });
    await waitFor(() => expect(countText()).toBe('结果 2/4'));
    expect(setItemSpy).not.toHaveBeenCalled();

    vi.mocked(desktopClient.workspaceOpen).mockResolvedValueOnce(workspace);
    fireEvent.click(screen.getByRole('button', { name: '刷新工作区' }));
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(2));
    expect(searchInput().value).toBe('auth');
    expect(methodSelect().value).toBe('POST');
    expect(countText()).toBe('结果 2/4');

    const switched: WorkspaceOpenResponse = {
      workspaceId: 'ws-search-2',
      workspaceName: 'Second Workspace',
      formatVersion: 1,
      collections: [
        {
          id: 'col-other',
          name: 'Other',
          revision: null,
          requestIds: ['req-other'],
          nodes: [{ kind: 'request', requestId: 'req-other' }],
        },
      ],
      requests: [
        {
          id: 'req-other',
          name: 'Other Request',
          method: 'GET',
          url: 'https://api.test/other',
          revision: 'rev-other',
        },
      ],
    };
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValueOnce(switched);
    fireEvent.click(screen.getByRole('button', { name: '刷新工作区' }));
    await waitFor(() => expect(searchInput().value).toBe(''));
    expect(methodSelect().value).toBe('all');
    expect(screen.queryByRole('list', { name: '搜索结果' })).toBeNull();
    await waitFor(() => expect(screen.getByRole('tree', { name: '集合' })).toBeTruthy());
    expect(setItemSpy).not.toHaveBeenCalled();
  });

  it('renders localized controls, result accessibility names, and structure inside the sidebar', async () => {
    await renderReadyApp();
    const searchRegion = screen.getByRole('search', { name: '集合搜索与过滤' });
    expect(searchRegion.parentElement?.classList.contains('collections-section')).toBe(true);
    expect(searchRegion.nextElementSibling?.classList.contains('tree-list')).toBe(true);
    expect(screen.queryByRole('list', { name: '搜索结果' })).toBeNull();

    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect(screen.getByRole('search', { name: 'Collection search and filter' })).toBeTruthy();
    const input = screen.getByRole('searchbox', { name: 'Search requests' }) as HTMLInputElement;
    const select = screen.getByRole('combobox', {
      name: 'Method filter',
    }) as HTMLSelectElement;
    expect(Array.from(select.options).map((option) => option.textContent)).toEqual([
      'All methods',
      'GET',
      'POST',
      'PUT',
      'PATCH',
      'DELETE',
      'HEAD',
      'OPTIONS',
    ]);
    fireEvent.change(input, { target: { value: 'users' } });
    await waitFor(() => expect(screen.getByRole('button', { name: 'Clear filters' })).toBeTruthy());
    expect(document.querySelector('.collection-search-count')?.textContent).toBe('Results 1/4');
    const list = screen.getByRole('list', { name: 'Search results' });
    expect(list.parentElement?.classList.contains('tree-list')).toBe(true);
    expect(
      within(list).getByRole('button', { name: 'GET 用户 列表 · Users / Admin Tools' }),
    ).toBeTruthy();
    fireEvent.change(input, { target: { value: 'no-such-request' } });
    await waitFor(() => expect(screen.getByText('No matching requests')).toBeTruthy());
    expect(screen.getByText('Try a different search text or method filter.')).toBeTruthy();
  });
});
