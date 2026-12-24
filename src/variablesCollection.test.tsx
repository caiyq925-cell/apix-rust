import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import type {
  ApiError,
  EnvironmentListResponse,
  PlainVariableScope,
  RequestDefinition,
  WorkspaceOpenResponse,
} from './contract/generated';

vi.setConfig({ testTimeout: 20000 });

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
    globalsLoad: vi.fn(),
    globalsUpdate: vi.fn(),
    collectionVariablesLoad: vi.fn(),
    collectionVariablesUpdate: vi.fn(),
  },
  createEventChannel: vi.fn(),
}));

const timestamp = '2026-12-21T00:00:00Z';
const healthOk = { status: 'ready' as const, contractVersion: '2', timestamp };
const emptyEnvironments: EnvironmentListResponse = {
  environments: [],
  activeEnvironmentId: null,
};
const globalsEmpty: PlainVariableScope = { variables: [], revision: null };

const defA: RequestDefinition = {
  formatVersion: 1,
  id: 'req-a',
  revision: 'rev-a',
  name: 'A Request',
  method: 'GET',
  url: 'http://127.0.0.1:8787/a',
  query: [],
  headers: [],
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
const defB: RequestDefinition = {
  ...defA,
  id: 'req-b',
  name: 'B Request',
  url: 'http://127.0.0.1:8787/b',
};
const workspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-1',
  workspaceName: 'Local Workspace',
  formatVersion: 1,
  collections: [
    {
      id: 'col-a',
      name: 'Alpha',
      revision: 'rev-col-a',
      nodes: [{ kind: 'request', requestId: 'req-a' }],
      requestIds: ['req-a'],
    },
    {
      id: 'col-b',
      name: 'Work',
      revision: 'rev-col-b',
      nodes: [{ kind: 'request', requestId: 'req-b' }],
      requestIds: ['req-b'],
    },
  ],
  requests: [
    { id: 'req-a', name: 'A Request', method: 'GET', url: defA.url, revision: 'rev-a' },
    { id: 'req-b', name: 'B Request', method: 'GET', url: defB.url, revision: 'rev-b' },
  ],
};

const scopeA: PlainVariableScope = {
  variables: [{ key: 'a_key', value: 'a-value', enabled: true }],
  revision: 'rev-vars-a1',
};
const scopeB: PlainVariableScope = {
  variables: [{ key: 'b_key', value: 'b-value', enabled: true }],
  revision: 'rev-vars-b1',
};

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

function panel(): HTMLElement {
  const element = document.getElementById('variables-panel');
  if (!(element instanceof HTMLElement)) throw new Error('variables panel missing');
  return element;
}
function toast(key: string): HTMLElement | null {
  const element = document.querySelector(`.toast[data-toast-key="${key}"]`);
  return element instanceof HTMLElement ? element : null;
}
function apiError(code: string, message = 'error'): ApiError {
  return { code, message, retryable: false, fieldErrors: [], details: null };
}

async function renderLoaded() {
  render(<App />);
  await waitFor(() =>
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(defA.url),
  );
}
async function openCollectionScope() {
  fireEvent.click(screen.getByRole('button', { name: '变量' }));
  await waitFor(() => expect(panel()).toBeTruthy());
  fireEvent.click(within(panel()).getByRole('tab', { name: '集合' }));
  await waitFor(() =>
    expect((within(panel()).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('a_key'),
  );
}
async function editFirstValue(value: string) {
  fireEvent.change(within(panel()).getByLabelText('变量值 1'), { target: { value } });
  await waitFor(() => expect(within(panel()).getByText('变量未保存')).toBeTruthy());
}

describe('V0.1-008-R1 collection variables cross-collection guards', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(desktopClient.healthCheck).mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(workspace);
    vi.mocked(desktopClient.requestLoad).mockImplementation(async ({ requestId }) =>
      requestId === 'req-b' ? defB : defA,
    );
    vi.mocked(desktopClient.requestSave).mockImplementation(async (params) => ({
      ...defA,
      id: params.draft.id ?? 'req-a',
      revision: 'rev-saved',
      url: params.draft.url,
      variables: params.draft.variables,
    }));
    vi.mocked(desktopClient.requestExecute).mockResolvedValue({ executionId: 'exec-1' });
    vi.mocked(desktopClient.requestCancel).mockResolvedValue({
      executionId: 'exec-1',
      outcome: 'requested',
    });
    vi.mocked(desktopClient.historyList).mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.executionReadBody).mockReset();
    vi.mocked(desktopClient.environmentList).mockResolvedValue(emptyEnvironments);
    vi.mocked(desktopClient.authList).mockResolvedValue({ authConfigs: [] });
    vi.mocked(desktopClient.exampleList).mockResolvedValue({
      requestId: 'req-a',
      examples: [],
    });
    vi.mocked(desktopClient.exampleDelete).mockResolvedValue({
      requestId: 'req-a',
      examples: [],
    });
    vi.mocked(desktopClient.globalsLoad).mockResolvedValue(globalsEmpty);
    vi.mocked(desktopClient.globalsUpdate).mockImplementation(async ({ variables }) => ({
      variables,
      revision: 'rev-g2',
    }));
    vi.mocked(desktopClient.collectionVariablesLoad).mockImplementation(async ({ collectionId }) =>
      collectionId === 'col-b' ? scopeB : scopeA,
    );
    vi.mocked(desktopClient.collectionVariablesUpdate).mockImplementation(
      async ({ collectionId, variables }) => ({
        variables,
        revision: collectionId === 'col-b' ? 'rev-vars-b2' : 'rev-vars-a2',
      }),
    );
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: {},
    });
  });

  afterEach(() => {
    cleanup();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('confirms before navigating to another collection and keeps or discards the A draft', async () => {
    await renderLoaded();
    await openCollectionScope();
    await editFirstValue('a-edited');

    fireEvent.click(screen.getByText('B Request'));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    expect(desktopClient.requestLoad).not.toHaveBeenCalledWith({ requestId: 'req-b' });
    expect(desktopClient.collectionVariablesLoad).not.toHaveBeenCalledWith({
      collectionId: 'col-b',
    });
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(defA.url);
    const confirmToast = toast('variables-confirm') as HTMLElement;
    expect(within(confirmToast).getByRole('button', { name: '保留草稿' })).toBeTruthy();
    expect(within(confirmToast).getByRole('button', { name: '放弃修改' })).toBeTruthy();

    fireEvent.click(within(confirmToast).getByRole('button', { name: '保留草稿' }));
    await waitFor(() => expect(toast('variables-confirm')).toBeNull());
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(defA.url);
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a-edited');
    expect(within(panel()).getByText('变量未保存')).toBeTruthy();

    // Keyboard Enter follows the same guard.
    const treeItem = document.querySelector<HTMLElement>('[data-tree-key="request:req-b"]');
    expect(treeItem).not.toBeNull();
    fireEvent.focus(treeItem as HTMLElement);
    fireEvent.keyDown(treeItem as HTMLElement, { key: 'Enter', bubbles: true });
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    expect(desktopClient.requestLoad).not.toHaveBeenCalledWith({ requestId: 'req-b' });

    fireEvent.click(
      within(toast('variables-confirm') as HTMLElement).getByRole('button', {
        name: '放弃修改',
      }),
    );
    await waitFor(() =>
      expect(desktopClient.requestLoad).toHaveBeenCalledWith({ requestId: 'req-b' }),
    );
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(defB.url),
    );
    await waitFor(() =>
      expect(desktopClient.collectionVariablesLoad).toHaveBeenCalledWith({
        collectionId: 'col-b',
      }),
    );
    await waitFor(() =>
      expect((within(panel()).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('b_key'),
    );
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('b-value');
    expect(within(panel()).getByText('变量已保存')).toBeTruthy();
    expect(within(panel()).getByText(/Work/)).toBeTruthy();
  });

  it('discards an in-flight A save response after switching to B', async () => {
    const pendingSave = deferred<PlainVariableScope>();
    vi.mocked(desktopClient.collectionVariablesUpdate).mockReturnValueOnce(pendingSave.promise);
    await renderLoaded();
    await openCollectionScope();
    await editFirstValue('a-edited');
    fireEvent.click(within(panel()).getByRole('button', { name: '保存变量' }));
    await waitFor(() => expect(desktopClient.collectionVariablesUpdate).toHaveBeenCalledTimes(1));
    expect(desktopClient.collectionVariablesUpdate).toHaveBeenCalledWith({
      collectionId: 'col-a',
      variables: [{ key: 'a_key', value: 'a-edited', enabled: true }],
      baseRevision: 'rev-vars-a1',
    });

    fireEvent.click(screen.getByText('B Request'));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    fireEvent.click(
      within(toast('variables-confirm') as HTMLElement).getByRole('button', {
        name: '放弃修改',
      }),
    );
    await waitFor(() =>
      expect((within(panel()).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('b_key'),
    );

    await act(async () => {
      pendingSave.resolve({
        variables: [{ key: 'a_key', value: 'a-saved-remote', enabled: true }],
        revision: 'rev-vars-a2',
      });
      await Promise.resolve();
    });
    await waitFor(() => expect(toast('variables')?.textContent ?? '').not.toContain('变量已保存'));
    expect((within(panel()).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('b_key');
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('b-value');

    // B saves with B's own revision, never A's in-flight revision.
    fireEvent.change(within(panel()).getByLabelText('变量值 1'), {
      target: { value: 'b-edited' },
    });
    fireEvent.click(within(panel()).getByRole('button', { name: '保存变量' }));
    await waitFor(() =>
      expect(desktopClient.collectionVariablesUpdate).toHaveBeenLastCalledWith({
        collectionId: 'col-b',
        variables: [{ key: 'b_key', value: 'b-edited', enabled: true }],
        baseRevision: 'rev-vars-b1',
      }),
    );
  });

  it('shows B empty state instead of A rows when loading B fails', async () => {
    vi.mocked(desktopClient.collectionVariablesLoad).mockImplementation(
      async ({ collectionId }) => {
        if (collectionId === 'col-b') throw apiError('STORAGE_ERROR', 'collection vars broken');
        return scopeA;
      },
    );
    await renderLoaded();
    await openCollectionScope();
    expect((within(panel()).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('a_key');

    fireEvent.click(screen.getByText('B Request'));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(defB.url),
    );
    await waitFor(() => expect(toast('variables')?.textContent).toContain('变量加载失败'));
    await waitFor(() => expect(within(panel()).getByText(/Work/)).toBeTruthy());
    expect(within(panel()).queryByDisplayValue('a_key')).toBeNull();
    expect(
      (within(panel()).queryByLabelText('变量名 1') as HTMLInputElement | null)?.value,
    ).not.toBe('a_key');
    expect(within(panel()).queryByText('a_key')).toBeNull();
  });

  it('guards workspace refresh while a collection draft is dirty', async () => {
    await renderLoaded();
    await openCollectionScope();
    await editFirstValue('a-edited');
    vi.mocked(desktopClient.workspaceOpen).mockClear();
    fireEvent.click(screen.getByRole('button', { name: '刷新工作区' }));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    expect(desktopClient.workspaceOpen).not.toHaveBeenCalled();
    fireEvent.click(
      within(toast('variables-confirm') as HTMLElement).getByRole('button', {
        name: '保留草稿',
      }),
    );
    await waitFor(() => expect(toast('variables-confirm')).toBeNull());
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a-edited');
    expect(desktopClient.workspaceOpen).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole('button', { name: '刷新工作区' }));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    fireEvent.click(
      within(toast('variables-confirm') as HTMLElement).getByRole('button', {
        name: '放弃修改',
      }),
    );
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(1));
    await waitFor(() =>
      expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe(
        'a-value',
      ),
    );
  });

  it('drops an in-flight save when the panel closes and reopens', async () => {
    const pendingSave = deferred<PlainVariableScope>();
    vi.mocked(desktopClient.collectionVariablesUpdate).mockReturnValueOnce(pendingSave.promise);
    await renderLoaded();
    await openCollectionScope();
    await editFirstValue('a-edited');
    fireEvent.click(within(panel()).getByRole('button', { name: '保存变量' }));
    await waitFor(() => expect(desktopClient.collectionVariablesUpdate).toHaveBeenCalledTimes(1));

    fireEvent.click(within(panel()).getByRole('button', { name: '关闭变量面板' }));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    fireEvent.click(
      within(toast('variables-confirm') as HTMLElement).getByRole('button', {
        name: '放弃修改',
      }),
    );
    await waitFor(() => expect(document.getElementById('variables-panel')).toBeNull());

    vi.mocked(desktopClient.collectionVariablesLoad).mockResolvedValueOnce({
      variables: [{ key: 'a_key', value: 'reloaded-server', enabled: true }],
      revision: 'rev-vars-reloaded',
    });
    fireEvent.click(screen.getByRole('button', { name: '变量' }));
    await waitFor(() => expect(panel()).toBeTruthy());
    fireEvent.click(within(panel()).getByRole('tab', { name: '集合' }));
    await waitFor(() =>
      expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe(
        'reloaded-server',
      ),
    );

    await act(async () => {
      pendingSave.resolve({
        variables: [{ key: 'a_key', value: 'stale-remote', enabled: true }],
        revision: 'rev-vars-stale',
      });
      await Promise.resolve();
    });
    await waitFor(() =>
      expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe(
        'reloaded-server',
      ),
    );
    expect(within(panel()).getByText('变量已保存')).toBeTruthy();
  });
});
