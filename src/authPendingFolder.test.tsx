import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import type {
  AuthConfig,
  CollectionSummary,
  EnvironmentListResponse,
  PlainVariableScope,
  RequestDefinition,
  RequestExecuteParams,
  WorkspaceOpenResponse,
} from './contract/generated';
import {
  findFolderChainForFolder,
  findFolderChainForRequest,
  resolveEffectiveAuth,
  resolveRequestAuthView,
} from './features/auth/authModel';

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
  },
  createEventChannel: vi.fn(),
}));

const timestamp = '2026-12-23T00:00:00Z';
const healthOk = { status: 'ready' as const, contractVersion: '2', timestamp };
const emptyEnvironments: EnvironmentListResponse = {
  environments: [],
  activeEnvironmentId: null,
};
const globalsEmpty: PlainVariableScope = { variables: [], revision: null };

const oauthAuth: AuthConfig = {
  id: 'auth-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
  name: 'OAuth2 API',
  type: 'oauth2',
  revision: 'rev-oauth-1',
  tokenSecretRef: null,
  username: null,
  passwordSecretRef: null,
  apiKeyName: null,
  apiKeyLocation: null,
  apiKeyValueSecretRef: null,
  secretConfigured: false,
};

const jwtAuth: AuthConfig = {
  id: 'auth-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb',
  name: 'JWT API',
  type: 'jwtBearer',
  revision: 'rev-jwt-1',
  tokenSecretRef: null,
  username: null,
  passwordSecretRef: null,
  apiKeyName: null,
  apiKeyLocation: null,
  apiKeyValueSecretRef: null,
  secretConfigured: false,
};

const bearerAuth: AuthConfig = {
  id: 'auth-0123456789abcdef0123456789abcdef',
  name: 'GitHub',
  type: 'bearer',
  revision: 'rev-bearer-1',
  tokenSecretRef: 'keychain://apix-rust/auth/auth-0123456789abcdef0123456789abcdef/token',
  username: null,
  passwordSecretRef: null,
  apiKeyName: null,
  apiKeyLocation: null,
  apiKeyValueSecretRef: null,
  secretConfigured: true,
};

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

const baseWorkspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-auth',
  workspaceName: 'Local Workspace',
  formatVersion: 1,
  collections: [
    {
      id: 'col-default',
      name: 'Default',
      revision: 'rev-col-1',
      nodes: [{ kind: 'request', requestId: 'req-a' }],
      requestIds: ['req-a'],
    },
  ],
  requests: [{ id: 'req-a', name: 'A Request', method: 'GET', url: defA.url, revision: 'rev-a' }],
};

function defaultMocks() {
  vi.mocked(desktopClient.healthCheck).mockResolvedValue(healthOk);
  vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(baseWorkspace);
  vi.mocked(desktopClient.requestLoad).mockResolvedValue(defA);
  vi.mocked(desktopClient.requestExecute).mockResolvedValue({ executionId: 'exec-1' });
  vi.mocked(desktopClient.historyList).mockResolvedValue({ items: [], nextCursor: null });
  vi.mocked(desktopClient.environmentList).mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.authList).mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.exampleList).mockResolvedValue({ requestId: 'req-a', examples: [] });
  vi.mocked(desktopClient.globalsLoad).mockResolvedValue(globalsEmpty);
  vi.mocked(desktopClient.collectionVariablesLoad).mockResolvedValue({
    variables: [],
    revision: null,
  });
}

async function renderLoaded() {
  render(<App />);
  await waitFor(() =>
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(defA.url),
  );
}

describe('V0.1-010 R1 unsaved draft folder context', () => {
  const outerId = 'fld-11111111111111111111111111111111';
  const innerId = 'fld-22222222222222222222222222222222';
  const otherId = 'fld-33333333333333333333333333333333';
  const missingAuthId = 'auth-ffffffffffffffffffffffffffffffff';

  beforeEach(() => {
    window.localStorage.clear();
    vi.clearAllMocks();
    defaultMocks();
    Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
  });

  afterEach(() => {
    cleanup();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  function nestedWorkspace(innerAuthRef: string = bearerAuth.id): WorkspaceOpenResponse {
    return {
      ...baseWorkspace,
      collections: [
        {
          ...baseWorkspace.collections[0],
          authMode: 'config',
          authRef: oauthAuth.id,
          nodes: [
            {
              kind: 'folder',
              id: outerId,
              name: 'Outer',
              authMode: 'config',
              authRef: jwtAuth.id,
              children: [
                {
                  kind: 'folder',
                  id: innerId,
                  name: 'Inner',
                  authMode: 'config',
                  authRef: innerAuthRef,
                  children: [],
                },
              ],
            },
            { kind: 'request', requestId: 'req-a' },
          ],
        },
      ],
    };
  }

  function newRequestInFolder(folderId: string) {
    const row = document.querySelector(`[data-tree-key="folder:${folderId}"]`);
    const trigger = row?.querySelector('.tree-more');
    if (!(trigger instanceof HTMLButtonElement)) throw new Error(`missing folder menu ${folderId}`);
    fireEvent.click(trigger);
    fireEvent.click(screen.getByRole('menuitem', { name: '新建请求' }));
  }

  function newRequestAtRoot() {
    const row = document.querySelector('[data-tree-key="collection:col-default"]');
    const trigger = row?.querySelector('.tree-more');
    if (!(trigger instanceof HTMLButtonElement)) throw new Error('missing collection menu');
    fireEvent.click(trigger);
    fireEvent.click(screen.getByRole('menuitem', { name: '新建请求' }));
  }

  function authStatus(): HTMLElement {
    return screen.getByRole('region', { name: '有效认证' });
  }

  function expectStatusRegion(): HTMLElement {
    const status = authStatus();
    expect(status.classList.contains('request-auth-status')).toBe(true);
    expect(status.closest('.tab-strip')).toBeNull();
    expect(status.closest('.request-pane')).not.toBeNull();
    return status;
  }

  it('resolves nearest folder chain directly for pending and saved requests', () => {
    const collection: CollectionSummary = {
      id: 'col-default',
      name: 'Default',
      revision: 'rev-col-1',
      authMode: 'config',
      authRef: oauthAuth.id,
      nodes: [
        {
          kind: 'folder',
          id: outerId,
          name: 'Outer',
          authMode: 'config',
          authRef: jwtAuth.id,
          children: [
            {
              kind: 'folder',
              id: innerId,
              name: 'Inner',
              authMode: 'config',
              authRef: bearerAuth.id,
              children: [{ kind: 'request', requestId: 'req-a' }],
            },
          ],
        },
        {
          kind: 'folder',
          id: otherId,
          name: 'Other',
          authMode: 'config',
          authRef: oauthAuth.id,
          children: [],
        },
      ],
      requestIds: ['req-a'],
    };
    const configs = [oauthAuth, jwtAuth, bearerAuth];
    expect(findFolderChainForFolder(collection.nodes, innerId).map((node) => node.id)).toEqual([
      innerId,
      outerId,
    ]);
    expect(
      findFolderChainForFolder(collection.nodes, 'fld-ffffffffffffffffffffffffffffffff'),
    ).toEqual([]);
    expect(findFolderChainForRequest(collection.nodes, 'req-a').map((node) => node.id)).toEqual([
      innerId,
      outerId,
    ]);

    // Pending new draft inside Inner resolves nearest folder config, not Outer/collection.
    const pendingInner = resolveEffectiveAuth(
      { id: null, authMode: 'inherit', authRef: null },
      { collectionId: 'col-default', parentFolderId: innerId },
      collection,
      configs,
    );
    expect(pendingInner).toMatchObject({
      source: 'folder',
      authId: bearerAuth.id,
      authName: 'GitHub',
      missing: false,
    });

    // Pending new draft at collection root falls back to collection config.
    const pendingRoot = resolveEffectiveAuth(
      { id: null, authMode: 'inherit', authRef: null },
      { collectionId: 'col-default', parentFolderId: null },
      collection,
      configs,
    );
    expect(pendingRoot).toMatchObject({
      source: 'collection',
      authId: oauthAuth.id,
      authName: 'OAuth2 API',
    });

    // Saved request ignores stale pending placement and uses its tree position.
    const saved = resolveEffectiveAuth(
      { id: 'req-a', authMode: 'inherit', authRef: null },
      { collectionId: 'col-default', parentFolderId: otherId },
      collection,
      configs,
    );
    expect(saved).toMatchObject({
      source: 'folder',
      authId: bearerAuth.id,
      authName: 'GitHub',
    });

    // Folder none blocks collection root config.
    const noneCollection: CollectionSummary = {
      ...collection,
      nodes: [
        {
          kind: 'folder',
          id: innerId,
          name: 'Inner',
          authMode: 'none',
          children: [],
        },
      ],
    };
    const blocked = resolveEffectiveAuth(
      { id: null, authMode: 'inherit', authRef: null },
      { collectionId: 'col-default', parentFolderId: innerId },
      noneCollection,
      configs,
    );
    expect(blocked).toEqual({ source: 'none', authId: null, authName: null, missing: false });

    // resolveRequestAuthView exposes the single summary/config/conflict view for the status bar.
    const workspace: WorkspaceOpenResponse = {
      ...baseWorkspace,
      collections: [collection],
    };
    const folderView = resolveRequestAuthView(
      { ...defA, id: null, authMode: 'inherit', authRef: null, headers: [] },
      configs,
      workspace,
      'col-default',
      { collectionId: 'col-default', parentFolderId: innerId },
    );
    expect(folderView.summary).toMatchObject({ source: 'folder', authName: 'GitHub' });
    expect(folderView.effectiveConfig?.id).toBe(bearerAuth.id);
    expect(folderView.hasHeaderConflict).toBe(false);
    const conflictView = resolveRequestAuthView(
      {
        ...defA,
        id: null,
        authMode: 'inherit',
        authRef: null,
        headers: [{ key: 'authorization', value: 'manual', enabled: true }],
      },
      configs,
      workspace,
      'col-default',
      { collectionId: 'col-default', parentFolderId: innerId },
    );
    expect(conflictView.hasHeaderConflict).toBe(true);
    const noneView = resolveRequestAuthView(
      { ...defA, id: null, authMode: 'inherit', authRef: null, headers: [] },
      configs,
      { ...workspace, collections: [noneCollection] },
      'col-default',
      { collectionId: 'col-default', parentFolderId: innerId },
    );
    expect(noneView.summary).toEqual({
      source: 'none',
      authId: null,
      authName: null,
      missing: false,
    });
    const missingCollection: CollectionSummary = {
      ...collection,
      nodes: [
        {
          kind: 'folder',
          id: innerId,
          name: 'Inner',
          authMode: 'config',
          authRef: missingAuthId,
          children: [],
        },
      ],
    };
    const missingView = resolveRequestAuthView(
      { ...defA, id: null, authMode: 'inherit', authRef: null, headers: [] },
      configs,
      { ...workspace, collections: [missingCollection] },
      'col-default',
      { collectionId: 'col-default', parentFolderId: innerId },
    );
    expect(missingView.summary).toMatchObject({
      source: 'folder',
      authId: missingAuthId,
      missing: true,
    });
  });

  it('shows folder source, header conflict and missing config for unsaved nested folder drafts', async () => {
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(nestedWorkspace());
    vi.mocked(desktopClient.authList).mockResolvedValue({
      authConfigs: [oauthAuth, jwtAuth, bearerAuth],
    });
    await renderLoaded();
    newRequestInFolder(innerId);
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(''),
    );
    const folderStatus = expectStatusRegion();
    expect(within(folderStatus).getByText('文件夹 · GitHub')).toBeTruthy();
    expect(within(folderStatus).queryByText('引用的认证配置已缺失')).toBeNull();
    expect(within(folderStatus).queryByText('请求头与认证注入冲突')).toBeNull();

    // Header conflict must be computed from the nearest folder config (Authorization injected).
    fireEvent.click(screen.getByRole('tab', { name: '请求头' }));
    fireEvent.click(screen.getByRole('button', { name: '添加请求头' }));
    const nameInputs = screen.getAllByLabelText(/请求头名称 \d+/);
    const valueInputs = screen.getAllByLabelText(/请求头值 \d+/);
    fireEvent.change(nameInputs[nameInputs.length - 1], {
      target: { value: 'Authorization' },
    });
    fireEvent.change(valueInputs[valueInputs.length - 1], { target: { value: 'manual' } });
    await waitFor(() =>
      expect(within(authStatus()).getByText('请求头与认证注入冲突')).toBeTruthy(),
    );
    expectStatusRegion();

    // Missing config referenced by the folder is reported (collection config is valid).
    cleanup();
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(nestedWorkspace(missingAuthId));
    await renderLoaded();
    newRequestInFolder(innerId);
    await waitFor(() =>
      expect(within(authStatus()).getByText(`文件夹 · ${missingAuthId}`)).toBeTruthy(),
    );
    const missingStatus = expectStatusRegion();
    const missingWarning = within(missingStatus).getByText('引用的认证配置已缺失');
    expect(missingWarning.getAttribute('data-auth-warning')).toBe('missing');
  });

  it('updates the status region live across request, folder, collection and none modes', async () => {
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(nestedWorkspace());
    vi.mocked(desktopClient.authList).mockResolvedValue({
      authConfigs: [oauthAuth, jwtAuth, bearerAuth],
    });
    vi.mocked(desktopClient.requestLoad).mockResolvedValue({
      ...defA,
      authMode: 'inherit',
      authRef: null,
    });
    await renderLoaded();
    // Saved request position -> collection root (req-a is outside folders).
    expect(within(expectStatusRegion()).getByText('集合 · OAuth2 API')).toBeTruthy();
    newRequestInFolder(innerId);
    await waitFor(() => expect(within(authStatus()).getByText('文件夹 · GitHub')).toBeTruthy());

    fireEvent.change(screen.getByLabelText('请求认证'), { target: { value: 'config' } });
    fireEvent.change(screen.getByLabelText('选择认证配置'), {
      target: { value: jwtAuth.id },
    });
    await waitFor(() => expect(within(authStatus()).getByText('请求 · JWT API')).toBeTruthy());
    // API Key/bearer config injects Authorization; a manual Authorization row now conflicts.
    fireEvent.click(screen.getByRole('tab', { name: '请求头' }));
    fireEvent.click(screen.getByRole('button', { name: '添加请求头' }));
    const nameInputs = screen.getAllByLabelText(/请求头名称 \d+/);
    const valueInputs = screen.getAllByLabelText(/请求头值 \d+/);
    fireEvent.change(nameInputs[nameInputs.length - 1], { target: { value: 'Authorization' } });
    fireEvent.change(valueInputs[valueInputs.length - 1], { target: { value: 'manual' } });
    await waitFor(() =>
      expect(within(authStatus()).getByText('请求头与认证注入冲突')).toBeTruthy(),
    );

    fireEvent.change(screen.getByLabelText('请求认证'), { target: { value: 'none' } });
    await waitFor(() => expect(within(authStatus()).getByText('无认证')).toBeTruthy());
    expect(within(authStatus()).queryByText('请求头与认证注入冲突')).toBeNull();

    fireEvent.change(screen.getByLabelText('请求认证'), { target: { value: 'inherit' } });
    await waitFor(() => expect(within(authStatus()).getByText('文件夹 · GitHub')).toBeTruthy());
    expect(within(authStatus()).getByText('请求头与认证注入冲突')).toBeTruthy();
  });

  it('shows no auth for unsaved drafts in a none folder and blocks collection conflict', async () => {
    const workspace = nestedWorkspace();
    const collection = workspace.collections[0];
    collection.nodes = [
      {
        kind: 'folder',
        id: innerId,
        name: 'Inner',
        authMode: 'none',
        children: [],
      },
    ];
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(workspace);
    vi.mocked(desktopClient.authList).mockResolvedValue({ authConfigs: [oauthAuth, bearerAuth] });
    await renderLoaded();
    newRequestInFolder(innerId);
    await waitFor(() => expect(within(authStatus()).getByText('无认证')).toBeTruthy());
    const status = expectStatusRegion();
    fireEvent.click(screen.getByRole('tab', { name: '请求头' }));
    fireEvent.click(screen.getByRole('button', { name: '添加请求头' }));
    const nameInputs = screen.getAllByLabelText(/请求头名称 \d+/);
    const valueInputs = screen.getAllByLabelText(/请求头值 \d+/);
    fireEvent.change(nameInputs[nameInputs.length - 1], {
      target: { value: 'Authorization' },
    });
    fireEvent.change(valueInputs[valueInputs.length - 1], { target: { value: 'manual' } });
    expect(within(status).queryByText('请求头与认证注入冲突')).toBeNull();
    expect(within(status).queryByText('引用的认证配置已缺失')).toBeNull();
    expect(within(status).getByText('无认证')).toBeTruthy();
  });

  it('sends pending folder placement for folder drafts and null for root drafts', async () => {
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(nestedWorkspace());
    vi.mocked(desktopClient.authList).mockResolvedValue({
      authConfigs: [oauthAuth, jwtAuth, bearerAuth],
    });
    const executed: RequestExecuteParams[] = [];
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (params) => {
      executed.push(params);
      return { executionId: `exec-${executed.length}` };
    });
    await renderLoaded();
    newRequestInFolder(innerId);
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(''),
    );
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/echo' },
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(executed).toHaveLength(1));
    expect(executed[0].draft.id).toBeNull();
    expect(executed[0].collectionId).toBe('col-default');
    expect(executed[0].parentFolderId).toBe(innerId);

    cleanup();
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(nestedWorkspace());
    await renderLoaded();
    newRequestAtRoot();
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(''),
    );
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/root-echo' },
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(executed).toHaveLength(2));
    expect(executed[1].draft.id).toBeNull();
    expect(executed[1].collectionId).toBe('col-default');
    expect(executed[1].parentFolderId).toBeNull();
  });

  it('keeps saved requests on their tree location and omits pending placement', async () => {
    const workspace: WorkspaceOpenResponse = {
      ...baseWorkspace,
      collections: [
        {
          ...baseWorkspace.collections[0],
          authMode: 'config',
          authRef: oauthAuth.id,
          nodes: [
            {
              kind: 'folder',
              id: otherId,
              name: 'Folder A',
              authMode: 'config',
              authRef: bearerAuth.id,
              children: [{ kind: 'request', requestId: 'req-a' }],
            },
            {
              kind: 'folder',
              id: innerId,
              name: 'Folder B',
              authMode: 'config',
              authRef: jwtAuth.id,
              children: [],
            },
          ],
        },
      ],
    };
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(workspace);
    vi.mocked(desktopClient.authList).mockResolvedValue({
      authConfigs: [oauthAuth, jwtAuth, bearerAuth],
    });
    vi.mocked(desktopClient.requestLoad).mockResolvedValue({
      ...defA,
      authMode: 'inherit',
      authRef: null,
    });
    const executed: RequestExecuteParams[] = [];
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (params) => {
      executed.push(params);
      return { executionId: `exec-${executed.length}` };
    });
    await renderLoaded();
    // Seed a pending placement in Folder B, then navigate to the saved request in Folder A.
    newRequestInFolder(innerId);
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(''),
    );
    const savedRow = document.querySelector('[data-tree-key="request:req-a"]');
    const savedButton = savedRow?.querySelector('.request-item');
    if (!(savedButton instanceof HTMLButtonElement)) throw new Error('missing saved request');
    fireEvent.click(savedButton);
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(defA.url),
    );
    expect(within(expectStatusRegion()).getByText('文件夹 · GitHub')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(executed).toHaveLength(1));
    expect(executed[0].draft.id).toBe('req-a');
    expect(executed[0].collectionId).toBeUndefined();
    expect(executed[0].parentFolderId).toBeUndefined();
  });
});
