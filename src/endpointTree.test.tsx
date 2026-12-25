import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import { resetResponseMapEditorSessionsForTests } from './features/collections/responseMapEditorSessions';
import { resetResponseMapWorkspaceBusForTests } from './features/collections/responseMapWorkspaceBus';
import {
  type AuthListResponse,
  type EndpointLoadResponse,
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
const FOLDER_USERS = 'fld-11111111111111111111111111111111';
const FOLDER_ADMIN = 'fld-22222222222222222222222222222222';
const EP_GET = 'ep-0123456789abcdef0123456789abcdef';
const EP_ADMIN = 'ep-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb';
const REV = 'rev-0123456789abcdef0123456789abcdef';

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

const v1Workspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-1',
  workspaceName: 'Local Workspace',
  formatVersion: 1,
  collections: [
    {
      id: 'col-default',
      name: 'Default',
      revision: null,
      nodes: [{ kind: 'request', requestId: REQ }],
      requestIds: [REQ],
    },
  ],
  requests: [
    { id: REQ, name: 'Legacy', method: 'GET', url: baseDefinition.url, revision: 'rev-1' },
  ],
};

const v2Workspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-2',
  workspaceName: 'V2 Workspace',
  formatVersion: 2,
  collections: [
    {
      id: COL,
      name: 'API',
      revision: REV,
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
      revision: REV,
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
      ],
    },
  ],
};

const baseAuthList: AuthListResponse = {
  authConfigs: [
    {
      id: AUTH_ID,
      name: 'Bearer Auth',
      type: 'bearer',
      revision: REV,
      tokenSecretRef: null,
      username: null,
      passwordSecretRef: null,
      apiKeyName: null,
      apiKeyLocation: null,
      apiKeyValueSecretRef: null,
      secretConfigured: false,
    },
  ],
};

const baseEnvironmentList: EnvironmentListResponse = {
  environments: [
    {
      id: 'env-default',
      name: 'Default',
      revision: 'env-rev-1',
      variables: [],
    },
  ],
  activeEnvironmentId: 'env-default',
};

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

const endpointDetails: Record<string, EndpointLoadResponse> = {
  [EP_GET]: {
    endpoint: {
      id: EP_GET,
      revision: 'rev-ep-1',
      name: 'Get user',
      protocol: 'http',
      path: '/users/{id}',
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
          method: 'GET',
          url: 'http://example.test/users/{id}',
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
    },
    effective: {
      auth: { authId: AUTH_ID, source: 'collection' },
      variables: [],
      scripts: {},
      execution: { timeoutMs: '30000' },
      networkSettings,
    },
  },
  [EP_ADMIN]: {
    endpoint: {
      id: EP_ADMIN,
      revision: 'rev-ep-2',
      name: 'Admin ping',
      protocol: 'http',
      path: '/admin/ping',
      params: [],
      tags: [],
      metadata: {},
      operation: {
        protocol: 'http',
        auth: { mode: 'none' },
        variables: [],
        scripts: {},
        execution: { timeoutMs: '30000' },
        extension: {
          method: 'POST',
          url: 'http://example.test/admin/ping',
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
    },
    effective: {
      auth: { source: 'none' },
      variables: [],
      scripts: {},
      execution: { timeoutMs: '30000' },
      networkSettings,
    },
  },
};

function resetMocks(workspace: WorkspaceOpenResponse) {
  vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
  vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspace);
  vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
  vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValue(baseDefinition);
  vi.mocked(desktopClient.requestExecute).mockReset();
  vi.mocked(desktopClient.requestCancel).mockReset();
  vi.mocked(desktopClient.historyList)
    .mockReset()
    .mockResolvedValue({ items: [], nextCursor: null });
  vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(baseEnvironmentList);
  vi.mocked(desktopClient.authList).mockReset().mockResolvedValue(baseAuthList);
  vi.mocked(desktopClient.endpointLoad)
    .mockReset()
    .mockImplementation(async ({ endpointId }) => {
      const detail = endpointDetails[endpointId];
      if (detail === undefined) {
        throw {
          code: 'ENDPOINT_NOT_FOUND',
          message: 'Endpoint was not found',
          retryable: false,
          fieldErrors: [],
          details: null,
        };
      }
      return detail;
    });
  vi.mocked(desktopClient.endpointList)
    .mockReset()
    .mockResolvedValue({ collectionId: COL, treeRevision: REV, endpoints: [] });
  vi.mocked(desktopClient.datamodelList)
    .mockReset()
    .mockResolvedValue({ collectionId: COL, datamodels: [] });
  vi.mocked(desktopClient.responseMapLoad).mockReset().mockRejectedValue({
    code: 'RESPONSE_MAP_NOT_FOUND',
    message: 'Endpoint response map was not found',
    retryable: false,
    fieldErrors: [],
    details: null,
  });
  Object.defineProperty(window, '__TAURI_INTERNALS__', {
    configurable: true,
    value: {},
  });
}

async function renderApp() {
  render(<App />);
  await waitFor(() => expect(screen.getByText('已连接')).toBeTruthy());
  await waitFor(() => expect(screen.getByLabelText('请求 URL')).toBeTruthy());
}

describe('V0.2-001 S3 endpoint tree display', () => {
  beforeEach(() => {
    resetMocks(v1Workspace);
  });

  afterEach(() => {
    cleanup();
    resetResponseMapEditorSessionsForTests();
    resetResponseMapWorkspaceBusForTests();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('keeps v1 workspaces free of endpoint rows and placeholder', async () => {
    await renderApp();
    expect(document.querySelector('[data-endpoint-id]')).toBeNull();
    expect(screen.queryByText('v2 端点')).toBeNull();
    expect(document.querySelector('.endpoint-placeholder')).toBeNull();
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/ok',
    );
  });

  it('renders the mixed folder/endpoint tree and opens a read-only placeholder tab', async () => {
    resetMocks(v2Workspace);
    await renderApp();

    expect(screen.getByText('Users')).toBeTruthy();
    expect(screen.getByText('Admin')).toBeTruthy();
    const getRow = document.querySelector<HTMLElement>(`[data-endpoint-id="${EP_GET}"]`);
    expect(getRow).not.toBeNull();
    expect(getRow?.textContent).toContain('GET');
    expect(getRow?.textContent).toContain('Get user');
    expect(getRow?.textContent).toContain('/users/{id}');
    expect(document.querySelector(`[data-endpoint-id="${EP_ADMIN}"]`)?.textContent).toContain(
      '/admin/ping',
    );

    fireEvent.click(screen.getByTitle('GET /users/{id} · Get user'));
    await waitFor(() =>
      expect(desktopClient.endpointLoad).toHaveBeenCalledWith({
        endpointId: EP_GET,
        collectionId: COL,
      }),
    );
    await waitFor(() => expect(screen.getByText('v2 端点')).toBeTruthy());

    const placeholder = document.querySelector<HTMLElement>('.endpoint-placeholder');
    expect(placeholder).not.toBeNull();
    expect(placeholder?.dataset.readonly).toBe('true');
    expect(placeholder?.textContent).toContain('Get user');
    expect(placeholder?.textContent).toContain('/users/{id}');
    expect(placeholder?.textContent).toContain('http');
    expect(placeholder?.textContent).toContain('Bearer Auth');
    expect(placeholder?.textContent).toContain(AUTH_ID);
    expect(
      placeholder
        ?.querySelector('.endpoint-placeholder-fields')
        ?.querySelectorAll('input, textarea, select, button').length,
    ).toBe(0);

    // The request editor is replaced by the read-only placeholder.
    expect(screen.queryByLabelText('请求 URL')).toBeNull();
    expect(screen.getByRole('tab', { name: /Get user/ })).toBeTruthy();

    // Switching back to the request tab restores the existing request editor.
    const requestTab = screen.getByRole('tab', { name: /127\.0\.0\.1:8787\/ok/ });
    fireEvent.click(requestTab);
    await waitFor(() => expect(screen.getByLabelText('请求 URL')).toBeTruthy());
    expect(document.querySelector('.endpoint-placeholder')).toBeNull();

    // Clicking the endpoint again reuses the existing endpoint tab.
    const tabCountBefore = document.querySelectorAll('.tab-strip [role="tab"]').length;
    fireEvent.click(screen.getByTitle('GET /users/{id} · Get user'));
    await waitFor(() => expect(screen.getByText('v2 端点')).toBeTruthy());
    expect(document.querySelectorAll('.tab-strip [role="tab"]').length).toBe(tabCountBefore);
  });

  it('renders nested endpoint folders and shows the no-auth summary', async () => {
    resetMocks(v2Workspace);
    await renderApp();
    fireEvent.click(screen.getByTitle('POST /admin/ping · Admin ping'));
    await waitFor(() => expect(screen.getByText('v2 端点')).toBeTruthy());
    const placeholder = document.querySelector<HTMLElement>('.endpoint-placeholder');
    expect(placeholder?.textContent).toContain('无认证');
    expect(
      placeholder?.querySelector('[data-field="auth"]')?.getAttribute('data-auth-source'),
    ).toBe('none');
  });

  it('renders no endpoint rows when endpointTrees is empty', async () => {
    resetMocks({ ...v2Workspace, endpointTrees: [] });
    await renderApp();
    expect(document.querySelector('[data-endpoint-id]')).toBeNull();
    expect(screen.queryByText('v2 端点')).toBeNull();
  });
});
