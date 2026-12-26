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
  type ResponseMapValidateResponse,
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
    responseMapValidate: vi.fn(),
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
      headersSchema: {
        type: 'object',
        properties: { 'x-trace-id': { type: 'string', pattern: '^[a-z0-9-]+$' } },
        required: ['x-trace-id'],
        additionalProperties: false,
      },
      bodySchema: {
        type: 'object',
        properties: { id: { type: 'string' } },
        required: ['id'],
        additionalProperties: false,
      },
      examples: [],
    },
  ],
};

const baseAuthList: AuthListResponse = { authConfigs: [] };
const baseEnvironmentList: EnvironmentListResponse = {
  environments: [{ id: 'env-default', name: 'Default', revision: 'env-rev-1', variables: [] }],
  activeEnvironmentId: 'env-default',
};

const passedResult: ResponseMapValidateResponse = {
  passed: true,
  statusCode: 200,
  matchedEntryIndex: 0,
  issues: [],
};

const failedResult: ResponseMapValidateResponse = {
  passed: false,
  statusCode: 200,
  matchedEntryIndex: 0,
  issues: [
    { target: 'headers', path: 'headers.extra', message: 'Additional property is not allowed' },
    { target: 'body', path: 'body.id', message: 'Expected string, got number' },
  ],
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
  vi.mocked(desktopClient.responseMapCreate).mockReset();
  vi.mocked(desktopClient.responseMapUpdate)
    .mockReset()
    .mockImplementation(async ({ responseMap }) => {
      currentMap = { ...responseMap, revision: REV2 };
      return currentMap;
    });
  vi.mocked(desktopClient.responseMapDelete).mockReset();
  vi.mocked(desktopClient.responseMapValidate).mockReset().mockResolvedValue(passedResult);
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

function validationPanel(): HTMLElement {
  const panel = document.querySelector<HTMLElement>('.response-validation');
  if (panel === null) throw new Error('missing response validation panel');
  return panel;
}

function submitValidation() {
  fireEvent.click(screen.getByRole('button', { name: '校验响应' }));
}

describe('V0.2-002 S5 response validation', () => {
  beforeEach(() => {
    resetMocks(v2Workspace);
  });

  afterEach(() => {
    cleanup();
    resetResponseMapEditorSessionsForTests();
    resetResponseMapWorkspaceBusForTests();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('validates a manual passing response against the bound ResponseMap without writes', async () => {
    currentMap = { ...boundMap, responses: [...boundMap.responses] };
    await renderApp();
    await openEndpoint();
    await waitFor(() => expect(validationPanel()).toBeTruthy());
    fireEvent.change(screen.getByLabelText('响应 Headers (JSON)'), {
      target: { value: '{"x-trace-id":"trace-1"}' },
    });
    fireEvent.change(screen.getByLabelText('响应 Body (JSON)'), {
      target: { value: '{"id":"u1"}' },
    });
    submitValidation();
    await waitFor(() =>
      expect(desktopClient.responseMapValidate).toHaveBeenCalledWith({
        collectionId: COL,
        endpointId: EP,
        statusCode: 200,
        headersJson: '{"x-trace-id":"trace-1"}',
        bodyJson: '{"id":"u1"}',
      }),
    );
    await waitFor(() =>
      expect(
        validationPanel().querySelector('[data-validation-result="passed"]')?.textContent,
      ).toContain('校验通过'),
    );
    expect(
      validationPanel().querySelector('[data-validation-result="passed"]')?.textContent,
    ).toContain('HTTP 200');
    expect(desktopClient.responseMapCreate).not.toHaveBeenCalled();
    expect(desktopClient.responseMapUpdate).not.toHaveBeenCalled();
    expect(desktopClient.responseMapDelete).not.toHaveBeenCalled();
  });

  it('shows failure field paths returned by the command', async () => {
    currentMap = { ...boundMap, responses: [...boundMap.responses] };
    vi.mocked(desktopClient.responseMapValidate).mockResolvedValueOnce(failedResult);
    await renderApp();
    await openEndpoint();
    await waitFor(() => expect(validationPanel()).toBeTruthy());
    submitValidation();
    await waitFor(() =>
      expect(
        validationPanel().querySelector('[data-validation-result="failed"]')?.textContent,
      ).toContain('校验失败'),
    );
    expect(
      validationPanel().querySelector('[data-issue-path="headers.extra"]')?.textContent,
    ).toContain('Additional property is not allowed');
    expect(validationPanel().querySelector('[data-issue-path="body.id"]')?.textContent).toContain(
      'Expected string, got number',
    );
  });

  it('rejects an invalid manual status before calling the command', async () => {
    currentMap = { ...boundMap, responses: [...boundMap.responses] };
    await renderApp();
    await openEndpoint();
    await waitFor(() => expect(validationPanel()).toBeTruthy());
    fireEvent.change(screen.getByLabelText('响应状态码'), { target: { value: '700' } });
    submitValidation();
    await waitFor(() =>
      expect(
        validationPanel().querySelector('[data-validation-result="failed"]')?.textContent,
      ).toContain('状态码必须是 1–599 的整数'),
    );
    expect(desktopClient.responseMapValidate).not.toHaveBeenCalled();
  });

  it('renders no validation entry when the endpoint has no ResponseMap', async () => {
    await renderApp();
    await openEndpoint();
    await waitFor(() =>
      expect(screen.getByRole('button', { name: '新建多状态响应' })).toBeTruthy(),
    );
    expect(document.querySelector('.response-validation')).toBeNull();
    expect(screen.queryByRole('button', { name: '校验响应' })).toBeNull();
  });

  it('does not render validation entry in a v1 workspace', async () => {
    resetMocks(v1Workspace);
    await renderApp();
    expect(document.querySelector('.response-validation')).toBeNull();
    expect(screen.queryByRole('button', { name: '校验响应' })).toBeNull();
  });

  it('disables validation and clears the previous result while the draft is dirty', async () => {
    currentMap = { ...boundMap, responses: [...boundMap.responses] };
    await renderApp();
    await openEndpoint();
    await waitFor(() => expect(validationPanel()).toBeTruthy());
    submitValidation();
    await waitFor(() =>
      expect(validationPanel().querySelector('[data-validation-result="passed"]')).not.toBeNull(),
    );
    fireEvent.change(screen.getByLabelText('状态码 1'), { target: { value: '204' } });
    await waitFor(() => {
      expect(validationPanel().dataset.responseValidation).toBe('disabled');
      expect((screen.getByRole('button', { name: '校验响应' }) as HTMLButtonElement).disabled).toBe(
        true,
      );
      expect(validationPanel().querySelector('[data-validation-result]')).toBeNull();
    });
    expect(validationPanel().textContent).toContain('请先保存后再校验');
  });

  it('shows a readable command error and clears it on remount after save', async () => {
    currentMap = { ...boundMap, responses: [...boundMap.responses] };
    vi.mocked(desktopClient.responseMapValidate).mockRejectedValueOnce({
      code: 'STORAGE_ERROR',
      message: 'response map is unreadable',
      retryable: false,
      fieldErrors: [],
    });
    await renderApp();
    await openEndpoint();
    await waitFor(() => expect(validationPanel()).toBeTruthy());
    submitValidation();
    await waitFor(() =>
      expect(
        validationPanel().querySelector('[data-validation-result="error"]')?.textContent,
      ).toContain('response map is unreadable'),
    );
    vi.mocked(desktopClient.responseMapValidate).mockResolvedValue(passedResult);
    fireEvent.change(screen.getByLabelText('状态码 1'), { target: { value: '200, 201' } });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.responseMapUpdate).toHaveBeenCalled());
    await waitFor(() =>
      expect((screen.getByRole('button', { name: '校验响应' }) as HTMLButtonElement).disabled).toBe(
        false,
      ),
    );
    expect(validationPanel().querySelector('[data-validation-result]')).toBeNull();
  });
});
