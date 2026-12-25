import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import { resetResponseMapEditorSessionsForTests } from './features/collections/responseMapEditorSessions';
import { resetResponseMapWorkspaceBusForTests } from './features/collections/responseMapWorkspaceBus';
import {
  type AuthConfig,
  type AuthListResponse,
  type EndpointDto,
  type EndpointFolderDto,
  type EndpointFolderUpdateParams,
  type EndpointLoadResponse,
  type EndpointTreeNodeSummary,
  type EndpointTreeSummary,
  type EndpointUpdateParams,
  type EnvironmentListResponse,
  IPC_CONTRACT_VERSION,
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
    endpointList: vi.fn(),
    endpointLoad: vi.fn(),
    endpointCreate: vi.fn(),
    endpointUpdate: vi.fn(),
    endpointDelete: vi.fn(),
    endpointFolderCreate: vi.fn(),
    endpointFolderUpdate: vi.fn(),
    endpointFolderDelete: vi.fn(),
    endpointFolderLoad: vi.fn(),
    datamodelList: vi.fn(),
    datamodelLoad: vi.fn(),
    responseMapLoad: vi.fn(),
  },
  createEventChannel: vi.fn(),
}));

const healthOk = {
  status: 'ready' as const,
  contractVersion: IPC_CONTRACT_VERSION,
  timestamp: '2026-12-25T00:00:00Z',
};

const COL = 'col-0123456789abcdef0123456789abcdef';
const REQ = 'req-0123456789abcdef0123456789abcdef';
const AUTH_ID = 'auth-0123456789abcdef0123456789abcdef';
const FOLDER_USERS = 'fld-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
const FOLDER_ADMIN = 'fld-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb';
const FOLDER_EMPTY = 'fld-cccccccccccccccccccccccccccccccc';
const EP_GET = 'ep-11111111111111111111111111111111';
const EP_ADMIN = 'ep-22222222222222222222222222222222';

const networkSettings = {
  followRedirects: true,
  maxRedirects: 5,
  preserveMethodOnRedirect: false,
  preserveAuthorizationOnCrossHost: false,
  removeRefererOnRedirect: true,
  retry: {
    maxAttempts: 1,
    backoffMs: '500',
    maxBackoffMs: '30000',
    jitter: true,
    totalDeadlineMs: null,
    allowNonIdempotent: false,
  },
  tls: { insecureSkipVerify: false },
  proxy: { mode: 'none' as const, url: null, noProxy: [] },
  cookieJar: { enabled: true, domainsAllowlist: [] },
};

const authConfig: AuthConfig = {
  id: AUTH_ID,
  name: 'Bearer Auth',
  type: 'bearer',
  revision: 'rev-0123456789abcdef0123456789abcdef',
  tokenSecretRef: null,
  username: null,
  passwordSecretRef: null,
  apiKeyName: null,
  apiKeyLocation: null,
  apiKeyValueSecretRef: null,
  secretConfigured: false,
};

const baseAuthList: AuthListResponse = { authConfigs: [authConfig] };

const baseEnvironmentList: EnvironmentListResponse = {
  environments: [{ id: 'env-default', name: 'Default', revision: 'env-rev-1', variables: [] }],
  activeEnvironmentId: 'env-default',
};

const baseDefinition: RequestDefinition = {
  formatVersion: 1,
  id: REQ,
  revision: 'rev-1',
  method: 'GET',
  url: 'http://127.0.0.1:8787/ok',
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

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function endpointOf(
  id: string,
  name: string,
  method: string,
  path: string,
  urlPath: string,
): EndpointDto {
  return {
    id,
    revision: 'rev-11111111111111111111111111111111',
    name,
    protocol: 'http',
    path,
    params: [],
    tags: [],
    metadata: {},
    operation: {
      protocol: 'http',
      auth: { mode: 'inherit' },
      variables: [],
      scripts: {},
      execution: { timeoutMs: '30000' },
      extension: {
        method,
        url: `http://example.test${urlPath}`,
        query: [],
        headers: [],
        bodyKind: 'none',
        body: '',
        formFields: [],
        pathParams: [],
        multipartFields: [],
        graphqlVariables: '',
      },
    },
  };
}

function baseFolderUsers(): EndpointFolderDto {
  return {
    id: FOLDER_USERS,
    name: 'Users',
    authMode: 'config',
    authRef: AUTH_ID,
    variables: { mode: 'set', value: [{ key: 'region', value: 'eu', enabled: true }] },
    scripts: {
      mode: 'set',
      value: {
        preRequest: { mode: 'set', value: 'folder-pre' },
        postResponse: { mode: 'inherit' },
      },
    },
    network: { mode: 'set', value: { followRedirects: false } },
    timeoutMs: { mode: 'set', value: '4000' },
    children: [
      { kind: 'endpoint', endpointId: EP_GET },
      {
        kind: 'folder',
        id: FOLDER_ADMIN,
        name: 'Admin',
        authMode: 'inherit',
        variables: { mode: 'inherit' },
        scripts: { mode: 'inherit' },
        network: { mode: 'inherit' },
        timeoutMs: { mode: 'inherit' },
        children: [{ kind: 'endpoint', endpointId: EP_ADMIN }],
      },
    ],
  };
}

function emptyFolder(): EndpointFolderDto {
  return {
    id: FOLDER_EMPTY,
    name: 'Empty',
    authMode: 'inherit',
    variables: { mode: 'inherit' },
    scripts: { mode: 'inherit' },
    network: { mode: 'inherit' },
    timeoutMs: { mode: 'inherit' },
    children: [],
  };
}

let workspaceState: WorkspaceOpenResponse;
let endpointsState: Record<string, EndpointDto>;
let foldersState: Record<string, EndpointFolderDto>;
let treeRevisionCounter: number;
let endpointRevisionCounter: number;
let createdCounter: number;

function nextTreeRev(): string {
  treeRevisionCounter += 1;
  return `rev-${treeRevisionCounter.toString(16).padStart(32, '0')}`;
}

function nextEndpointRev(): string {
  endpointRevisionCounter += 1;
  return `rev-${endpointRevisionCounter.toString(16).padStart(32, '0')}`;
}

function currentTree(): EndpointTreeSummary {
  const tree = workspaceState.endpointTrees?.[0];
  if (tree === undefined) throw new Error('missing endpoint tree');
  return tree;
}

function setTree(tree: EndpointTreeSummary) {
  workspaceState = { ...workspaceState, endpointTrees: [tree] };
}

function walkNodes(
  nodes: EndpointTreeNodeSummary[],
  visit: (
    node: EndpointTreeNodeSummary,
    siblings: EndpointTreeNodeSummary[],
    index: number,
  ) => boolean,
): boolean {
  for (let index = 0; index < nodes.length; index += 1) {
    const node = nodes[index];
    if (visit(node, nodes, index)) return true;
    if (node.kind === 'folder' && walkNodes(node.children, visit)) return true;
  }
  return false;
}

function removeEndpointNode(nodes: EndpointTreeNodeSummary[], endpointId: string): boolean {
  return walkNodes(nodes, (node, siblings, index) => {
    if (node.kind === 'endpoint' && node.endpointId === endpointId) {
      siblings.splice(index, 1);
      return true;
    }
    return false;
  });
}

function removeFolderNode(nodes: EndpointTreeNodeSummary[], folderId: string): boolean {
  return walkNodes(nodes, (node, siblings, index) => {
    if (node.kind === 'folder' && node.id === folderId) {
      siblings.splice(index, 1);
      return true;
    }
    return false;
  });
}

function findFolderNode(
  nodes: EndpointTreeNodeSummary[],
  folderId: string,
): Extract<EndpointTreeNodeSummary, { kind: 'folder' }> | null {
  let found: Extract<EndpointTreeNodeSummary, { kind: 'folder' }> | null = null;
  walkNodes(nodes, (node) => {
    if (node.kind === 'folder' && node.id === folderId) {
      found = node;
      return true;
    }
    return false;
  });
  return found;
}

function addNode(
  nodes: EndpointTreeNodeSummary[],
  parentFolderId: string | null,
  node: EndpointTreeNodeSummary,
): boolean {
  if (parentFolderId === null) {
    nodes.push(node);
    return true;
  }
  const folder = findFolderNode(nodes, parentFolderId);
  if (folder === null) return false;
  folder.children.push(node);
  return true;
}

function updateEndpointNode(nodes: EndpointTreeNodeSummary[], saved: EndpointDto): void {
  walkNodes(nodes, (candidate) => {
    if (candidate.kind === 'endpoint' && candidate.endpointId === saved.id) {
      candidate.name = saved.name;
      candidate.method = saved.operation.extension.method.toUpperCase();
      candidate.path = saved.path;
      return true;
    }
    return false;
  });
}

function effectiveFor(endpointId: string): EndpointLoadResponse['effective'] {
  if (endpointId === EP_GET) {
    return {
      auth: { authId: AUTH_ID, source: 'folder' },
      variables: [{ key: 'region', value: 'eu', enabled: true }],
      scripts: { preRequest: 'folder-pre' },
      execution: { timeoutMs: '4000', network: { followRedirects: false } },
      networkSettings,
    };
  }
  return {
    auth: { source: 'none' },
    variables: [],
    scripts: {},
    execution: { timeoutMs: '30000' },
    networkSettings,
  };
}

function resetHarness() {
  treeRevisionCounter = 1;
  endpointRevisionCounter = 2;
  createdCounter = 0;
  endpointsState = {
    [EP_GET]: endpointOf(EP_GET, 'Get user', 'GET', '/users/{id}', '/users/{id}'),
    [EP_ADMIN]: endpointOf(EP_ADMIN, 'Admin ping', 'POST', '/admin/ping', '/admin/ping'),
  };
  // Give EP_GET a distinct revision so update/conflict checks are explicit.
  endpointsState[EP_GET].revision = 'rev-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
  foldersState = {
    [FOLDER_USERS]: baseFolderUsers(),
    [FOLDER_ADMIN]: {
      id: FOLDER_ADMIN,
      name: 'Admin',
      authMode: 'inherit',
      variables: { mode: 'inherit' },
      scripts: { mode: 'inherit' },
      network: { mode: 'inherit' },
      timeoutMs: { mode: 'inherit' },
      children: [{ kind: 'endpoint', endpointId: EP_ADMIN }],
    },
    [FOLDER_EMPTY]: emptyFolder(),
  };
  workspaceState = {
    workspaceId: 'ws-v2',
    workspaceName: 'V2 Workspace',
    formatVersion: 2,
    collections: [
      {
        id: COL,
        name: 'API',
        revision: 'rev-0123456789abcdef0123456789abcdef',
        nodes: [{ kind: 'request', requestId: REQ }],
        requestIds: [REQ],
      },
    ],
    requests: [
      { id: REQ, name: 'Legacy', method: 'GET', url: baseDefinition.url, revision: 'rev-1' },
    ],
    endpointTrees: [
      {
        collectionId: COL,
        revision: 'rev-00000000000000000000000000000001',
        nodes: [
          {
            kind: 'folder',
            id: FOLDER_USERS,
            name: 'Users',
            children: [
              {
                kind: 'endpoint',
                endpointId: EP_GET,
                name: 'Get user',
                method: 'GET',
                path: '/users/{id}',
              },
              {
                kind: 'folder',
                id: FOLDER_ADMIN,
                name: 'Admin',
                children: [
                  {
                    kind: 'endpoint',
                    endpointId: EP_ADMIN,
                    name: 'Admin ping',
                    method: 'POST',
                    path: '/admin/ping',
                  },
                ],
              },
            ],
          },
          { kind: 'folder', id: FOLDER_EMPTY, name: 'Empty', children: [] },
        ],
      },
    ],
  };
}

function applyEndpointUpdate(params: EndpointUpdateParams): EndpointDto {
  const saved: EndpointDto = {
    ...clone(params.endpoint),
    revision: nextEndpointRev(),
  };
  endpointsState[saved.id] = clone(saved);
  const tree = clone(currentTree());
  updateEndpointNode(tree.nodes, saved);
  tree.revision = nextTreeRev();
  setTree(tree);
  return clone(saved);
}

function endpointCreateImpl(params: {
  collectionId: string;
  parentFolderId?: string;
  draft: {
    name: string;
    protocol: EndpointDto['protocol'];
    path: string;
    params: EndpointDto['params'];
    description?: string;
    tags: string[];
    metadata: EndpointDto['metadata'];
    operation: EndpointDto['operation'];
  };
}): EndpointDto {
  createdCounter += 1;
  const id = `ep-${createdCounter.toString(16).padStart(32, 'd')}`;
  const created: EndpointDto = {
    id,
    revision: nextEndpointRev(),
    name: params.draft.name,
    protocol: params.draft.protocol,
    path: params.draft.path,
    params: clone(params.draft.params),
    ...(params.draft.description !== undefined ? { description: params.draft.description } : {}),
    tags: [...params.draft.tags],
    metadata: clone(params.draft.metadata),
    operation: clone(params.draft.operation),
  };
  endpointsState[id] = clone(created);
  const tree = clone(currentTree());
  addNode(tree.nodes, params.parentFolderId ?? null, {
    kind: 'endpoint',
    endpointId: id,
    name: created.name,
    method: created.operation.extension.method.toUpperCase(),
    path: created.path,
  });
  tree.revision = nextTreeRev();
  setTree(tree);
  return clone(created);
}

function resetMocks() {
  resetHarness();
  const mocked = vi.mocked(desktopClient);
  mocked.healthCheck.mockReset().mockResolvedValue(healthOk);
  mocked.workspaceOpen.mockReset().mockImplementation(async () => clone(workspaceState));
  mocked.requestLoad.mockReset().mockResolvedValue(baseDefinition);
  mocked.requestSave.mockReset().mockResolvedValue(baseDefinition);
  mocked.requestExecute.mockReset();
  mocked.requestCancel.mockReset();
  mocked.historyList.mockReset().mockResolvedValue({ items: [], nextCursor: null });
  mocked.environmentList.mockReset().mockResolvedValue(baseEnvironmentList);
  mocked.authList.mockReset().mockResolvedValue(baseAuthList);
  mocked.environmentCreate.mockReset();
  mocked.environmentUpdate.mockReset();
  mocked.environmentDelete.mockReset();
  mocked.environmentSetActive.mockReset();
  mocked.environmentSetSecret.mockReset();
  mocked.environmentClearSecret.mockReset();
  mocked.authCreate.mockReset();
  mocked.authUpdate.mockReset();
  mocked.authDelete.mockReset();
  mocked.authSetSecret.mockReset();
  mocked.authClearSecret.mockReset();
  mocked.collectionCreate.mockReset();
  mocked.collectionUpdate.mockReset();
  mocked.collectionDelete.mockReset();
  mocked.folderCreate.mockReset();
  mocked.folderUpdate.mockReset();
  mocked.folderDelete.mockReset();
  mocked.treeMove.mockReset();
  mocked.requestDelete.mockReset();
  mocked.exampleList.mockReset();
  mocked.exampleLoad.mockReset();
  mocked.exampleSave.mockReset();
  mocked.exampleDelete.mockReset();
  mocked.datamodelList.mockReset().mockResolvedValue({ collectionId: COL, datamodels: [] });
  mocked.responseMapLoad.mockReset().mockRejectedValue({
    code: 'RESPONSE_MAP_NOT_FOUND',
    message: 'Endpoint response map was not found',
    retryable: false,
    fieldErrors: [],
    details: null,
  });
  mocked.endpointList.mockReset().mockImplementation(async () => ({
    collectionId: COL,
    treeRevision: currentTree().revision,
    endpoints: Object.values(endpointsState).map((endpoint) => ({
      id: endpoint.id,
      name: endpoint.name,
      method: endpoint.operation.extension.method.toUpperCase(),
      path: endpoint.path,
      revision: endpoint.revision,
    })),
  }));
  mocked.endpointLoad.mockReset().mockImplementation(async ({ endpointId }) => {
    const endpoint = endpointsState[endpointId];
    if (endpoint === undefined) {
      throw {
        code: 'ENDPOINT_NOT_FOUND',
        message: 'Endpoint was not found',
        retryable: false,
        fieldErrors: [],
        details: null,
      };
    }
    return { endpoint: clone(endpoint), effective: clone(effectiveFor(endpointId)) };
  });
  mocked.endpointCreate
    .mockReset()
    .mockImplementation(async (params) => endpointCreateImpl(params));
  mocked.endpointUpdate
    .mockReset()
    .mockImplementation(async (params) => applyEndpointUpdate(params));
  mocked.endpointDelete.mockReset().mockImplementation(async ({ endpointId, baseTreeRevision }) => {
    void baseTreeRevision;
    const tree = clone(currentTree());
    removeEndpointNode(tree.nodes, endpointId);
    delete endpointsState[endpointId];
    tree.revision = nextTreeRev();
    setTree(tree);
    return clone(tree);
  });
  mocked.endpointFolderCreate.mockReset().mockImplementation(async (params) => {
    createdCounter += 1;
    const id = `fld-${createdCounter.toString(16).padStart(32, 'e')}`;
    const tree = clone(currentTree());
    addNode(tree.nodes, params.parentFolderId ?? null, {
      kind: 'folder',
      id,
      name: params.name,
      children: [],
    });
    foldersState[id] = {
      id,
      name: params.name,
      authMode: 'inherit',
      variables: { mode: 'inherit' },
      scripts: { mode: 'inherit' },
      network: { mode: 'inherit' },
      timeoutMs: { mode: 'inherit' },
      children: [],
    };
    tree.revision = nextTreeRev();
    setTree(tree);
    return clone(tree);
  });
  mocked.endpointFolderLoad.mockReset().mockImplementation(async ({ folderId }) => {
    const folder = foldersState[folderId];
    if (folder === undefined) {
      throw {
        code: 'ENDPOINT_FOLDER_NOT_FOUND',
        message: 'Endpoint folder was not found',
        retryable: false,
        fieldErrors: [],
        details: null,
      };
    }
    return clone(folder);
  });
  mocked.endpointFolderUpdate
    .mockReset()
    .mockImplementation(async (params: EndpointFolderUpdateParams) => {
      const tree = clone(currentTree());
      const folder = findFolderNode(tree.nodes, params.folder.id);
      if (folder !== null) folder.name = params.folder.name;
      foldersState[params.folder.id] = clone(params.folder);
      tree.revision = nextTreeRev();
      setTree(tree);
      return clone(tree);
    });
  mocked.endpointFolderDelete.mockReset().mockImplementation(async ({ folderId }) => {
    const tree = clone(currentTree());
    removeFolderNode(tree.nodes, folderId);
    delete foldersState[folderId];
    tree.revision = nextTreeRev();
    setTree(tree);
    return clone(tree);
  });
  Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
}

async function renderApp() {
  render(<App />);
  await waitFor(() => expect(screen.getByText('已连接')).toBeTruthy());
  await waitFor(() => expect(screen.getByLabelText('请求 URL')).toBeTruthy());
}

async function openGetUserEditor() {
  fireEvent.click(screen.getByTitle('GET /users/{id} · Get user'));
  await waitFor(() => expect(document.querySelector('.endpoint-placeholder')).not.toBeNull());
  fireEvent.click(screen.getByRole('button', { name: '编辑端点' }));
  await waitFor(() => expect(screen.getByRole('region', { name: '端点编辑器' })).toBeTruthy());
  await waitFor(() =>
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://example.test/users/{id}',
    ),
  );
}

describe('V0.2-001 S4 endpoint editor', () => {
  beforeEach(() => resetMocks());
  afterEach(() => {
    cleanup();
    resetResponseMapEditorSessionsForTests();
    resetResponseMapWorkspaceBusForTests();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('edits auth, variables, scripts, execution, metadata and operation then saves with both revisions', async () => {
    await renderApp();
    await openGetUserEditor();

    // Operation panel
    fireEvent.change(screen.getByLabelText('方法'), { target: { value: 'POST' } });
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://example.test/users/2' },
    });
    fireEvent.click(screen.getByRole('button', { name: '添加请求头' }));
    fireEvent.change(screen.getByLabelText('请求头名称 1'), { target: { value: 'X-Test' } });
    fireEvent.change(screen.getByLabelText('请求头值 1'), { target: { value: '1' } });
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'json' } });
    fireEvent.change(screen.getByLabelText('正文内容'), { target: { value: '{"ok":true}' } });

    // Auth panel
    fireEvent.click(screen.getByRole('tab', { name: '认证' }));
    fireEvent.change(screen.getByLabelText('请求认证'), { target: { value: 'config' } });
    fireEvent.change(screen.getByLabelText('选择认证配置'), { target: { value: AUTH_ID } });

    // Variables panel
    fireEvent.click(screen.getByRole('tab', { name: '变量' }));
    fireEvent.click(screen.getByRole('button', { name: '添加变量' }));
    fireEvent.change(screen.getByLabelText('变量名 1'), { target: { value: 'tenant' } });
    fireEvent.change(screen.getByLabelText('变量值 1'), { target: { value: 'acme' } });

    // Scripts panel
    fireEvent.click(screen.getByRole('tab', { name: '脚本' }));
    fireEvent.change(screen.getByLabelText('前置脚本'), { target: { value: 'console.log(pre)' } });
    fireEvent.change(screen.getByLabelText('后置脚本'), { target: { value: 'console.log(post)' } });

    // Execution panel
    fireEvent.click(screen.getByRole('tab', { name: '执行参数' }));
    fireEvent.change(screen.getByLabelText('超时 (ms)'), { target: { value: '9000' } });
    fireEvent.change(screen.getByLabelText('跟随重定向'), { target: { value: 'false' } });

    // Metadata panel
    fireEvent.click(screen.getByRole('tab', { name: '元数据' }));
    fireEvent.change(screen.getByLabelText('名称'), { target: { value: 'Get user v2' } });
    fireEvent.change(screen.getByLabelText('路径'), { target: { value: '/users/{id}/detail' } });
    fireEvent.change(screen.getByLabelText('描述'), { target: { value: 'Fetch one user' } });
    fireEvent.change(screen.getByLabelText('标签'), { target: { value: 'users\nvip' } });
    fireEvent.change(screen.getByLabelText('Operation Key'), { target: { value: 'getUserV2' } });

    expect(document.querySelector('.endpoint-editor')?.getAttribute('data-dirty')).toBe('true');
    expect(document.querySelector('.request-tab[data-dirty="true"]')).not.toBeNull();
    const saveButton = screen.getByRole('button', { name: '保存' }) as HTMLButtonElement;
    expect(saveButton.disabled).toBe(false);

    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    vi.mocked(desktopClient.endpointUpdate).mockImplementationOnce(async (params) => {
      await gate;
      return applyEndpointUpdate(params);
    });
    fireEvent.click(saveButton);
    await waitFor(() => expect(saveButton.disabled).toBe(true));
    expect(saveButton.textContent).toContain('保存中');
    release();

    await waitFor(() => expect(screen.getByText('端点已保存')).toBeTruthy());
    expect(desktopClient.endpointUpdate).toHaveBeenCalledTimes(1);
    const payload = vi.mocked(desktopClient.endpointUpdate).mock.calls[0][0];
    expect(payload.collectionId).toBe(COL);
    expect(payload.baseEndpointRevision).toBe('rev-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa');
    expect(payload.baseTreeRevision).toBe('rev-00000000000000000000000000000001');
    expect(payload.endpoint.name).toBe('Get user v2');
    expect(payload.endpoint.path).toBe('/users/{id}/detail');
    expect(payload.endpoint.description).toBe('Fetch one user');
    expect(payload.endpoint.tags).toEqual(['users', 'vip']);
    expect(payload.endpoint.metadata.operationKey).toBe('getUserV2');
    expect(payload.endpoint.operation.auth).toEqual({ mode: 'config', ref: AUTH_ID });
    expect(payload.endpoint.operation.variables).toEqual([
      { key: 'tenant', value: 'acme', enabled: true },
    ]);
    expect(payload.endpoint.operation.scripts).toEqual({
      preRequest: 'console.log(pre)',
      postResponse: 'console.log(post)',
    });
    expect(payload.endpoint.operation.execution.timeoutMs).toBe('9000');
    expect(payload.endpoint.operation.execution.network).toEqual({ followRedirects: false });
    expect(payload.endpoint.operation.extension.method).toBe('POST');
    expect(payload.endpoint.operation.extension.url).toBe('http://example.test/users/2');
    expect(payload.endpoint.operation.extension.headers).toEqual([
      { key: 'X-Test', value: '1', enabled: true },
    ]);
    expect(payload.endpoint.operation.extension.bodyKind).toBe('json');
    expect(payload.endpoint.operation.extension.body).toBe('{"ok":true}');

    await waitFor(() =>
      expect(document.querySelector('.endpoint-editor')?.getAttribute('data-dirty')).toBe('false'),
    );
    expect(document.querySelector('.request-tab[data-dirty="true"]')).toBeNull();
    await waitFor(() =>
      expect(screen.getByTitle('POST /users/{id}/detail · Get user v2')).toBeTruthy(),
    );
  });

  it('keeps the draft on SAVE_CONFLICT and reloads latest only after confirmation', async () => {
    await renderApp();
    await openGetUserEditor();
    fireEvent.click(screen.getByRole('tab', { name: '元数据' }));
    fireEvent.change(screen.getByLabelText('名称'), { target: { value: 'Local rename' } });
    vi.mocked(desktopClient.endpointUpdate).mockRejectedValueOnce({
      code: 'SAVE_CONFLICT',
      message: 'The endpoint was changed after this draft was loaded',
      retryable: false,
      fieldErrors: [],
      details: { currentRevision: 'rev-other' },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));

    await waitFor(() =>
      expect(document.querySelector('.endpoint-save-error')?.getAttribute('data-error-code')).toBe(
        'SAVE_CONFLICT',
      ),
    );
    expect(document.querySelector('.endpoint-save-error')?.textContent).toContain(
      '保存冲突：端点已被其他变更修改',
    );
    expect(screen.getAllByText(/保存冲突：端点已被其他变更修改/).length).toBeGreaterThan(0);
    expect((screen.getByLabelText('名称') as HTMLInputElement).value).toBe('Local rename');
    expect(document.querySelector('.endpoint-editor')?.getAttribute('data-dirty')).toBe('true');

    fireEvent.click(screen.getByRole('button', { name: '重新加载最新版本' }));
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('重新加载会丢弃当前未保存草稿');
    const cancel = within(dialog).getByRole('button', { name: '保留草稿（取消重新加载）' });
    await waitFor(() => expect(document.activeElement).toBe(cancel));
    fireEvent.keyDown(dialog, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect((screen.getByLabelText('名称') as HTMLInputElement).value).toBe('Local rename');

    endpointsState[EP_GET] = {
      ...endpointsState[EP_GET],
      name: 'Server rename',
      revision: 'rev-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
    };
    fireEvent.click(screen.getByRole('button', { name: '重新加载最新版本' }));
    const confirmDialog = await screen.findByRole('alertdialog');
    fireEvent.click(
      within(confirmDialog).getByRole('button', { name: '确认重新加载（丢弃草稿）' }),
    );
    await waitFor(() =>
      expect((screen.getByLabelText('名称') as HTMLInputElement).value).toBe('Server rename'),
    );
    expect(document.querySelector('.endpoint-editor')?.getAttribute('data-dirty')).toBe('false');
    expect(document.querySelector('.endpoint-save-error')).toBeNull();
    expect(screen.getByText('已重新加载最新版本')).toBeTruthy();
  });

  it('falls back to the S3 read-only placeholder until edit mode is entered', async () => {
    await renderApp();
    fireEvent.click(screen.getByTitle('GET /users/{id} · Get user'));
    await waitFor(() => expect(screen.getByText('v2 端点')).toBeTruthy());
    const placeholder = document.querySelector<HTMLElement>('.endpoint-placeholder');
    expect(placeholder?.dataset.readonly).toBe('true');
    expect(
      placeholder
        ?.querySelector('.endpoint-placeholder-fields')
        ?.querySelectorAll('input, textarea, select, button').length,
    ).toBe(0);
    expect(document.querySelector('.endpoint-editor')).toBeNull();
    expect(screen.getByRole('button', { name: '编辑端点' })).toBeTruthy();
    expect(screen.queryByLabelText('请求认证')).toBeNull();
  });
});

describe('V0.2-001 S4 endpoint tree menus', () => {
  beforeEach(() => resetMocks());
  afterEach(() => {
    cleanup();
    resetResponseMapEditorSessionsForTests();
    resetResponseMapWorkspaceBusForTests();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('renames a folder via load -> update preserving overrides and creates folders/endpoints', async () => {
    await renderApp();
    fireEvent.click(screen.getByTitle('更多操作 Users'));
    const menu = await screen.findByRole('menu');
    expect(within(menu).getByText('重命名')).toBeTruthy();
    expect(within(menu).getByText('新建端点')).toBeTruthy();
    expect(within(menu).getByText('新建文件夹')).toBeTruthy();
    expect(within(menu).getByText('删除')).toBeTruthy();
    fireEvent.click(within(menu).getByRole('menuitem', { name: '重命名' }));
    const renameInput = await screen.findByLabelText('重命名');
    expect((renameInput as HTMLInputElement).value).toBe('Users');
    fireEvent.change(renameInput, { target: { value: 'Accounts' } });
    fireEvent.click(
      document.querySelector<HTMLButtonElement>('.tree-rename-save') as HTMLButtonElement,
    );

    await waitFor(() => expect(screen.getByText('Accounts')).toBeTruthy());
    expect(desktopClient.endpointFolderLoad).toHaveBeenCalledWith({
      collectionId: COL,
      folderId: FOLDER_USERS,
    });
    const updateCall = vi.mocked(desktopClient.endpointFolderUpdate).mock.calls[0][0];
    expect(updateCall.baseTreeRevision).toBe('rev-00000000000000000000000000000001');
    expect(updateCall.folder).toMatchObject({
      id: FOLDER_USERS,
      name: 'Accounts',
      authMode: 'config',
      authRef: AUTH_ID,
      variables: { mode: 'set', value: [{ key: 'region', value: 'eu', enabled: true }] },
      network: { mode: 'set', value: { followRedirects: false } },
      timeoutMs: { mode: 'set', value: '4000' },
    });
    expect(updateCall.folder.scripts.mode).toBe('set');
    expect(updateCall.folder.children).toHaveLength(2);
    expect(screen.getByText('端点文件夹已重命名')).toBeTruthy();

    const revisionAfterRename = currentTree().revision;
    fireEvent.click(screen.getByTitle('更多操作 Accounts'));
    fireEvent.click(
      within(await screen.findByRole('menu')).getByRole('menuitem', { name: '新建文件夹' }),
    );
    const folderDialog = await screen.findByRole('dialog', { name: '新建文件夹' });
    fireEvent.change(within(folderDialog).getByLabelText('名称'), { target: { value: 'Billing' } });
    fireEvent.click(within(folderDialog).getByRole('button', { name: '创建' }));
    await waitFor(() => expect(screen.getByText('Billing')).toBeTruthy());
    expect(desktopClient.endpointFolderCreate).toHaveBeenCalledWith({
      collectionId: COL,
      parentFolderId: FOLDER_USERS,
      name: 'Billing',
      baseTreeRevision: revisionAfterRename,
    });
    expect(screen.getByText('端点文件夹已创建')).toBeTruthy();

    const revisionAfterFolder = currentTree().revision;
    fireEvent.click(screen.getByTitle('更多操作 Accounts'));
    fireEvent.click(
      within(await screen.findByRole('menu')).getByRole('menuitem', { name: '新建端点' }),
    );
    const endpointDialog = await screen.findByRole('dialog', { name: '新建端点' });
    fireEvent.change(within(endpointDialog).getByLabelText('方法'), { target: { value: 'POST' } });
    fireEvent.change(within(endpointDialog).getByLabelText('名称'), {
      target: { value: 'Create user' },
    });
    fireEvent.click(within(endpointDialog).getByRole('button', { name: '创建' }));
    await waitFor(() => expect(desktopClient.endpointCreate).toHaveBeenCalled());
    const createCall = vi.mocked(desktopClient.endpointCreate).mock.calls[0][0];
    expect(createCall.collectionId).toBe(COL);
    expect(createCall.parentFolderId).toBe(FOLDER_USERS);
    expect(createCall.baseTreeRevision).toBe(revisionAfterFolder);
    expect(createCall.draft.name).toBe('Create user');
    expect(createCall.draft.operation.extension.method).toBe('POST');
    await waitFor(() => expect(screen.getByText('端点已创建')).toBeTruthy());
    await waitFor(() =>
      expect(
        document.querySelector('.endpoint-row .request-item[title*="Create user"]'),
      ).not.toBeNull(),
    );
  });

  it('duplicates, renames via F2 and deletes endpoints through confirmation', async () => {
    await renderApp();
    fireEvent.click(screen.getByTitle('更多操作 Get user'));
    fireEvent.click(
      within(await screen.findByRole('menu')).getByRole('menuitem', { name: '复制端点' }),
    );
    await waitFor(() => expect(desktopClient.endpointCreate).toHaveBeenCalled());
    const copyCall = vi.mocked(desktopClient.endpointCreate).mock.calls[0][0];
    expect(copyCall.parentFolderId).toBe(FOLDER_USERS);
    expect(copyCall.draft.name).toBe('Get user (副本)');
    expect(copyCall.draft.operation).toEqual(endpointsState[EP_GET].operation);
    await waitFor(() => expect(screen.getByText('端点已复制')).toBeTruthy());

    const epRow = document.querySelector<HTMLElement>(`[data-endpoint-id="${EP_GET}"]`);
    expect(epRow).not.toBeNull();
    fireEvent.focus(epRow as HTMLElement);
    fireEvent.keyDown(epRow as HTMLElement, { key: 'F2' });
    const input = await screen.findByLabelText('重命名');
    fireEvent.change(input, { target: { value: 'Get user F2' } });
    fireEvent.click(
      document.querySelector<HTMLButtonElement>('.tree-rename-save') as HTMLButtonElement,
    );
    await waitFor(() => expect(screen.getByText('端点已重命名')).toBeTruthy());
    expect(desktopClient.endpointLoad).toHaveBeenCalledWith({
      collectionId: COL,
      endpointId: EP_GET,
    });
    const renameUpdate = vi.mocked(desktopClient.endpointUpdate).mock.calls[0][0];
    expect(renameUpdate.endpoint.name).toBe('Get user F2');
    await waitFor(() => expect(screen.getByTitle('GET /users/{id} · Get user F2')).toBeTruthy());

    // Open the endpoint tab, then delete it through the confirm toast.
    fireEvent.click(screen.getByTitle('GET /users/{id} · Get user F2'));
    await waitFor(() => expect(document.querySelector('.endpoint-placeholder')).not.toBeNull());
    fireEvent.click(screen.getByTitle('更多操作 Get user F2'));
    fireEvent.click(
      within(await screen.findByRole('menu')).getByRole('menuitem', { name: '删除' }),
    );
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('确认删除此端点？删除后无法恢复。');
    const cancel = within(dialog).getByRole('button', { name: '取消删除' });
    await waitFor(() => expect(document.activeElement).toBe(cancel));
    fireEvent.click(within(dialog).getByRole('button', { name: '确认删除端点' }));
    await waitFor(() => expect(screen.getByText('端点已删除')).toBeTruthy());
    expect(desktopClient.endpointDelete).toHaveBeenCalledWith({
      collectionId: COL,
      endpointId: EP_GET,
      baseTreeRevision: expect.any(String),
    });
    expect(document.querySelector(`[data-endpoint-id="${EP_GET}"]`)).toBeNull();
    expect(screen.queryByRole('tab', { name: /Get user F2/ })).toBeNull();
  });

  it('blocks non-empty folder deletes and deletes empty folders, with conflict toast', async () => {
    await renderApp();
    fireEvent.click(screen.getByTitle('更多操作 Users'));
    fireEvent.click(
      within(await screen.findByRole('menu')).getByRole('menuitem', { name: '删除' }),
    );
    await waitFor(() => expect(screen.getByText('文件夹非空，无法删除')).toBeTruthy());
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(desktopClient.endpointFolderDelete).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTitle('更多操作 Empty'));
    fireEvent.click(
      within(await screen.findByRole('menu')).getByRole('menuitem', { name: '重命名' }),
    );
    fireEvent.change(await screen.findByLabelText('重命名'), { target: { value: 'Empty 2' } });
    vi.mocked(desktopClient.endpointFolderUpdate).mockRejectedValueOnce({
      code: 'SAVE_CONFLICT',
      message: 'tree conflict',
      retryable: false,
      fieldErrors: [],
      details: null,
    });
    fireEvent.click(
      document.querySelector<HTMLButtonElement>('.tree-rename-save') as HTMLButtonElement,
    );
    await waitFor(() => expect(screen.getByText(/保存冲突：集合已被其他变更修改/)).toBeTruthy());
    fireEvent.click(
      document.querySelector<HTMLButtonElement>('.tree-rename-cancel') as HTMLButtonElement,
    );
    expect(screen.getByTitle('更多操作 Empty')).toBeTruthy();

    fireEvent.click(screen.getByTitle('更多操作 Empty'));
    fireEvent.click(
      within(await screen.findByRole('menu')).getByRole('menuitem', { name: '删除' }),
    );
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('确认删除此文件夹？仅空文件夹可删除。');
    const revisionBeforeDelete = currentTree().revision;
    fireEvent.click(within(dialog).getByRole('button', { name: '确认删除文件夹' }));
    await waitFor(() => expect(screen.getByText('端点文件夹已删除')).toBeTruthy());
    expect(desktopClient.endpointFolderDelete).toHaveBeenCalledWith({
      collectionId: COL,
      folderId: FOLDER_EMPTY,
      baseTreeRevision: revisionBeforeDelete,
    });
    expect(screen.queryByText('Empty')).toBeNull();
  });
});

describe('V0.2-001 S4 endpoint/request tab isolation', () => {
  beforeEach(() => resetMocks());
  afterEach(() => {
    cleanup();
    resetResponseMapEditorSessionsForTests();
    resetResponseMapWorkspaceBusForTests();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('keeps endpoint and request editors isolated and preserves endpoint draft across tab switches', async () => {
    await renderApp();
    expect(document.querySelector('.request-pane')).not.toBeNull();
    await openGetUserEditor();
    expect(document.querySelector('.request-pane')).toBeNull();

    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://example.test/changed' },
    });
    expect(document.querySelector('.request-tab[data-dirty="true"]')).not.toBeNull();

    fireEvent.click(screen.getByRole('tab', { name: /127\.0\.0\.1:8787\/ok/ }));
    await waitFor(() => expect(document.querySelector('.request-pane')).not.toBeNull());
    expect(document.querySelector('.endpoint-editor')).toBeNull();
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/ok',
    );

    fireEvent.click(screen.getByRole('tab', { name: /Get user/ }));
    await waitFor(() => expect(screen.getByRole('region', { name: '端点编辑器' })).toBeTruthy());
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://example.test/changed',
    );
    expect(document.querySelector('.endpoint-editor')?.getAttribute('data-dirty')).toBe('true');
    expect(document.querySelector('.request-tab[data-dirty="true"]')).not.toBeNull();

    fireEvent.click(screen.getByRole('button', { name: '只读' }));
    await waitFor(() => expect(document.querySelector('.endpoint-placeholder')).not.toBeNull());
    expect(document.querySelector('.endpoint-editor')).toBeNull();
    expect(
      document
        .querySelector<HTMLElement>('.endpoint-placeholder')
        ?.querySelector('.endpoint-placeholder-fields')
        ?.querySelectorAll('input, textarea, select, button').length,
    ).toBe(0);

    fireEvent.click(screen.getByRole('button', { name: '编辑端点' }));
    await waitFor(() => expect(screen.getByRole('region', { name: '端点编辑器' })).toBeTruthy());
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://example.test/changed',
    );
    expect(document.querySelector('.endpoint-editor')?.getAttribute('data-dirty')).toBe('true');
  });
});
