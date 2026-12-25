import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import {
  type AuthListResponse,
  type EndpointLoadResponse,
  type EndpointResponseMapDto,
  type EnvironmentListResponse,
  IPC_CONTRACT_VERSION,
  type RequestDefinition,
  type ResponseMapCreateParams,
  type ResponseMapUpdateParams,
  type WorkspaceOpenResponse,
} from './contract/generated';
import { resetResponseMapEditorSessionsForTests } from './features/collections/responseMapEditorSessions';
import { resetResponseMapWorkspaceBusForTests } from './features/collections/responseMapWorkspaceBus';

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
    responseMapLoad: vi.fn(),
    responseMapCreate: vi.fn(),
    responseMapUpdate: vi.fn(),
    responseMapDelete: vi.fn(),
  },
  createEventChannel: vi.fn(),
}));

const healthOk = {
  status: 'ready' as const,
  contractVersion: IPC_CONTRACT_VERSION,
  timestamp: '2026-12-25T00:00:00Z',
};

const COL = 'col-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
const REQ = 'req-0123456789abcdef0123456789abcdef';
const EP = 'ep-0123456789abcdef0123456789abcdef';
const DM = 'dm-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
const REV = 'rev-0123456789abcdef0123456789abcdef';
const REV2 = 'rev-1123456789abcdef0123456789abcdef';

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
  workspaceName: 'V1 Workspace',
  formatVersion: 1,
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
};

const v2Workspace: WorkspaceOpenResponse = {
  ...v1Workspace,
  workspaceId: 'ws-2',
  workspaceName: 'V2 Workspace',
  formatVersion: 2,
  endpointTrees: [
    {
      collectionId: COL,
      revision: REV,
      nodes: [
        {
          kind: 'endpoint',
          endpointId: EP,
          name: 'Get user',
          method: 'GET',
          path: '/users/{id}',
        },
      ],
    },
  ],
};

const endpointDetail: EndpointLoadResponse = {
  endpoint: {
    id: EP,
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

const boundMap: EndpointResponseMapDto = {
  endpointId: EP,
  revision: REV,
  responses: [
    {
      statusCode: [200],
      headersSchema: { type: 'null' },
      bodySchema: { type: 'object', properties: {} },
      examples: [],
    },
  ],
};

const baseAuthList: AuthListResponse = { authConfigs: [] };
const baseEnvironmentList: EnvironmentListResponse = {
  environments: [{ id: 'env-default', name: 'Default', revision: 'env-rev-1', variables: [] }],
  activeEnvironmentId: 'env-default',
};

let currentMap: EndpointResponseMapDto | null;

function resetMocks(workspace: WorkspaceOpenResponse) {
  currentMap = null;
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
    .mockResolvedValue({ collectionId: COL, datamodels: [] });
  vi.mocked(desktopClient.responseMapLoad)
    .mockReset()
    .mockImplementation(async () => {
      if (currentMap === null) {
        throw {
          code: 'RESPONSE_MAP_NOT_FOUND',
          message: 'none',
          retryable: false,
          fieldErrors: [],
        };
      }
      return currentMap;
    });
  vi.mocked(desktopClient.responseMapCreate)
    .mockReset()
    .mockImplementation(async ({ draft }: ResponseMapCreateParams) => {
      currentMap = { endpointId: EP, revision: REV, responses: draft.responses };
      return currentMap;
    });
  vi.mocked(desktopClient.responseMapUpdate)
    .mockReset()
    .mockImplementation(async ({ responseMap }: ResponseMapUpdateParams) => {
      currentMap = { ...responseMap, revision: REV2 };
      return currentMap;
    });
  vi.mocked(desktopClient.responseMapDelete)
    .mockReset()
    .mockImplementation(async () => {
      currentMap = null;
      return { collectionId: COL, endpointId: EP };
    });
  Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
}

async function renderApp() {
  render(<App />);
  await waitFor(() => expect(screen.getByText('已连接')).toBeTruthy());
}

async function openEndpoint() {
  await waitFor(() => expect(screen.getByTitle('GET /users/{id} · Get user')).toBeTruthy());
  fireEvent.click(screen.getByTitle('GET /users/{id} · Get user'));
  await waitFor(() => expect(screen.getByText('v2 端点')).toBeTruthy(), { timeout: 5000 });
}

describe('V0.2-002 S4 ResponseMap editor', () => {
  beforeEach(() => {
    resetMocks(v2Workspace);
  });

  afterEach(() => {
    cleanup();
    resetResponseMapEditorSessionsForTests();
    resetResponseMapWorkspaceBusForTests();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('creates a default response map on an unbound endpoint and shows status 200', async () => {
    await renderApp();
    await openEndpoint();
    await waitFor(() =>
      expect(screen.getByRole('button', { name: '新建多状态响应' })).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole('button', { name: '新建多状态响应' }));
    await waitFor(() =>
      expect(desktopClient.responseMapCreate).toHaveBeenCalledWith({
        collectionId: COL,
        endpointId: EP,
        draft: {
          responses: [
            {
              statusCode: [200],
              headersSchema: { type: 'null' },
              bodySchema: { type: 'object', properties: {} },
              examples: [],
            },
          ],
        },
      }),
    );
    await waitFor(() =>
      expect(
        document.querySelector('.endpoint-placeholder [data-field="response-status"]')?.textContent,
      ).toContain('200'),
    );
    expect(
      document.querySelector('.endpoint-placeholder [data-field="response-body-ref"]')?.textContent,
    ).toContain('无');
  });

  it('saves edited status, schema and examples with baseRevision', async () => {
    currentMap = { ...boundMap, responses: [...boundMap.responses] };
    await renderApp();
    await openEndpoint();
    await waitFor(() => expect(screen.getByLabelText('状态码 1')).toBeTruthy());
    fireEvent.change(screen.getByLabelText('状态码 1'), { target: { value: '200, 201' } });
    fireEvent.change(screen.getByLabelText('描述 1'), { target: { value: 'OK' } });
    fireEvent.change(screen.getByLabelText('body Schema 1'), {
      target: { value: JSON.stringify({ $ref: DM }, null, 2) },
    });
    fireEvent.change(screen.getByLabelText('示例 1'), {
      target: { value: JSON.stringify([{ label: 'one', value: { id: 'a' } }], null, 2) },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.responseMapUpdate).toHaveBeenCalled());
    const payload = vi.mocked(desktopClient.responseMapUpdate).mock.calls[0]?.[0];
    expect(payload?.collectionId).toBe(COL);
    expect(payload?.baseRevision).toBe(REV);
    expect(payload?.responseMap.responses[0]?.statusCode).toEqual([200, 201]);
    expect(payload?.responseMap.responses[0]?.headersSchema).toEqual({ type: 'null' });
    expect(payload?.responseMap.responses[0]?.bodySchema).toEqual({ $ref: DM });
    expect(payload?.responseMap.responses[0]?.examples).toEqual([
      { label: 'one', value: { id: 'a' } },
    ]);
    await waitFor(() =>
      expect(
        document.querySelector('.endpoint-placeholder [data-field="response-status"]')?.textContent,
      ).toContain('201'),
    );
  });

  it('does not call update when schema JSON is invalid and keeps the draft', async () => {
    currentMap = { ...boundMap, responses: [...boundMap.responses] };
    await renderApp();
    await openEndpoint();
    await waitFor(() => expect(screen.getByLabelText('body Schema 1')).toBeTruthy());
    fireEvent.change(screen.getByLabelText('body Schema 1'), { target: { value: '{' } });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(screen.getByText('body Schema 必须是合法的 JSON 对象或 null。')).toBeTruthy(),
    );
    expect(desktopClient.responseMapUpdate).not.toHaveBeenCalled();
    expect((screen.getByLabelText('body Schema 1') as HTMLTextAreaElement).value).toBe('{');
  });

  it('keeps the draft on SAVE_CONFLICT and reloads only after confirmation', async () => {
    currentMap = { ...boundMap, responses: [...boundMap.responses] };
    vi.mocked(desktopClient.responseMapUpdate).mockRejectedValueOnce({
      code: 'SAVE_CONFLICT',
      message: 'conflict',
      retryable: false,
      fieldErrors: [],
      details: { currentRevision: REV2 },
    });
    await renderApp();
    await openEndpoint();
    await waitFor(() => expect(screen.getByLabelText('状态码 1')).toBeTruthy());
    fireEvent.change(screen.getByLabelText('状态码 1'), { target: { value: '204' } });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(
        screen.getByText('保存冲突：多状态响应已被其他变更修改，当前草稿未保存。'),
      ).toBeTruthy(),
    );
    expect((screen.getByLabelText('状态码 1') as HTMLInputElement).value).toBe('204');
    fireEvent.click(screen.getByRole('button', { name: '重新加载最新版本' }));
    expect(screen.getByRole('alertdialog')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '保留草稿（取消重新加载）' }));
    expect((screen.getByLabelText('状态码 1') as HTMLInputElement).value).toBe('204');
    fireEvent.click(screen.getByRole('button', { name: '重新加载最新版本' }));
    fireEvent.click(screen.getByRole('button', { name: '确认重新加载（丢弃草稿）' }));
    await waitFor(() =>
      expect((screen.getByLabelText('状态码 1') as HTMLInputElement).value).toBe('200'),
    );
  });

  it('deletes after confirmation and returns to the unbound empty state', async () => {
    currentMap = { ...boundMap, responses: [...boundMap.responses] };
    await renderApp();
    await openEndpoint();
    await waitFor(() =>
      expect(screen.getByRole('button', { name: '删除多状态响应' })).toBeTruthy(),
    );
    fireEvent.click(screen.getByRole('button', { name: '删除多状态响应' }));
    fireEvent.click(screen.getByRole('button', { name: '取消删除' }));
    expect(desktopClient.responseMapDelete).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: '删除多状态响应' }));
    fireEvent.click(screen.getByRole('button', { name: '确认删除多状态响应' }));
    await waitFor(() =>
      expect(desktopClient.responseMapDelete).toHaveBeenCalledWith({
        collectionId: COL,
        endpointId: EP,
        baseRevision: REV,
      }),
    );
    await waitFor(() => expect(screen.getByText('未绑定多状态响应')).toBeTruthy());
  });

  it('shows save errors for illegal $ref, unknown targets and overlapping status codes', async () => {
    currentMap = { ...boundMap, responses: [...boundMap.responses] };
    await renderApp();
    await openEndpoint();
    await waitFor(() => expect(screen.getByLabelText('body Schema 1')).toBeTruthy());

    vi.mocked(desktopClient.responseMapUpdate).mockRejectedValueOnce({
      code: 'INVALID_INPUT',
      message: 'bad ref',
      retryable: false,
      fieldErrors: [{ field: 'responses[0].bodySchema.$ref', message: 'must be dm-<32hex>' }],
      details: null,
    });
    fireEvent.change(screen.getByLabelText('body Schema 1'), {
      target: { value: JSON.stringify({ $ref: 'https://example.test/x' }, null, 2) },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(screen.getByText(/bodySchema.\$ref|must be dm/)).toBeTruthy());

    vi.mocked(desktopClient.responseMapUpdate).mockRejectedValueOnce({
      code: 'STORAGE_ERROR',
      message: 'JSON Schema $ref target was not found',
      retryable: false,
      fieldErrors: [],
      details: null,
    });
    fireEvent.change(screen.getByLabelText('body Schema 1'), {
      target: {
        value: JSON.stringify({ $ref: 'dm-dddddddddddddddddddddddddddddddd' }, null, 2),
      },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(screen.getByText(/target was not found|多状态响应保存失败/)).toBeTruthy(),
    );

    vi.mocked(desktopClient.responseMapUpdate).mockRejectedValueOnce({
      code: 'INVALID_INPUT',
      message: 'Status code must not overlap across response entries',
      retryable: false,
      fieldErrors: [],
      details: null,
    });
    fireEvent.click(screen.getByRole('button', { name: '添加响应' }));
    fireEvent.change(screen.getByLabelText('状态码 2'), { target: { value: '200' } });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(screen.getByText(/must not overlap|多状态响应保存失败/)).toBeTruthy(),
    );
    expect((screen.getByLabelText('状态码 2') as HTMLInputElement).value).toBe('200');
  });

  it('keeps an unsaved ResponseMap draft after switching tabs', async () => {
    currentMap = { ...boundMap, responses: [...boundMap.responses] };
    await renderApp();
    await openEndpoint();
    await waitFor(() => expect(screen.getByLabelText('状态码 1')).toBeTruthy());
    fireEvent.change(screen.getByLabelText('状态码 1'), { target: { value: '418' } });
    const tabs = screen.getAllByRole('tab');
    fireEvent.click(tabs[0] as HTMLElement);
    await waitFor(() => expect(screen.queryByLabelText('状态码 1')).toBeNull());
    fireEvent.click(screen.getByRole('tab', { name: /Get user/ }));
    await waitFor(() =>
      expect((screen.getByLabelText('状态码 1') as HTMLInputElement).value).toBe('418'),
    );
  });

  it('does not show a ResponseMap write entry in a v1 workspace', async () => {
    resetMocks(v1Workspace);
    await renderApp();
    expect(screen.queryByRole('button', { name: '新建多状态响应' })).toBeNull();
    expect(document.querySelector('.endpoint-placeholder')).toBeNull();
    expect(document.querySelector('.endpoint-response-map')).toBeNull();
  });
});
