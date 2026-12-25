import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import { resetDataModelEditorSessionsForTests } from './features/collections/datamodelEditorSessions';
import { resetDataModelWorkspaceBusForTests } from './features/collections/datamodelWorkspaceBus';
import { resetResponseMapEditorSessionsForTests } from './features/collections/responseMapEditorSessions';
import { resetResponseMapWorkspaceBusForTests } from './features/collections/responseMapWorkspaceBus';
import {
  type AuthListResponse,
  type DataModelDto,
  type EndpointLoadResponse,
  type EndpointResponseMapDto,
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
    datamodelList: vi.fn(),
    datamodelLoad: vi.fn(),
    datamodelCreate: vi.fn(),
    datamodelUpdate: vi.fn(),
    datamodelDelete: vi.fn(),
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
const EP_GET = 'ep-0123456789abcdef0123456789abcdef';
const DM_USER = 'dm-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
const DM_REF = 'dm-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb';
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
          kind: 'endpoint',
          endpointId: EP_GET,
          name: 'Get user',
          method: 'GET',
          path: '/users/{id}',
        },
      ],
    },
  ],
};

const userModel: DataModelDto = {
  id: DM_USER,
  revision: REV,
  name: 'User',
  schema: { type: 'object', properties: { id: { type: 'string' } }, required: ['id'] },
  examples: [{ label: 'sample', value: { id: 'u1' } }],
  metadata: {},
};

const refModel: DataModelDto = {
  id: DM_REF,
  revision: REV,
  name: 'UserRef',
  schema: { $ref: DM_USER },
  examples: [],
  metadata: {},
};

const endpointDetail: EndpointLoadResponse = {
  endpoint: {
    id: EP_GET,
    revision: REV,
    name: 'Get user',
    protocol: 'http',
    path: '/users/{id}',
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
    auth: { source: 'none' },
    variables: [],
    scripts: {},
    execution: { timeoutMs: '30000' },
    networkSettings: {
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
      proxy: { mode: 'none', url: null, noProxy: [] },
      cookieJar: { enabled: true, domainsAllowlist: [] },
    },
  },
};

const responseMap: EndpointResponseMapDto = {
  endpointId: EP_GET,
  revision: REV,
  responses: [
    {
      statusCode: [200, 404],
      headersSchema: { type: 'object', properties: {} },
      bodySchema: { $ref: DM_USER },
      examples: [],
    },
  ],
};

const baseAuthList: AuthListResponse = { authConfigs: [] };
const baseEnvironmentList: EnvironmentListResponse = {
  environments: [{ id: 'env-default', name: 'Default', revision: 'env-rev-1', variables: [] }],
  activeEnvironmentId: 'env-default',
};

function resetMocks(workspace: WorkspaceOpenResponse) {
  vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
  vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspace);
  vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
  vi.mocked(desktopClient.historyList)
    .mockReset()
    .mockResolvedValue({ items: [], nextCursor: null });
  vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(baseEnvironmentList);
  vi.mocked(desktopClient.authList).mockReset().mockResolvedValue(baseAuthList);
  vi.mocked(desktopClient.endpointLoad).mockReset().mockResolvedValue(endpointDetail);
  vi.mocked(desktopClient.endpointList)
    .mockReset()
    .mockResolvedValue({ collectionId: COL, treeRevision: REV, endpoints: [] });
  vi.mocked(desktopClient.datamodelList)
    .mockReset()
    .mockResolvedValue({
      collectionId: COL,
      datamodels: [
        { id: DM_USER, name: 'User', revision: REV },
        { id: DM_REF, name: 'UserRef', revision: REV },
      ],
    });
  vi.mocked(desktopClient.datamodelLoad)
    .mockReset()
    .mockImplementation(async ({ datamodelId }) => {
      if (datamodelId === DM_REF) return refModel;
      return userModel;
    });
  vi.mocked(desktopClient.responseMapLoad).mockReset().mockResolvedValue(responseMap);
  Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
}

async function renderApp() {
  render(<App />);
  await waitFor(() => expect(screen.getByText('已连接')).toBeTruthy());
}

describe('V0.2-002 S2 DataModel read-only UI', () => {
  beforeEach(() => {
    resetMocks(v1Workspace);
  });

  afterEach(() => {
    cleanup();
    resetDataModelEditorSessionsForTests();
    resetDataModelWorkspaceBusForTests();
    resetResponseMapEditorSessionsForTests();
    resetResponseMapWorkspaceBusForTests();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('keeps v1 workspaces free of DataModel rows and write entry', async () => {
    await renderApp();
    expect(document.querySelector('[data-datamodel-id]')).toBeNull();
    expect(screen.queryByText('数据模型')).toBeNull();
    expect(screen.queryByLabelText('新建数据模型')).toBeNull();
  });

  it('lists DataModels and opens an editor with schema and $ref targets', async () => {
    resetMocks(v2Workspace);
    await renderApp();
    await waitFor(() => expect(screen.getByText('User')).toBeTruthy());
    expect(screen.getByText('UserRef')).toBeTruthy();
    expect(screen.getByLabelText('新建数据模型')).toBeTruthy();

    fireEvent.click(screen.getByTitle('UserRef'));
    await waitFor(() =>
      expect(desktopClient.datamodelLoad).toHaveBeenCalledWith({ datamodelId: DM_REF }),
    );
    const editor = document.querySelector<HTMLElement>('.datamodel-editor');
    expect(editor).not.toBeNull();
    await waitFor(() =>
      expect(screen.getByLabelText('JSON Schema')).toHaveProperty(
        'value',
        expect.stringContaining('$ref'),
      ),
    );
    expect((screen.getByLabelText('名称') as HTMLInputElement).value).toBe('UserRef');
    expect(editor?.querySelector('[data-field="refs"]')?.textContent).toContain(DM_USER);
    expect(screen.queryByLabelText('请求 URL')).toBeNull();
  });

  it('shows bound response status codes and body $ref in the endpoint read-only panel', async () => {
    resetMocks(v2Workspace);
    await renderApp();
    await waitFor(() => expect(screen.getByTitle('GET /users/{id} · Get user')).toBeTruthy());
    fireEvent.click(screen.getByTitle('GET /users/{id} · Get user'));
    await waitFor(
      () =>
        expect(desktopClient.responseMapLoad).toHaveBeenCalledWith({
          collectionId: COL,
          endpointId: EP_GET,
        }),
      { timeout: 5000 },
    );
    const placeholder = document.querySelector<HTMLElement>('.endpoint-placeholder');
    await waitFor(() =>
      expect(placeholder?.querySelector('[data-field="response-status"]')?.textContent).toContain(
        '200',
      ),
    );
    expect(placeholder?.querySelector('[data-field="response-status"]')?.textContent).toContain(
      '404',
    );
    expect(placeholder?.querySelector('[data-field="response-body-ref"]')?.textContent).toContain(
      DM_USER,
    );
    expect(
      placeholder
        ?.querySelector('.endpoint-placeholder-fields')
        ?.querySelectorAll('input, textarea, select, button').length,
    ).toBe(0);
    expect(placeholder?.querySelector('.endpoint-response-map')).not.toBeNull();
  });
});
