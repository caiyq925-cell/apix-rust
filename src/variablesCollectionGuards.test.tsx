import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import type {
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

function panel(): HTMLElement {
  const element = document.getElementById('variables-panel');
  if (!(element instanceof HTMLElement)) throw new Error('variables panel missing');
  return element;
}
function toast(key: string): HTMLElement | null {
  const element = document.querySelector(`.toast[data-toast-key="${key}"]`);
  return element instanceof HTMLElement ? element : null;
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

const emptyTreeWorkspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-empty',
  workspaceName: 'Local Workspace',
  formatVersion: 1,
  collections: [
    {
      id: 'col-a',
      name: 'Alpha',
      revision: 'rev-col-a',
      nodes: [],
      requestIds: [],
    },
    {
      id: 'col-b',
      name: 'Work',
      revision: 'rev-col-b',
      nodes: [{ kind: 'folder', id: 'folder-b', name: 'Folder B', children: [] }],
      requestIds: [],
    },
  ],
  requests: [],
};

const sameCollectionWorkspace: WorkspaceOpenResponse = {
  ...workspace,
  collections: [
    {
      id: 'col-a',
      name: 'Alpha',
      revision: 'rev-col-a',
      nodes: [
        { kind: 'request', requestId: 'req-a' },
        { kind: 'request', requestId: 'req-b' },
      ],
      requestIds: ['req-a', 'req-b'],
    },
    {
      id: 'col-b',
      name: 'Work',
      revision: 'rev-col-b',
      nodes: [],
      requestIds: [],
    },
  ],
};

async function renderEmptyCollections() {
  vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(emptyTreeWorkspace);
  render(<App />);
  await waitFor(() =>
    expect(document.querySelector('[data-tree-key="collection:col-a"]')).not.toBeNull(),
  );
}

function treeNode(key: string): HTMLElement {
  const element = document.querySelector<HTMLElement>(`[data-tree-key="${key}"]`);
  if (element === null) throw new Error(`tree node missing: ${key}`);
  return element;
}

function openTreeNodeMenu(key: string) {
  const node = treeNode(key);
  const trigger = node.querySelector<HTMLButtonElement>('.tree-row .tree-more');
  if (trigger === null) throw new Error(`tree menu trigger missing: ${key}`);
  fireEvent.click(trigger);
}

function confirmToastButton(key: string, label: string) {
  const card = toast(key);
  if (card === null) throw new Error(`toast missing: ${key}`);
  return within(card).getByRole('button', { name: label });
}

async function openNewFolderDialog(collectionKey: string) {
  openTreeNodeMenu(collectionKey);
  fireEvent.click(screen.getByRole('menuitem', { name: '新建文件夹' }));
  await waitFor(() => expect(document.querySelector('.tree-dialog')).not.toBeNull());
}

async function openMoveDialog(folderKey: string) {
  openTreeNodeMenu(folderKey);
  fireEvent.click(screen.getByRole('menuitem', { name: '移入…' }));
  await waitFor(() => expect(document.querySelector('.tree-dialog')).not.toBeNull());
}

async function openDeleteRequestConfirm(requestKey: string) {
  openTreeNodeMenu(requestKey);
  fireEvent.click(screen.getByRole('menuitem', { name: '删除' }));
  await waitFor(() => expect(toast('tree-confirm')).not.toBeNull());
}

describe('V0.1-008-R2 tree and delete collection guards', () => {
  beforeEach(() => {
    window.localStorage.clear();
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

  it('confirms on B collection label click and Enter when no request is active', async () => {
    await renderEmptyCollections();
    await openCollectionScope();
    await editFirstValue('a-edited');

    fireEvent.click(screen.getByRole('button', { name: 'Work' }));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    expect(desktopClient.collectionVariablesLoad).not.toHaveBeenCalledWith({
      collectionId: 'col-b',
    });
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a-edited');
    fireEvent.click(confirmToastButton('variables-confirm', '保留草稿'));
    await waitFor(() => expect(toast('variables-confirm')).toBeNull());
    expect(desktopClient.collectionVariablesLoad).not.toHaveBeenCalledWith({
      collectionId: 'col-b',
    });
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a-edited');

    const treeItem = treeNode('collection:col-b');
    fireEvent.focus(treeItem);
    fireEvent.keyDown(treeItem, { key: 'Enter', bubbles: true });
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    expect(desktopClient.collectionVariablesLoad).not.toHaveBeenCalledWith({
      collectionId: 'col-b',
    });
    fireEvent.click(confirmToastButton('variables-confirm', '放弃修改'));
    await waitFor(() =>
      expect(desktopClient.collectionVariablesLoad).toHaveBeenCalledWith({
        collectionId: 'col-b',
      }),
    );
    await waitFor(() =>
      expect((within(panel()).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('b_key'),
    );
  });

  it('does not confirm when the active collection does not actually change', async () => {
    await renderLoaded();
    await openCollectionScope();
    await editFirstValue('a-edited');

    fireEvent.click(screen.getByRole('button', { name: 'Alpha' }));
    await act(async () => {
      await Promise.resolve();
    });
    expect(toast('variables-confirm')).toBeNull();
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a-edited');

    fireEvent.click(screen.getByRole('button', { name: 'Work' }));
    await act(async () => {
      await Promise.resolve();
    });
    expect(toast('variables-confirm')).toBeNull();
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a-edited');
    expect(desktopClient.collectionVariablesLoad).not.toHaveBeenCalledWith({
      collectionId: 'col-b',
    });
  });

  it('confirms before creating a folder in B and keeps the draft on cancel', async () => {
    const afterFolder: WorkspaceOpenResponse = {
      ...emptyTreeWorkspace,
      collections: [
        emptyTreeWorkspace.collections[0],
        {
          ...emptyTreeWorkspace.collections[1],
          nodes: [
            { kind: 'folder', id: 'folder-b', name: 'Folder B', children: [] },
            { kind: 'folder', id: 'folder-new', name: 'New Folder', children: [] },
          ],
        },
      ],
    };
    vi.mocked(desktopClient.folderCreate).mockResolvedValue(afterFolder);
    await renderEmptyCollections();
    await openCollectionScope();
    await editFirstValue('a-edited');

    await openNewFolderDialog('collection:col-b');
    fireEvent.change(screen.getByLabelText('名称'), { target: { value: 'New Folder' } });
    fireEvent.click(screen.getByRole('button', { name: '创建' }));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    expect(desktopClient.folderCreate).not.toHaveBeenCalled();
    fireEvent.click(confirmToastButton('variables-confirm', '保留草稿'));
    await waitFor(() => expect(toast('variables-confirm')).toBeNull());
    expect(desktopClient.folderCreate).not.toHaveBeenCalled();
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a-edited');

    fireEvent.click(screen.getByRole('button', { name: '创建' }));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    expect(desktopClient.folderCreate).not.toHaveBeenCalled();
    fireEvent.click(confirmToastButton('variables-confirm', '放弃修改'));
    await waitFor(() => expect(desktopClient.folderCreate).toHaveBeenCalledTimes(1));
    await waitFor(() =>
      expect(desktopClient.collectionVariablesLoad).toHaveBeenCalledWith({
        collectionId: 'col-b',
      }),
    );
    await waitFor(() =>
      expect((within(panel()).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('b_key'),
    );
  });

  it('confirms before tree move into B and keeps the draft on cancel', async () => {
    vi.mocked(desktopClient.treeMove).mockResolvedValue(emptyTreeWorkspace);
    await renderEmptyCollections();
    await openCollectionScope();
    await editFirstValue('a-edited');

    await openMoveDialog('folder:folder-b');
    fireEvent.click(screen.getByRole('button', { name: '移动' }));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    expect(desktopClient.treeMove).not.toHaveBeenCalled();
    fireEvent.click(confirmToastButton('variables-confirm', '保留草稿'));
    await waitFor(() => expect(toast('variables-confirm')).toBeNull());
    expect(desktopClient.treeMove).not.toHaveBeenCalled();
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a-edited');

    fireEvent.click(screen.getByRole('button', { name: '移动' }));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    fireEvent.click(confirmToastButton('variables-confirm', '放弃修改'));
    await waitFor(() => expect(desktopClient.treeMove).toHaveBeenCalledTimes(1));
    await waitFor(() =>
      expect(desktopClient.collectionVariablesLoad).toHaveBeenCalledWith({
        collectionId: 'col-b',
      }),
    );
  });

  it('confirms before creating a collection and keeps the draft on cancel', async () => {
    const afterCreate: WorkspaceOpenResponse = {
      ...emptyTreeWorkspace,
      collections: [
        ...emptyTreeWorkspace.collections,
        {
          id: 'col-new',
          name: 'Gamma',
          revision: 'rev-col-new',
          nodes: [],
          requestIds: [],
        },
      ],
    };
    vi.mocked(desktopClient.collectionCreate).mockResolvedValue(afterCreate);
    await renderEmptyCollections();
    await openCollectionScope();
    await editFirstValue('a-edited');

    fireEvent.click(screen.getByRole('button', { name: '新建集合' }));
    await waitFor(() => expect(document.querySelector('.tree-dialog')).not.toBeNull());
    fireEvent.change(screen.getByLabelText('名称'), { target: { value: 'Gamma' } });
    fireEvent.click(screen.getByRole('button', { name: '创建' }));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    expect(desktopClient.collectionCreate).not.toHaveBeenCalled();
    fireEvent.click(confirmToastButton('variables-confirm', '保留草稿'));
    await waitFor(() => expect(toast('variables-confirm')).toBeNull());
    expect(desktopClient.collectionCreate).not.toHaveBeenCalled();
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a-edited');

    fireEvent.click(screen.getByRole('button', { name: '创建' }));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    fireEvent.click(confirmToastButton('variables-confirm', '放弃修改'));
    await waitFor(() => expect(desktopClient.collectionCreate).toHaveBeenCalledTimes(1));
    await waitFor(() =>
      expect(desktopClient.collectionVariablesLoad).toHaveBeenCalledWith({
        collectionId: 'col-new',
      }),
    );
  });

  it('confirms before deleting the active empty collection and keeps it on cancel', async () => {
    const afterDelete: WorkspaceOpenResponse = {
      ...emptyTreeWorkspace,
      collections: [emptyTreeWorkspace.collections[1]],
    };
    vi.mocked(desktopClient.collectionDelete).mockResolvedValue(afterDelete);
    await renderEmptyCollections();
    await openCollectionScope();
    await editFirstValue('a-edited');

    openTreeNodeMenu('collection:col-a');
    fireEvent.click(screen.getByRole('menuitem', { name: '删除' }));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    expect(desktopClient.collectionDelete).not.toHaveBeenCalled();
    fireEvent.click(confirmToastButton('variables-confirm', '保留草稿'));
    await waitFor(() => expect(toast('variables-confirm')).toBeNull());
    expect(desktopClient.collectionDelete).not.toHaveBeenCalled();
    expect(treeNode('collection:col-a')).toBeTruthy();
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a-edited');
    expect(desktopClient.collectionVariablesLoad).not.toHaveBeenCalledWith({
      collectionId: 'col-b',
    });

    openTreeNodeMenu('collection:col-a');
    fireEvent.click(screen.getByRole('menuitem', { name: '删除' }));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    fireEvent.click(confirmToastButton('variables-confirm', '放弃修改'));
    await waitFor(() =>
      expect(desktopClient.collectionDelete).toHaveBeenCalledWith({ collectionId: 'col-a' }),
    );
    await waitFor(() =>
      expect(desktopClient.collectionVariablesLoad).toHaveBeenCalledWith({
        collectionId: 'col-b',
      }),
    );
    await waitFor(() =>
      expect((within(panel()).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('b_key'),
    );
  });

  it('confirms before deleting req-a when fallback req-b is in another collection', async () => {
    const afterDelete: WorkspaceOpenResponse = {
      ...workspace,
      collections: [
        { ...workspace.collections[0], nodes: [], requestIds: [] },
        workspace.collections[1],
      ],
      requests: workspace.requests.filter((request) => request.id === 'req-b'),
    };
    vi.mocked(desktopClient.requestDelete).mockResolvedValue(afterDelete);
    await renderLoaded();
    await openCollectionScope();
    await editFirstValue('a-edited');

    await openDeleteRequestConfirm('request:req-a');
    fireEvent.click(confirmToastButton('tree-confirm', '确认删除请求'));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    expect(desktopClient.requestDelete).not.toHaveBeenCalled();
    fireEvent.click(confirmToastButton('variables-confirm', '保留草稿'));
    await waitFor(() => expect(toast('variables-confirm')).toBeNull());
    expect(desktopClient.requestDelete).not.toHaveBeenCalled();
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(defA.url);
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a-edited');

    await openDeleteRequestConfirm('request:req-a');
    fireEvent.click(confirmToastButton('tree-confirm', '确认删除请求'));
    await waitFor(() => expect(toast('variables-confirm')).not.toBeNull());
    expect(desktopClient.requestDelete).not.toHaveBeenCalled();
    fireEvent.click(confirmToastButton('variables-confirm', '放弃修改'));
    await waitFor(() =>
      expect(desktopClient.requestDelete).toHaveBeenCalledWith({ requestId: 'req-a' }),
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
  });

  it('does not add a variables confirm when request delete falls back within the same collection', async () => {
    const afterDelete: WorkspaceOpenResponse = {
      ...sameCollectionWorkspace,
      collections: [
        {
          ...sameCollectionWorkspace.collections[0],
          nodes: [{ kind: 'request', requestId: 'req-b' }],
          requestIds: ['req-b'],
        },
        sameCollectionWorkspace.collections[1],
      ],
      requests: sameCollectionWorkspace.requests.filter((request) => request.id === 'req-b'),
    };
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(sameCollectionWorkspace);
    vi.mocked(desktopClient.requestDelete).mockResolvedValue(afterDelete);
    await renderLoaded();
    await openCollectionScope();
    await editFirstValue('a-edited');

    await openDeleteRequestConfirm('request:req-a');
    fireEvent.click(confirmToastButton('tree-confirm', '确认删除请求'));
    await waitFor(() =>
      expect(desktopClient.requestDelete).toHaveBeenCalledWith({ requestId: 'req-a' }),
    );
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(defB.url),
    );
    expect(toast('variables-confirm')).toBeNull();
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a-edited');
  });
});
