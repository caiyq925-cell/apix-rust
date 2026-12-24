import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import {
  type ApiError,
  type EnvironmentListResponse,
  type ExecuteResponse,
  type RequestDefinition,
  type RequestDraft,
  type SavedExample,
  type SavedExampleListResponse,
  type SavedExampleRequest,
  type SavedExampleResponse,
  type SavedExampleSummary,
  type WorkspaceOpenResponse,
  IPC_CONTRACT_VERSION,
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
  },
  createEventChannel: vi.fn(),
}));

const timestamp = '2026-12-21T00:00:00Z';
const REQUEST_ID = 'req-1';
const OTHER_REQUEST_ID = 'req-2';

const healthOk = {
  status: 'ready' as const,
  contractVersion: IPC_CONTRACT_VERSION,
  timestamp,
};

const emptyEnvironments: EnvironmentListResponse = {
  environments: [],
  activeEnvironmentId: null,
};

function definition(overrides: Partial<RequestDefinition> = {}): RequestDefinition {
  return {
    formatVersion: 1,
    id: REQUEST_ID,
    revision: 'rev-1',
    name: 'Login',
    method: 'GET',
    url: 'http://127.0.0.1:8787/ok',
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
    ...overrides,
    variables: overrides.variables ?? [],
  };
}

const baseDefinition = definition();

function workspaceWith(requests: RequestDefinition[]): WorkspaceOpenResponse {
  const summaries = requests.map((request) => ({
    id: request.id,
    name: request.name,
    method: request.method,
    url: request.url,
    revision: request.revision,
  }));
  const collections = new Map<string, string[]>();
  for (const request of requests) {
    const key = request.id === REQUEST_ID ? 'col-default' : 'col-default';
    const list = collections.get(key) ?? [];
    list.push(request.id);
    collections.set(key, list);
  }
  return {
    workspaceId: 'ws-1',
    workspaceName: 'Local Workspace',
    formatVersion: 1,
    collections: [
      {
        id: 'col-default',
        name: 'Default',
        revision: 'rev-col-1',
        nodes: requests.map((request) => ({ kind: 'request' as const, requestId: request.id })),
        requestIds: requests.map((request) => request.id),
      },
    ],
    requests: summaries,
  };
}

const baseWorkspace = workspaceWith([baseDefinition]);

const exampleRequestSnapshot: SavedExampleRequest = {
  method: 'POST',
  url: 'http://127.0.0.1:8787/login',
  query: [{ key: 'q', value: '1', enabled: true }],
  headers: [{ key: 'Accept', value: 'application/json', enabled: true }],
  bodyKind: 'json',
  body: '{"user":"demo"}',
  formFields: [],
  preRequestScript: null,
  postResponseScript: null,
  timeoutMs: '5000',
  authRef: null,
  pathParams: [],
  multipartFields: [],
  bodyFileName: null,
  graphqlVariables: '',
  graphqlOperationName: null,
  variables: [],
};

function savedResponse(overrides: Partial<SavedExampleResponse> = {}): SavedExampleResponse {
  return {
    status: 200,
    headers: [
      { key: 'Content-Type', value: 'application/json' },
      { key: 'Set-Cookie', value: '[REDACTED]' },
    ],
    body: '{"ok":true,"userId":1001}',
    bodyTruncated: false,
    bodyInvalidUtf8: false,
    bodyBytes: '42',
    durationMs: '8',
    ...overrides,
  };
}

function savedExample(overrides: Partial<SavedExample> = {}): SavedExample {
  return {
    formatVersion: 1,
    id: 'ex-00000000000000000000000000000001',
    requestId: REQUEST_ID,
    revision: 'rev-ex-1',
    order: 1,
    name: 'Login success',
    request: exampleRequestSnapshot,
    response: null,
    ...overrides,
  };
}

function summaryFrom(example: SavedExample): SavedExampleSummary {
  return {
    id: example.id,
    requestId: example.requestId,
    name: example.name,
    revision: example.revision,
    order: example.order,
    responseStatus: example.response?.status ?? null,
  };
}

function apiError(
  code: string,
  message = 'error',
  fieldErrors: ApiError['fieldErrors'] = [],
): ApiError {
  return { code, message, retryable: false, fieldErrors, details: null };
}

function toastElement(key: string): HTMLElement | null {
  const element = document.querySelector(`.toast[data-toast-key="${key}"]`);
  return element instanceof HTMLElement ? element : null;
}

async function flushMicrotasks(rounds = 12): Promise<void> {
  for (let index = 0; index < rounds; index += 1) {
    await act(async () => {
      await Promise.resolve();
    });
  }
}

async function renderLoaded(url = baseDefinition.url) {
  render(<App />);
  await waitFor(() =>
    expect(document.querySelector('.status-health')?.textContent).toContain('已连接'),
  );
  await waitFor(() =>
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(url),
  );
}

function examplesButton(): HTMLButtonElement {
  return screen.getByRole('button', { name: '用例' }) as HTMLButtonElement;
}

async function openExamplesPanel(): Promise<HTMLElement> {
  if (screen.queryByRole('dialog', { name: '保存的用例' }) === null) {
    fireEvent.click(examplesButton());
  }
  return screen.findByRole('dialog', { name: '保存的用例' });
}

function exampleRow(exampleId: string): HTMLElement {
  const row = document.querySelector(`.example-item[data-example-id="${exampleId}"]`);
  if (!(row instanceof HTMLElement)) throw new Error(`missing example row: ${exampleId}`);
  return row;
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

function resetClient() {
  vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
  vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(baseWorkspace);
  vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
  vi.mocked(desktopClient.requestSave)
    .mockReset()
    .mockImplementation(({ draft }) =>
      Promise.resolve(
        definition({
          id: draft.id ?? REQUEST_ID,
          revision: draft.baseRevision ? 'rev-2' : 'rev-1',
          name: draft.name,
          method: draft.method,
          url: draft.url,
          query: draft.query,
          headers: draft.headers,
          bodyKind: draft.bodyKind,
          body: draft.body,
          formFields: draft.formFields,
          preRequestScript: draft.preRequestScript,
          postResponseScript: draft.postResponseScript,
          timeoutMs: draft.timeoutMs,
          authRef: draft.authRef,
          pathParams: [],
          multipartFields: [],
          bodyFileName: null,
          graphqlVariables: '',
          graphqlOperationName: null,
        }),
      ),
    );
  vi.mocked(desktopClient.requestExecute).mockReset().mockResolvedValue({ executionId: 'exec-1' });
  vi.mocked(desktopClient.requestCancel).mockReset().mockResolvedValue({
    executionId: 'exec-1',
    outcome: 'requested',
  });
  vi.mocked(desktopClient.historyList)
    .mockReset()
    .mockResolvedValue({ items: [], nextCursor: null });
  vi.mocked(desktopClient.executionReadBody).mockReset();
  vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.environmentCreate).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.environmentUpdate).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.environmentDelete).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.environmentSetActive).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.environmentSetSecret).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.environmentClearSecret).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.authList).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.authCreate).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.authUpdate).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.authDelete).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.authSetSecret).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.authClearSecret).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.collectionCreate).mockReset();
  vi.mocked(desktopClient.collectionUpdate).mockReset();
  vi.mocked(desktopClient.collectionDelete).mockReset();
  vi.mocked(desktopClient.folderCreate).mockReset();
  vi.mocked(desktopClient.folderUpdate).mockReset();
  vi.mocked(desktopClient.folderDelete).mockReset();
  vi.mocked(desktopClient.treeMove).mockReset();
  vi.mocked(desktopClient.requestDelete).mockReset();
  vi.mocked(desktopClient.exampleList)
    .mockReset()
    .mockResolvedValue({ requestId: REQUEST_ID, examples: [] });
  vi.mocked(desktopClient.exampleLoad).mockReset();
  vi.mocked(desktopClient.exampleSave).mockReset();
  vi.mocked(desktopClient.exampleDelete).mockReset();
}

function mockCompletedExecution(options: {
  executionId?: string;
  status?: number;
  preview?: string;
  truncated?: boolean;
  invalidUtf8?: boolean;
  durationMs?: string;
  bodySizeBytes?: string;
  headers?: { key: string; value: string; enabled: boolean }[];
}) {
  const executionId = options.executionId ?? 'exec-1';
  vi.mocked(desktopClient.requestExecute).mockImplementationOnce((_params, onEvent) => {
    const base = { executionId, timestamp };
    onEvent({ ...base, type: 'started', sequence: '1' });
    onEvent({
      ...base,
      type: 'responseMetadata',
      sequence: '2',
      statusCode: options.status ?? 200,
      headers: options.headers ?? [
        { key: 'Content-Type', value: 'application/json', enabled: true },
      ],
    });
    onEvent({
      ...base,
      type: 'preview',
      sequence: '3',
      text: options.preview ?? '{"ok":true}',
      truncated: options.truncated ?? false,
      invalidUtf8: options.invalidUtf8 ?? false,
    });
    onEvent({
      ...base,
      type: 'completed',
      sequence: '4',
      statusCode: options.status ?? 200,
      durationMs: options.durationMs ?? '8',
      bodySizeBytes: options.bodySizeBytes ?? '42',
      previewTruncated: options.truncated ?? false,
      previewInvalidUtf8: options.invalidUtf8 ?? false,
    });
    return Promise.resolve<ExecuteResponse>({ executionId });
  });
}

describe('V0.1-006 saved examples', () => {
  beforeEach(() => {
    resetClient();
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: {},
    });
    window.localStorage.removeItem('apix.tree.collapsed');
    window.localStorage.removeItem('apix.workbench.splitRatio');
  });

  afterEach(() => {
    cleanup();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
    window.localStorage.removeItem('apix.tree.collapsed');
    window.localStorage.removeItem('apix.workbench.splitRatio');
  });

  it('opens and closes the panel with Esc/close, returns focus, shows empty state and disables unsaved drafts', async () => {
    await renderLoaded();
    await waitFor(() => expect(desktopClient.exampleList).toHaveBeenCalled());
    const trigger = examplesButton();
    expect(trigger.disabled).toBe(false);

    // Opening the examples panel closes the environment panel.
    fireEvent.click(screen.getByRole('button', { name: '新建环境' }));
    expect(screen.getByRole('dialog', { name: '环境与变量' })).toBeTruthy();
    fireEvent.click(trigger);
    const panel = await screen.findByRole('dialog', { name: '保存的用例' });
    expect(screen.queryByRole('dialog', { name: '环境与变量' })).toBeNull();
    expect(within(panel).getByText('尚无保存的用例')).toBeTruthy();
    expect(trigger.getAttribute('aria-expanded')).toBe('true');

    fireEvent.keyDown(panel, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('dialog', { name: '保存的用例' })).toBeNull());
    expect(document.activeElement).toBe(trigger);

    fireEvent.click(trigger);
    const reopened = await screen.findByRole('dialog', { name: '保存的用例' });
    fireEvent.click(within(reopened).getByRole('button', { name: '关闭用例面板' }));
    await waitFor(() => expect(screen.queryByRole('dialog', { name: '保存的用例' })).toBeNull());
    expect(document.activeElement).toBe(trigger);

    // Opening the examples panel also closes the authentication panel.
    fireEvent.click(screen.getByRole('button', { name: '管理认证' }));
    expect(screen.getByRole('dialog', { name: '认证配置' })).toBeTruthy();
    fireEvent.click(trigger);
    const authClosedPanel = await screen.findByRole('dialog', { name: '保存的用例' });
    expect(screen.queryByRole('dialog', { name: '认证配置' })).toBeNull();
    fireEvent.click(within(authClosedPanel).getByRole('button', { name: '关闭用例面板' }));
    await waitFor(() => expect(screen.queryByRole('dialog', { name: '保存的用例' })).toBeNull());
    expect(document.activeElement).toBe(trigger);

    // New unsaved draft: button is disabled and explains why.
    fireEvent.click(screen.getByRole('button', { name: '新建标签页' }));
    await waitFor(() => expect(examplesButton().disabled).toBe(true));
    expect(examplesButton().getAttribute('title')).toBe('请先保存请求后再管理用例');
  });

  it('ignores stale example list responses after switching requests', async () => {
    const defB = definition({
      id: OTHER_REQUEST_ID,
      revision: 'rev-b-1',
      name: 'Second',
      url: 'http://127.0.0.1:8787/second',
    });
    const workspace = workspaceWith([baseDefinition, defB]);
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(workspace);
    vi.mocked(desktopClient.requestLoad).mockImplementation(({ requestId }) =>
      Promise.resolve(requestId === REQUEST_ID ? baseDefinition : defB),
    );
    const listA = deferred<SavedExampleListResponse>();
    const listB = deferred<SavedExampleListResponse>();
    vi.mocked(desktopClient.exampleList).mockImplementation(({ requestId }) =>
      requestId === REQUEST_ID ? listA.promise : listB.promise,
    );
    const exampleA = savedExample({
      id: 'ex-0000000000000000000000000000000a',
      name: 'Example A',
      request: { ...exampleRequestSnapshot, url: 'http://127.0.0.1:8787/a' },
    });
    const exampleB = savedExample({
      id: 'ex-0000000000000000000000000000000b',
      name: 'Example B',
      requestId: OTHER_REQUEST_ID,
      request: { ...exampleRequestSnapshot, url: 'http://127.0.0.1:8787/b' },
    });
    vi.mocked(desktopClient.exampleLoad).mockImplementation(({ exampleId }) =>
      Promise.resolve(exampleId === exampleA.id ? exampleA : exampleB),
    );

    await renderLoaded();
    await waitFor(() =>
      expect(desktopClient.exampleList).toHaveBeenCalledWith({ requestId: REQUEST_ID }),
    );
    fireEvent.click(screen.getByRole('button', { name: /Second/ }));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/second',
      ),
    );
    await waitFor(() =>
      expect(desktopClient.exampleList).toHaveBeenCalledWith({ requestId: OTHER_REQUEST_ID }),
    );

    listB.resolve({ requestId: OTHER_REQUEST_ID, examples: [summaryFrom(exampleB)] });
    const panel = await openExamplesPanel();
    await waitFor(() => expect(within(panel).getByText('Example B')).toBeTruthy());
    expect(within(panel).getByText(/Example B/)).toBeTruthy();

    // Stale response for the previous request must not replace the new list.
    listA.resolve({ requestId: REQUEST_ID, examples: [summaryFrom(exampleA)] });
    await flushMicrotasks();
    expect(within(panel).queryByText('Example A')).toBeNull();
    expect(within(panel).getByText('Example B')).toBeTruthy();
    expect(examplesButton().textContent).toContain('(1)');
  });

  it('creates an example from the draft with a focus-managed name dialog and validates names', async () => {
    let list: SavedExampleListResponse = { requestId: REQUEST_ID, examples: [] };
    vi.mocked(desktopClient.exampleList).mockImplementation(() => Promise.resolve(list));
    const created = savedExample({
      id: 'ex-00000000000000000000000000000011',
      name: 'New case',
      request: {
        ...exampleRequestSnapshot,
        method: 'GET',
        url: 'http://127.0.0.1:8787/draft',
        query: [],
        bodyKind: 'none',
        body: '',
      },
    });
    vi.mocked(desktopClient.exampleSave).mockImplementation(({ draft }) => {
      expect(draft.id).toBeNull();
      expect(draft.baseRevision).toBeNull();
      expect(draft.requestId).toBe(REQUEST_ID);
      expect(draft.name).toBe('New case');
      expect(draft.request.method).toBe('GET');
      expect(draft.request.url).toBe('http://127.0.0.1:8787/draft');
      expect(draft.response).toBeNull();
      list = { requestId: REQUEST_ID, examples: [summaryFrom(created)] };
      return Promise.resolve(created);
    });

    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/draft' },
    });
    const panel = await openExamplesPanel();
    const createTrigger = within(panel).getByRole('button', { name: '保存当前草稿为用例' });
    fireEvent.click(createTrigger);
    const dialog = await screen.findByRole('dialog', { name: '保存为用例' });
    const input = within(dialog).getByLabelText('用例名称') as HTMLInputElement;
    await waitFor(() => expect(document.activeElement).toBe(input));

    // Trimmed empty name is intercepted locally.
    fireEvent.change(input, { target: { value: '   ' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '保存' }));
    await waitFor(() => expect(toastElement('example')?.textContent).toContain('用例名称不能为空'));
    expect(desktopClient.exampleSave).not.toHaveBeenCalled();
    expect(screen.getByRole('dialog', { name: '保存为用例' })).toBeTruthy();

    fireEvent.change(input, { target: { value: '  New case  ' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.exampleSave).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(screen.queryByRole('dialog', { name: '保存为用例' })).toBeNull());
    expect(toastElement('example')?.textContent).toContain('用例已保存');
    await waitFor(() => expect(within(panel).getByText('New case')).toBeTruthy());
    expect(within(panel).getByTitle('GET http://127.0.0.1:8787/draft')).toBeTruthy();

    // Backend validation failure keeps the dialog open with the input intact.
    vi.mocked(desktopClient.exampleSave).mockRejectedValueOnce(
      apiError('INVALID_INPUT', 'Saved example validation failed', [
        { field: 'name', message: 'Name must be 1-128 bytes after trimming whitespace' },
      ]),
    );
    fireEvent.click(within(panel).getByRole('button', { name: '保存当前草稿为用例' }));
    const dialog2 = await screen.findByRole('dialog', { name: '保存为用例' });
    const input2 = within(dialog2).getByLabelText('用例名称') as HTMLInputElement;
    fireEvent.change(input2, { target: { value: 'Bad name' } });
    fireEvent.click(within(dialog2).getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(toastElement('example')?.textContent).toContain('名称需为 1-128 字节'),
    );
    expect(screen.getByRole('dialog', { name: '保存为用例' })).toBeTruthy();
    expect((within(dialog2).getByLabelText('用例名称') as HTMLInputElement).value).toBe('Bad name');
    expect(within(dialog2).getByLabelText('用例名称').getAttribute('aria-invalid')).toBe('true');
    fireEvent.keyDown(dialog2, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('dialog', { name: '保存为用例' })).toBeNull());
    expect(document.activeElement).toBe(
      within(panel).getByRole('button', { name: '保存当前草稿为用例' }),
    );
  });

  it('renames via load/save, handles conflict without swallowing input, and copies at the end of the order', async () => {
    const ex1 = savedExample({
      response: savedResponse(),
      revision: 'rev-ex-1',
    });
    const ex2 = savedExample({
      id: 'ex-00000000000000000000000000000002',
      name: 'No response',
      revision: 'rev-ex-2',
      order: 2,
      response: null,
    });
    let list: SavedExampleListResponse = {
      requestId: REQUEST_ID,
      examples: [summaryFrom(ex1), summaryFrom(ex2)],
    };
    vi.mocked(desktopClient.exampleList).mockImplementation(() => Promise.resolve(list));
    vi.mocked(desktopClient.exampleLoad).mockImplementation(({ exampleId }) =>
      Promise.resolve(exampleId === ex1.id ? ex1 : ex2),
    );

    await renderLoaded();
    const panel = await openExamplesPanel();
    await waitFor(() => expect(within(panel).getByText('Login success')).toBeTruthy());

    // Rename preserves loaded request/response/order and baseRevision.
    const renameTrigger = within(exampleRow(ex1.id)).getByRole('button', {
      name: '重命名 Login success',
    });
    fireEvent.click(renameTrigger);
    const dialog = await screen.findByRole('dialog', { name: '重命名用例' });
    const input = within(dialog).getByLabelText('用例名称') as HTMLInputElement;
    expect(input.value).toBe('Login success');
    fireEvent.change(input, { target: { value: 'Renamed' } });
    const renamed = { ...ex1, name: 'Renamed', revision: 'rev-ex-1b' };
    vi.mocked(desktopClient.exampleSave).mockImplementationOnce(({ draft }) => {
      expect(draft.id).toBe(ex1.id);
      expect(draft.baseRevision).toBe(ex1.revision);
      expect(draft.name).toBe('Renamed');
      expect(draft.request).toEqual(ex1.request);
      expect(draft.response).toEqual(ex1.response);
      list = { requestId: REQUEST_ID, examples: [summaryFrom(renamed), summaryFrom(ex2)] };
      return Promise.resolve(renamed);
    });
    fireEvent.click(within(dialog).getByRole('button', { name: '保存' }));
    await waitFor(() => expect(screen.queryByRole('dialog', { name: '重命名用例' })).toBeNull());
    await waitFor(() => expect(toastElement('example')?.textContent).toContain('用例已重命名'));
    await waitFor(() => expect(within(panel).getByText('Renamed')).toBeTruthy());

    // Conflict keeps the dialog input and refreshes the list.
    vi.mocked(desktopClient.exampleLoad).mockImplementation(({ exampleId }) =>
      Promise.resolve(exampleId === ex1.id ? renamed : ex2),
    );
    vi.mocked(desktopClient.exampleSave).mockRejectedValueOnce(
      apiError('SAVE_CONFLICT', 'conflict'),
    );
    fireEvent.click(within(exampleRow(ex1.id)).getByRole('button', { name: '重命名 Renamed' }));
    const conflictDialog = await screen.findByRole('dialog', { name: '重命名用例' });
    const conflictInput = within(conflictDialog).getByLabelText('用例名称') as HTMLInputElement;
    fireEvent.change(conflictInput, { target: { value: 'Conflict name' } });
    const listCallsBefore = vi.mocked(desktopClient.exampleList).mock.calls.length;
    fireEvent.click(within(conflictDialog).getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(toastElement('example')?.textContent).toContain(
        '保存冲突：用例已被其他变更修改，请刷新后重试。',
      ),
    );
    expect(screen.getByRole('dialog', { name: '重命名用例' })).toBeTruthy();
    expect((within(conflictDialog).getByLabelText('用例名称') as HTMLInputElement).value).toBe(
      'Conflict name',
    );
    await waitFor(() =>
      expect(vi.mocked(desktopClient.exampleList).mock.calls.length).toBeGreaterThan(
        listCallsBefore,
      ),
    );
    fireEvent.keyDown(conflictDialog, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('dialog', { name: '重命名用例' })).toBeNull());
    expect(document.activeElement).toBe(
      within(exampleRow(ex1.id)).getByRole('button', { name: '重命名 Renamed' }),
    );

    // Copy reads the full example and saves a new one with id=null, baseRevision=null.
    const copied = savedExample({
      id: 'ex-00000000000000000000000000000003',
      name: 'Renamed (副本)',
      revision: 'rev-ex-3',
      order: 3,
      response: renamed.response,
    });
    vi.mocked(desktopClient.exampleSave).mockImplementationOnce(({ draft }) => {
      expect(draft.id).toBeNull();
      expect(draft.baseRevision).toBeNull();
      expect(draft.name).toBe('Renamed (副本)');
      expect(draft.request).toEqual(renamed.request);
      expect(draft.response).toEqual(renamed.response);
      list = {
        requestId: REQUEST_ID,
        examples: [summaryFrom(renamed), summaryFrom(ex2), summaryFrom(copied)],
      };
      return Promise.resolve(copied);
    });
    fireEvent.click(within(exampleRow(ex1.id)).getByRole('button', { name: '复制 Renamed' }));
    await waitFor(() => expect(toastElement('example')?.textContent).toContain('用例已复制'));
    await waitFor(() => expect(within(panel).getByText('Renamed (副本)')).toBeTruthy());
    expect(within(exampleRow(copied.id)).getByText('200')).toBeTruthy();
  });

  it('deletes with a safe-default confirmation toast, keeps drafts, and shows the empty state', async () => {
    const ex1 = savedExample();
    let list: SavedExampleListResponse = { requestId: REQUEST_ID, examples: [summaryFrom(ex1)] };
    vi.mocked(desktopClient.exampleList).mockImplementation(() => Promise.resolve(list));
    vi.mocked(desktopClient.exampleLoad).mockResolvedValue(ex1);
    vi.mocked(desktopClient.exampleDelete).mockImplementation(() => {
      list = { requestId: REQUEST_ID, examples: [] };
      return Promise.resolve(list);
    });

    await renderLoaded();
    // Dirty the draft to prove deleting an example never drops user edits.
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/unsaved' },
    });
    const panel = await openExamplesPanel();
    await waitFor(() => expect(within(panel).getByText('Login success')).toBeTruthy());
    const deleteTrigger = within(exampleRow(ex1.id)).getByRole('button', {
      name: '删除 Login success',
    });
    fireEvent.click(deleteTrigger);
    const confirm = await screen.findByRole('alertdialog');
    expect(confirm.getAttribute('data-toast-key')).toBe('example-confirm');
    expect(confirm.textContent).toContain('确认删除此用例？基础请求不会被删除。');
    const cancel = within(confirm).getByRole('button', { name: '取消删除' });
    const accept = within(confirm).getByRole('button', { name: '确认删除用例' });
    await waitFor(() => expect(document.activeElement).toBe(cancel));
    expect(desktopClient.exampleDelete).not.toHaveBeenCalled();

    fireEvent.keyDown(confirm, { key: 'Tab' });
    expect(document.activeElement).toBe(accept);
    fireEvent.keyDown(confirm, { key: 'Tab' });
    expect(document.activeElement).toBe(cancel);

    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(desktopClient.exampleDelete).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(deleteTrigger);
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/unsaved',
    );
    expect(screen.getByText('未保存')).toBeTruthy();

    fireEvent.click(deleteTrigger);
    const confirm2 = await screen.findByRole('alertdialog');
    fireEvent.click(within(confirm2).getByRole('button', { name: '确认删除用例' }));
    await waitFor(() =>
      expect(desktopClient.exampleDelete).toHaveBeenCalledWith({
        requestId: REQUEST_ID,
        exampleId: ex1.id,
      }),
    );
    await waitFor(() => expect(toastElement('example')?.textContent).toContain('用例已删除'));
    await waitFor(() => expect(within(panel).getByText('尚无保存的用例')).toBeTruthy());
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/unsaved',
    );
    expect(screen.getByText('未保存')).toBeTruthy();
  });

  it('saves current completed responses with overwrite confirmation and truncated/invalid feedback', async () => {
    const noResponse = savedExample({
      id: 'ex-00000000000000000000000000000021',
      name: 'No response example',
      revision: 'rev-21',
      response: null,
    });
    const withResponse = savedExample({
      id: 'ex-00000000000000000000000000000022',
      name: 'Has response',
      revision: 'rev-22',
      order: 2,
      response: savedResponse(),
    });
    let list: SavedExampleListResponse = {
      requestId: REQUEST_ID,
      examples: [summaryFrom(noResponse), summaryFrom(withResponse)],
    };
    vi.mocked(desktopClient.exampleList).mockImplementation(() => Promise.resolve(list));
    vi.mocked(desktopClient.exampleLoad).mockImplementation(({ exampleId }) =>
      Promise.resolve(exampleId === noResponse.id ? noResponse : withResponse),
    );

    await renderLoaded();
    const panel = await openExamplesPanel();
    await waitFor(() => expect(within(panel).getByText('No response example')).toBeTruthy());
    const saveButtonNoResponse = within(exampleRow(noResponse.id)).getByRole('button', {
      name: '保存响应 No response example',
    }) as HTMLButtonElement;
    expect(saveButtonNoResponse.disabled).toBe(true);
    expect(saveButtonNoResponse.getAttribute('title')).toContain('需要已完成且带状态码的当前响应');
    expect(within(panel).getByText('保存响应会将当前响应正文写入工作区 YAML 文件。')).toBeTruthy();
    expect(within(panel).getByText('需要已完成且带状态码的当前响应')).toBeTruthy();

    // Failed execution keeps save-response disabled.
    vi.mocked(desktopClient.requestExecute).mockImplementationOnce((_params, onEvent) => {
      const base = { executionId: 'exec-fail', timestamp };
      onEvent({ ...base, type: 'started', sequence: '1' });
      onEvent({
        ...base,
        type: 'failed',
        sequence: '2',
        error: apiError('CONNECT_FAILED', 'connection failed'),
        durationMs: '4',
        bodySizeBytes: '0',
        httpStatus: null,
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
      return Promise.resolve<ExecuteResponse>({ executionId: 'exec-fail' });
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-execution-phase')).toBe(
        'failed',
      ),
    );
    expect(saveButtonNoResponse.disabled).toBe(true);

    // Completed response with truncated + invalid flags.
    mockCompletedExecution({
      executionId: 'exec-2',
      status: 201,
      preview: '{"partial":',
      truncated: true,
      invalidUtf8: true,
      durationMs: '15',
      bodySizeBytes: '123',
      headers: [
        { key: 'Content-Type', value: 'application/json', enabled: true },
        { key: 'X-Trace', value: 'keep', enabled: true },
      ],
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-execution-phase')).toBe(
        'completed',
      ),
    );
    await waitFor(() => expect(saveButtonNoResponse.disabled).toBe(false));
    expect(saveButtonNoResponse.getAttribute('title')).toContain(
      '保存响应会将当前响应正文写入工作区 YAML 文件。',
    );
    expect(within(panel).getByText('正文预览已截断')).toBeTruthy();
    expect(within(panel).getByText('正文包含非法 UTF-8 替换字符')).toBeTruthy();

    const savedSnapshot: SavedExampleResponse = {
      status: 201,
      headers: [
        { key: 'Content-Type', value: 'application/json' },
        { key: 'X-Trace', value: 'keep' },
      ],
      body: '{"partial":',
      bodyTruncated: true,
      bodyInvalidUtf8: true,
      bodyBytes: '123',
      durationMs: '15',
    };
    const savedNoResponse = { ...noResponse, revision: 'rev-21b', response: savedSnapshot };
    vi.mocked(desktopClient.exampleSave).mockImplementationOnce(({ draft }) => {
      expect(draft.id).toBe(noResponse.id);
      expect(draft.baseRevision).toBe(noResponse.revision);
      expect(draft.name).toBe(noResponse.name);
      expect(draft.request).toEqual(noResponse.request);
      expect(draft.response).toEqual(savedSnapshot);
      list = {
        requestId: REQUEST_ID,
        examples: [summaryFrom(savedNoResponse), summaryFrom(withResponse)],
      };
      return Promise.resolve(savedNoResponse);
    });
    fireEvent.click(saveButtonNoResponse);
    await waitFor(() => expect(desktopClient.exampleSave).toHaveBeenCalledTimes(1));
    await waitFor(() =>
      expect(toastElement('example')?.textContent).toContain(
        '响应已保存到用例（仅保存已加载的截断正文，包含替换字符）',
      ),
    );
    await waitFor(() => expect(within(exampleRow(noResponse.id)).getByText('201')).toBeTruthy());

    // Saving to an existing response requires confirmation; Escape keeps it unchanged.
    const saveButtonExisting = within(exampleRow(withResponse.id)).getByRole('button', {
      name: '保存响应 Has response',
    });
    const saveCallsBefore = vi.mocked(desktopClient.exampleSave).mock.calls.length;
    fireEvent.click(saveButtonExisting);
    const confirm = await screen.findByRole('alertdialog');
    expect(confirm.textContent).toContain('该用例已有响应快照，覆盖会替换原响应，是否继续？');
    expect(document.activeElement).toBe(within(confirm).getByRole('button', { name: '取消' }));
    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(vi.mocked(desktopClient.exampleSave).mock.calls.length).toBe(saveCallsBefore);

    fireEvent.click(saveButtonExisting);
    const confirm2 = await screen.findByRole('alertdialog');
    const savedWithResponse = { ...withResponse, revision: 'rev-22b', response: savedSnapshot };
    vi.mocked(desktopClient.exampleSave).mockImplementationOnce(({ draft }) => {
      expect(draft.id).toBe(withResponse.id);
      expect(draft.baseRevision).toBe(withResponse.revision);
      expect(draft.name).toBe(withResponse.name);
      expect(draft.request).toEqual(withResponse.request);
      expect(draft.response).toEqual(savedSnapshot);
      list = {
        requestId: REQUEST_ID,
        examples: [summaryFrom(savedNoResponse), summaryFrom(savedWithResponse)],
      };
      return Promise.resolve(savedWithResponse);
    });
    fireEvent.click(within(confirm2).getByRole('button', { name: '确认覆盖响应' }));
    await waitFor(() => expect(desktopClient.exampleSave).toHaveBeenCalledTimes(2));
    await waitFor(() =>
      expect(toastElement('example')?.textContent).toContain(
        '响应已保存到用例（仅保存已加载的截断正文，包含替换字符）',
      ),
    );
    expect(within(panel).getAllByText('201').length).toBeGreaterThanOrEqual(1);
  });

  it('loads examples cleanly or after dirty confirmation, shows read-only responses and clears on send', async () => {
    const exampleA = savedExample({
      id: 'ex-00000000000000000000000000000031',
      name: 'Example A',
      revision: 'rev-31',
      request: { ...exampleRequestSnapshot, url: 'http://127.0.0.1:8787/a' },
      response: savedResponse({
        body: '{"from":"example"}',
        bodyTruncated: true,
        bodyInvalidUtf8: true,
      }),
    });
    const exampleB = savedExample({
      id: 'ex-00000000000000000000000000000032',
      name: 'Example B',
      revision: 'rev-32',
      order: 2,
      request: {
        ...exampleRequestSnapshot,
        url: 'http://127.0.0.1:8787/b',
        bodyKind: 'raw',
        body: 'plain body',
      },
      response: null,
    });
    vi.mocked(desktopClient.exampleList).mockResolvedValue({
      requestId: REQUEST_ID,
      examples: [summaryFrom(exampleA), summaryFrom(exampleB)],
    });
    vi.mocked(desktopClient.exampleLoad).mockImplementation(({ exampleId }) =>
      Promise.resolve(exampleId === exampleA.id ? exampleA : exampleB),
    );

    await renderLoaded();
    const historyCallsBefore = vi.mocked(desktopClient.historyList).mock.calls.length;
    const panel = await openExamplesPanel();
    await waitFor(() => expect(within(panel).getByText('Example A')).toBeTruthy());
    fireEvent.click(
      within(exampleRow(exampleA.id)).getByRole('button', { name: '加载 Example A' }),
    );
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/a',
      ),
    );
    expect(screen.getByText('未保存')).toBeTruthy();
    await waitFor(() =>
      expect(toastElement('example')?.textContent).toContain(
        '已加载用例到编辑器；保存将更新基础请求: Example A',
      ),
    );
    expect(toastElement('example')?.textContent).toContain('Example A');
    expect(vi.mocked(desktopClient.historyList).mock.calls.length).toBe(historyCallsBefore);
    expect(desktopClient.executionReadBody).not.toHaveBeenCalled();
    expect(document.querySelector('.response-pane')?.getAttribute('data-response-source')).toBe(
      'example',
    );
    expect(document.querySelector('.response-pane')?.getAttribute('data-example-response-id')).toBe(
      exampleA.id,
    );
    expect(screen.getByText('示例响应')).toBeTruthy();
    expect(screen.getByText('只读示例响应（来自已保存用例，不写入历史）')).toBeTruthy();
    expect(screen.getByText('正文预览已截断')).toBeTruthy();
    expect(screen.getByText('正文包含非法 UTF-8 替换字符')).toBeTruthy();
    expect(document.querySelector('.response-body')?.textContent).toBe('{"from":"example"}');

    // Headers tab shows the saved (redacted) example headers.
    fireEvent.click(screen.getByRole('tab', { name: '响应头' }));
    await waitFor(() => expect(screen.getByText('Set-Cookie')).toBeTruthy());
    expect(screen.getByText('[REDACTED]')).toBeTruthy();
    fireEvent.click(screen.getByRole('tab', { name: '响应正文' }));

    // Base request identity/name/baseRevision are preserved when saving later.
    vi.mocked(desktopClient.requestSave).mockResolvedValueOnce(
      definition({
        id: REQUEST_ID,
        revision: 'rev-2',
        name: 'Login',
        method: 'POST',
        url: 'http://127.0.0.1:8787/a',
        bodyKind: 'json',
        body: '{"user":"demo"}',
      }),
    );
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalled());
    const savedDraft = vi.mocked(desktopClient.requestSave).mock.calls[0][0].draft as RequestDraft;
    expect(savedDraft.id).toBe(REQUEST_ID);
    expect(savedDraft.name).toBe('Login');
    expect(savedDraft.baseRevision).toBe('rev-1');
    expect(savedDraft.url).toBe('http://127.0.0.1:8787/a');

    // Dirty draft: loading B requires confirmation; cancel keeps the dirty draft.
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/dirty' },
    });
    const loadCallsBefore = vi.mocked(desktopClient.exampleLoad).mock.calls.length;
    fireEvent.click(
      within(exampleRow(exampleB.id)).getByRole('button', { name: '加载 Example B' }),
    );
    const confirm = await screen.findByRole('alertdialog');
    expect(confirm.textContent).toContain('加载用例会覆盖当前未保存的草稿，是否继续？');
    const cancel = within(confirm).getByRole('button', { name: '保留草稿' });
    await waitFor(() => expect(document.activeElement).toBe(cancel));
    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(vi.mocked(desktopClient.exampleLoad).mock.calls.length).toBe(loadCallsBefore);
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/dirty',
    );
    expect(screen.getByText('未保存')).toBeTruthy();

    // Confirming load overwrites the draft, keeps dirty, and clears the old example response.
    vi.mocked(desktopClient.exampleLoad).mockClear();
    vi.mocked(desktopClient.exampleLoad).mockResolvedValue(exampleB);
    fireEvent.click(
      within(exampleRow(exampleB.id)).getByRole('button', { name: '加载 Example B' }),
    );
    const confirm2 = await screen.findByRole('alertdialog');
    fireEvent.click(within(confirm2).getByRole('button', { name: '确认加载用例' }));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/b',
      ),
    );
    expect(screen.getByText('未保存')).toBeTruthy();
    expect(document.querySelector('.response-pane')?.getAttribute('data-response-source')).toBe(
      'idle',
    );
    expect(screen.queryByText('只读示例响应（来自已保存用例，不写入历史）')).toBeNull();
    expect(document.querySelector('.response-body')).toBeNull();
    expect(screen.getByText('尚无响应')).toBeTruthy();

    // Load A again to verify sending a new request clears the example response view.
    vi.mocked(desktopClient.exampleLoad).mockResolvedValue(exampleA);
    // Draft is dirty so confirmation is required.
    fireEvent.click(
      within(exampleRow(exampleA.id)).getByRole('button', { name: '加载 Example A' }),
    );
    const confirm3 = await screen.findByRole('alertdialog');
    fireEvent.click(within(confirm3).getByRole('button', { name: '确认加载用例' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-response-source')).toBe(
        'example',
      ),
    );
    mockCompletedExecution({
      executionId: 'exec-send',
      status: 200,
      preview: '{"live":true}',
      durationMs: '5',
      bodySizeBytes: '13',
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-response-source')).toBe(
        'execution',
      ),
    );
    expect(document.querySelector('.response-pane')?.getAttribute('data-example-response-id')).toBe(
      '',
    );
    expect(screen.queryByText('只读示例响应（来自已保存用例，不写入历史）')).toBeNull();
    expect(document.querySelector('.response-body')?.textContent).toBe('{"live":true}');
  });

  it('localizes example and existing error codes in toasts', async () => {
    await renderLoaded();
    await openExamplesPanel();
    const cases: Array<{
      code: string;
      message?: string;
      fieldErrors?: ApiError['fieldErrors'];
      expected: string;
    }> = [
      { code: 'EXAMPLE_NOT_FOUND', expected: '用例不存在或已被删除' },
      { code: 'REQUEST_NOT_FOUND', expected: '请求不存在或已被删除' },
      { code: 'SAVE_CONFLICT', expected: '保存冲突：用例已被其他变更修改' },
      { code: 'STORAGE_ERROR', expected: '存储操作失败' },
      { code: 'WORKSPACE_LOCKED', expected: '工作区被其他进程占用' },
      { code: 'AUTH_NOT_FOUND', expected: '认证配置不存在或已被删除' },
      { code: 'SECRET_NOT_FOUND', expected: '未找到密钥' },
      { code: 'KEYCHAIN_UNAVAILABLE', expected: '系统 Keychain 不可用' },
      {
        code: 'VARIABLE_UNRESOLVED',
        message: 'Unresolved variable references',
        fieldErrors: [{ field: 'url', message: 'Unresolved variable: missing' }],
        expected: '存在未解析的变量',
      },
      {
        code: 'INVALID_INPUT',
        expected: '请修正以下字段',
        fieldErrors: [{ field: 'name', message: 'Name must not contain control characters' }],
      },
    ];
    for (const item of cases) {
      const currentPanel = await screen.findByRole('dialog', { name: '保存的用例' });
      const close = within(currentPanel).getByRole('button', { name: '关闭用例面板' });
      fireEvent.click(close);
      await waitFor(() => expect(screen.queryByRole('dialog', { name: '保存的用例' })).toBeNull());
      vi.mocked(desktopClient.exampleList).mockRejectedValueOnce(
        apiError(item.code, item.message ?? 'error', item.fieldErrors ?? []),
      );
      const nextPanel = await openExamplesPanel();
      await waitFor(() => expect(toastElement('example')?.textContent).toContain(item.expected));
      expect(nextPanel).toBeTruthy();
    }
  });

  it('shows long names and URLs with ellipsis classes, titles and aria-labels, and localizes English', async () => {
    const longName = `A very long example name ${'x'.repeat(90)}`;
    const longUrl = `http://127.0.0.1:8787/${'segment/'.repeat(30)}tail`;
    const longExample = savedExample({
      id: 'ex-00000000000000000000000000000041',
      name: longName,
      request: { ...exampleRequestSnapshot, url: longUrl },
      response: null,
    });
    vi.mocked(desktopClient.exampleList).mockResolvedValue({
      requestId: REQUEST_ID,
      examples: [summaryFrom(longExample)],
    });
    vi.mocked(desktopClient.exampleLoad).mockResolvedValue(longExample);

    await renderLoaded();
    const panel = await openExamplesPanel();
    await waitFor(() => expect(within(panel).getByText(longName)).toBeTruthy());
    const nameElement = within(panel).getByText(longName);
    expect(nameElement.getAttribute('title')).toBe(longName);
    expect(nameElement.className).toContain('example-item-name');
    await waitFor(() =>
      expect(within(panel).getByText(`POST ${longUrl}`).getAttribute('title')).toBe(
        `POST ${longUrl}`,
      ),
    );
    const summaryElement = within(panel).getByText(`POST ${longUrl}`);
    expect(summaryElement.className).toContain('example-item-summary');
    for (const label of ['加载', '重命名', '复制', '保存响应', '删除']) {
      const button = within(exampleRow(longExample.id)).getByRole('button', {
        name: `${label} ${longName}`,
      });
      expect(button.getAttribute('title')).toContain(`${label} ${longName}`);
      expect(button.getAttribute('aria-label')).toBe(`${label} ${longName}`);
    }
    expect(within(panel).getByText('无响应示例')).toBeTruthy();

    // Switch language; already-rendered labels and toasts translate at render time.
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    await waitFor(() =>
      expect(screen.getByRole('dialog', { name: 'Saved examples' })).toBeTruthy(),
    );
    expect(screen.getByRole('button', { name: 'Examples' })).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Save draft as example' })).toBeTruthy();
    expect(screen.getByText('No response saved')).toBeTruthy();
  });

  it('saves a normal completed response snapshot with the plain success toast', async () => {
    const ex = savedExample({
      id: 'ex-00000000000000000000000000000051',
      name: 'Plain response',
      revision: 'rev-51',
      response: null,
    });
    let list: SavedExampleListResponse = {
      requestId: REQUEST_ID,
      examples: [summaryFrom(ex)],
    };
    vi.mocked(desktopClient.exampleList).mockImplementation(() => Promise.resolve(list));
    vi.mocked(desktopClient.exampleLoad).mockResolvedValue(ex);
    await renderLoaded();
    const panel = await openExamplesPanel();
    await waitFor(() => expect(within(panel).getByText('Plain response')).toBeTruthy());
    mockCompletedExecution({
      executionId: 'exec-plain',
      status: 204,
      preview: 'no content',
      truncated: false,
      invalidUtf8: false,
      durationMs: '7',
      bodySizeBytes: '10',
      headers: [{ key: 'Content-Type', value: 'text/plain', enabled: true }],
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-execution-phase')).toBe(
        'completed',
      ),
    );
    const snapshot: SavedExampleResponse = {
      status: 204,
      headers: [{ key: 'Content-Type', value: 'text/plain' }],
      body: 'no content',
      bodyTruncated: false,
      bodyInvalidUtf8: false,
      bodyBytes: '10',
      durationMs: '7',
    };
    const saved = { ...ex, revision: 'rev-51b', response: snapshot };
    vi.mocked(desktopClient.exampleSave).mockImplementationOnce(({ draft }) => {
      expect(draft.id).toBe(ex.id);
      expect(draft.baseRevision).toBe(ex.revision);
      expect(draft.name).toBe(ex.name);
      expect(draft.request).toEqual(ex.request);
      expect(draft.response).toEqual(snapshot);
      list = { requestId: REQUEST_ID, examples: [summaryFrom(saved)] };
      return Promise.resolve(saved);
    });
    fireEvent.click(
      within(exampleRow(ex.id)).getByRole('button', { name: '保存响应 Plain response' }),
    );
    await waitFor(() => expect(desktopClient.exampleSave).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(toastElement('example')?.textContent).toContain('响应已保存到用例'));
    expect(toastElement('example')?.textContent).not.toContain('截断');
    expect(toastElement('example')?.textContent).not.toContain('替换字符');
    await waitFor(() => expect(within(exampleRow(ex.id)).getByText('204')).toBeTruthy());
  });

  it('disables save response on cancelled executions and shows localized reason', async () => {
    const ex = savedExample();
    vi.mocked(desktopClient.exampleList).mockResolvedValue({
      requestId: REQUEST_ID,
      examples: [summaryFrom(ex)],
    });
    vi.mocked(desktopClient.exampleLoad).mockResolvedValue(ex);
    await renderLoaded();
    const panel = await openExamplesPanel();
    await waitFor(() => expect(within(panel).getByText('Login success')).toBeTruthy());
    vi.mocked(desktopClient.requestExecute).mockImplementationOnce((_params, onEvent) => {
      const base = { executionId: 'exec-cancel', timestamp };
      onEvent({ ...base, type: 'started', sequence: '1' });
      onEvent({
        ...base,
        type: 'cancelled',
        sequence: '2',
        durationMs: '5',
        bodySizeBytes: '0',
        httpStatus: null,
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
      return Promise.resolve<ExecuteResponse>({ executionId: 'exec-cancel' });
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-execution-phase')).toBe(
        'cancelled',
      ),
    );
    const saveButton = within(exampleRow(ex.id)).getByRole('button', {
      name: '保存响应 Login success',
    }) as HTMLButtonElement;
    expect(saveButton.disabled).toBe(true);
    expect(within(panel).getByText('需要已完成且带状态码的当前响应')).toBeTruthy();
  });
  it('loads example details lazily only while the panel is open and bounds 200 items', async () => {
    const summaries: SavedExampleSummary[] = Array.from({ length: 200 }, (_, index) => ({
      id: `ex-${(index + 1).toString(16).padStart(32, '0')}`,
      requestId: REQUEST_ID,
      name: `Example ${index + 1}`,
      revision: `rev-${index + 1}`,
      order: index + 1,
      responseStatus: null,
    }));
    vi.mocked(desktopClient.exampleList).mockResolvedValue({
      requestId: REQUEST_ID,
      examples: summaries,
    });
    vi.mocked(desktopClient.exampleLoad).mockImplementation(({ exampleId }) => {
      const index = summaries.findIndex((summary) => summary.id === exampleId);
      const summary = summaries[index];
      return Promise.resolve(
        savedExample({
          id: summary.id,
          name: summary.name,
          revision: summary.revision,
          order: summary.order,
          request: {
            ...exampleRequestSnapshot,
            url: `http://127.0.0.1:8787/item/${index + 1}`,
          },
          response: null,
        }),
      );
    });

    await renderLoaded();
    await waitFor(() => expect(examplesButton().textContent).toContain('(200)'));
    await flushMicrotasks();
    // The panel is closed: only the summary list is read, never full example bodies.
    expect(desktopClient.exampleList).toHaveBeenCalled();
    expect(desktopClient.exampleLoad).not.toHaveBeenCalled();

    const panel = await openExamplesPanel();
    await waitFor(() => expect(document.querySelectorAll('.example-item').length).toBe(200));
    await waitFor(() => expect(desktopClient.exampleLoad).toHaveBeenCalled());
    await flushMicrotasks();
    const callsWhileOpen = vi.mocked(desktopClient.exampleLoad).mock.calls.length;
    expect(callsWhileOpen).toBeGreaterThan(0);
    expect(callsWhileOpen).toBeLessThanOrEqual(8);
    expect(
      within(exampleRow(summaries[0].id)).getByText('POST http://127.0.0.1:8787/item/1'),
    ).toBeTruthy();

    // Closing the panel stops further detail loads.
    fireEvent.click(within(panel).getByRole('button', { name: '关闭用例面板' }));
    await waitFor(() => expect(screen.queryByRole('dialog', { name: '保存的用例' })).toBeNull());
    await flushMicrotasks();
    expect(vi.mocked(desktopClient.exampleLoad).mock.calls.length).toBe(callsWhileOpen);
  }, 20000);
});
