import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import {
  type AuthListResponse,
  type DataModelCreateParams,
  type DataModelDto,
  type DataModelUpdateParams,
  type EndpointLoadResponse,
  type EnvironmentListResponse,
  IPC_CONTRACT_VERSION,
  type RequestDefinition,
  type WorkspaceOpenResponse,
} from './contract/generated';
import { resetDataModelEditorSessionsForTests } from './features/collections/datamodelEditorSessions';
import { resetDataModelWorkspaceBusForTests } from './features/collections/datamodelWorkspaceBus';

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

const COL_A = 'col-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
const COL_B = 'col-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb';
const REQ = 'req-0123456789abcdef0123456789abcdef';
const DM_USER = 'dm-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
const DM_NEW = 'dm-cccccccccccccccccccccccccccccccc';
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

const v2Workspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-2',
  workspaceName: 'V2 Workspace',
  formatVersion: 2,
  collections: [
    {
      id: COL_A,
      name: 'Alpha',
      revision: REV,
      nodes: [{ kind: 'request', requestId: REQ }],
      requestIds: [REQ],
    },
    {
      id: COL_B,
      name: 'Beta',
      revision: REV,
      nodes: [],
      requestIds: [],
    },
  ],
  requests: [
    { id: REQ, name: 'Legacy', method: 'GET', url: baseDefinition.url, revision: 'rev-1' },
  ],
  endpointTrees: [
    { collectionId: COL_A, revision: REV, nodes: [] },
    { collectionId: COL_B, revision: REV, nodes: [] },
  ],
};

const userModel: DataModelDto = {
  id: DM_USER,
  revision: REV,
  name: 'User',
  schema: { type: 'object', properties: { id: { type: 'string' } } },
  examples: [{ label: 'sample', value: { id: 'u1' } }],
  metadata: {},
};

const endpointDetail: EndpointLoadResponse = {
  endpoint: {
    id: 'ep-0123456789abcdef0123456789abcdef',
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

const baseAuthList: AuthListResponse = { authConfigs: [] };
const baseEnvironmentList: EnvironmentListResponse = {
  environments: [{ id: 'env-default', name: 'Default', revision: 'env-rev-1', variables: [] }],
  activeEnvironmentId: 'env-default',
};

let modelsByCollection: Record<string, DataModelDto[]>;

function listFor(collectionId: string) {
  return {
    collectionId,
    datamodels: (modelsByCollection[collectionId] ?? []).map((model) => ({
      id: model.id,
      name: model.name,
      revision: model.revision,
    })),
  };
}

function resetMocks() {
  modelsByCollection = {
    [COL_A]: [{ ...userModel }],
    [COL_B]: [],
  };
  vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
  vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(v2Workspace);
  vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
  vi.mocked(desktopClient.historyList)
    .mockReset()
    .mockResolvedValue({ items: [], nextCursor: null });
  vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(baseEnvironmentList);
  vi.mocked(desktopClient.authList).mockReset().mockResolvedValue(baseAuthList);
  vi.mocked(desktopClient.endpointLoad).mockReset().mockResolvedValue(endpointDetail);
  vi.mocked(desktopClient.endpointList)
    .mockReset()
    .mockResolvedValue({ collectionId: COL_A, treeRevision: REV, endpoints: [] });
  vi.mocked(desktopClient.datamodelList)
    .mockReset()
    .mockImplementation(async ({ collectionId }) => listFor(collectionId));
  vi.mocked(desktopClient.datamodelLoad)
    .mockReset()
    .mockImplementation(async ({ datamodelId }) => {
      const found = Object.values(modelsByCollection)
        .flat()
        .find((model) => model.id === datamodelId);
      if (found === undefined) throw { code: 'DATAMODEL_NOT_FOUND', message: 'missing' };
      return found;
    });
  vi.mocked(desktopClient.datamodelCreate)
    .mockReset()
    .mockImplementation(async ({ collectionId, draft }: DataModelCreateParams) => {
      const created: DataModelDto = {
        id: DM_NEW,
        revision: REV,
        name: draft.name,
        schema: draft.schema,
        examples: draft.examples,
        metadata: draft.metadata,
      };
      modelsByCollection[collectionId] = [...(modelsByCollection[collectionId] ?? []), created];
      return created;
    });
  vi.mocked(desktopClient.datamodelUpdate)
    .mockReset()
    .mockImplementation(async ({ datamodel }: DataModelUpdateParams) => {
      const saved = { ...datamodel, revision: REV2 };
      for (const collectionId of Object.keys(modelsByCollection)) {
        modelsByCollection[collectionId] = (modelsByCollection[collectionId] ?? []).map((model) =>
          model.id === saved.id ? saved : model,
        );
      }
      return saved;
    });
  vi.mocked(desktopClient.datamodelDelete)
    .mockReset()
    .mockImplementation(async ({ datamodelId }) => {
      for (const collectionId of Object.keys(modelsByCollection)) {
        modelsByCollection[collectionId] = (modelsByCollection[collectionId] ?? []).filter(
          (model) => model.id !== datamodelId,
        );
      }
      return { datamodelId };
    });
  vi.mocked(desktopClient.responseMapLoad)
    .mockReset()
    .mockRejectedValue({ code: 'RESPONSE_MAP_NOT_FOUND', message: 'none' });
  Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
}

async function renderApp() {
  render(<App />);
  await waitFor(() => expect(screen.getByText('已连接')).toBeTruthy());
}

function treeRow(name: string): HTMLElement {
  const row = Array.from(document.querySelectorAll<HTMLElement>('.datamodel-tree-row')).find(
    (entry) => entry.getAttribute('title') === name,
  );
  if (row === undefined) throw new Error(`missing DataModel row ${name}`);
  return row;
}

async function openUserEditor() {
  await waitFor(() => expect(treeRow('User')).toBeTruthy());
  fireEvent.click(treeRow('User'));
  await waitFor(() => expect(screen.getByLabelText('JSON Schema')).toBeTruthy());
}

describe('V0.2-002 S3 DataModel editor', () => {
  beforeEach(() => {
    resetMocks();
  });

  afterEach(() => {
    cleanup();
    resetDataModelEditorSessionsForTests();
    resetDataModelWorkspaceBusForTests();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('creates a DataModel in the current collection and opens the editor', async () => {
    await renderApp();
    const createButtons = screen.getAllByLabelText('新建数据模型');
    fireEvent.click(createButtons[0] as HTMLElement);
    fireEvent.change(screen.getByLabelText('名称'), { target: { value: 'Account' } });
    fireEvent.click(screen.getByRole('button', { name: '创建' }));
    await waitFor(() =>
      expect(desktopClient.datamodelCreate).toHaveBeenCalledWith({
        collectionId: COL_A,
        draft: {
          name: 'Account',
          schema: { type: 'object', properties: {} },
          examples: [],
          metadata: {},
        },
      }),
    );
    await waitFor(() => expect(treeRow('Account')).toBeTruthy());
    await waitFor(() =>
      expect((screen.getByLabelText('名称') as HTMLInputElement).value).toBe('Account'),
    );
  });

  it('saves edited name, schema and examples with baseRevision', async () => {
    await renderApp();
    await openUserEditor();
    fireEvent.change(screen.getByLabelText('名称'), { target: { value: 'Account' } });
    fireEvent.change(screen.getByLabelText('描述'), { target: { value: 'Primary' } });
    fireEvent.change(screen.getByLabelText('JSON Schema'), {
      target: { value: JSON.stringify({ $ref: DM_USER }, null, 2) },
    });
    fireEvent.change(screen.getByLabelText('示例'), {
      target: { value: JSON.stringify([{ label: 'one', value: { id: 'a' } }], null, 2) },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.datamodelUpdate).toHaveBeenCalled());
    const payload = vi.mocked(desktopClient.datamodelUpdate).mock.calls[0]?.[0];
    expect(payload?.baseRevision).toBe(REV);
    expect(payload?.datamodel.name).toBe('Account');
    expect(payload?.datamodel.description).toBe('Primary');
    expect(payload?.datamodel.schema).toEqual({ $ref: DM_USER });
    expect(payload?.datamodel.examples).toEqual([{ label: 'one', value: { id: 'a' } }]);
    await waitFor(() => expect(treeRow('Account')).toBeTruthy());
  });

  it('does not call update when schema JSON is invalid', async () => {
    await renderApp();
    await openUserEditor();
    fireEvent.change(screen.getByLabelText('JSON Schema'), { target: { value: '{' } });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(screen.getByText('JSON Schema 必须是合法的 JSON 对象。')).toBeTruthy(),
    );
    expect(desktopClient.datamodelUpdate).not.toHaveBeenCalled();
    expect((screen.getByLabelText('JSON Schema') as HTMLTextAreaElement).value).toBe('{');
  });

  it('keeps the draft on SAVE_CONFLICT and reloads only after confirmation', async () => {
    vi.mocked(desktopClient.datamodelUpdate).mockRejectedValueOnce({
      code: 'SAVE_CONFLICT',
      message: 'conflict',
      retryable: false,
      fieldErrors: [],
      details: { currentRevision: REV2 },
    });
    await renderApp();
    await openUserEditor();
    fireEvent.change(screen.getByLabelText('名称'), { target: { value: 'DraftName' } });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(screen.getByText('保存冲突：数据模型已被其他变更修改，当前草稿未保存。')).toBeTruthy(),
    );
    expect((screen.getByLabelText('名称') as HTMLInputElement).value).toBe('DraftName');
    fireEvent.click(screen.getByRole('button', { name: '重新加载最新版本' }));
    expect(screen.getByRole('alertdialog')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '保留草稿（取消重新加载）' }));
    expect((screen.getByLabelText('名称') as HTMLInputElement).value).toBe('DraftName');
    fireEvent.click(screen.getByRole('button', { name: '重新加载最新版本' }));
    fireEvent.click(screen.getByRole('button', { name: '确认重新加载（丢弃草稿）' }));
    await waitFor(() =>
      expect((screen.getByLabelText('名称') as HTMLInputElement).value).toBe('User'),
    );
  });

  it('deletes after confirmation and keeps the model when still referenced', async () => {
    await renderApp();
    await openUserEditor();
    fireEvent.click(screen.getByRole('button', { name: '删除' }));
    fireEvent.click(screen.getByRole('button', { name: '取消删除' }));
    expect(desktopClient.datamodelDelete).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole('button', { name: '删除' }));
    fireEvent.click(screen.getByRole('button', { name: '确认删除数据模型' }));
    await waitFor(() =>
      expect(desktopClient.datamodelDelete).toHaveBeenCalledWith({
        datamodelId: DM_USER,
        baseRevision: REV,
      }),
    );
    await waitFor(() =>
      expect(document.querySelector('.datamodel-tree-row[title="User"]')).toBeNull(),
    );

    resetMocks();
    cleanup();
    resetDataModelEditorSessionsForTests();
    vi.mocked(desktopClient.datamodelDelete).mockRejectedValueOnce({
      code: 'STORAGE_ERROR',
      message: 'still referenced',
      retryable: false,
      fieldErrors: [],
      details: null,
    });
    await renderApp();
    await openUserEditor();
    fireEvent.click(screen.getByRole('button', { name: '删除' }));
    fireEvent.click(screen.getByRole('button', { name: '确认删除数据模型' }));
    await waitFor(() => expect(screen.getByText(/still referenced|数据模型删除失败/)).toBeTruthy());
    expect(treeRow('User')).toBeTruthy();
  });

  it('shows save errors for illegal and unknown $ref targets and saves a legal cross-collection ref', async () => {
    await renderApp();
    await openUserEditor();
    vi.mocked(desktopClient.datamodelUpdate).mockRejectedValueOnce({
      code: 'INVALID_INPUT',
      message: 'bad ref',
      retryable: false,
      fieldErrors: [{ field: 'schema.$ref', message: 'must be dm-<32hex>' }],
      details: null,
    });
    fireEvent.change(screen.getByLabelText('JSON Schema'), {
      target: { value: JSON.stringify({ $ref: 'https://example.test/x' }, null, 2) },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(screen.getByText(/schema.\$ref|must be dm/)).toBeTruthy());

    vi.mocked(desktopClient.datamodelUpdate).mockRejectedValueOnce({
      code: 'STORAGE_ERROR',
      message: 'JSON Schema $ref target was not found',
      retryable: false,
      fieldErrors: [],
      details: null,
    });
    fireEvent.change(screen.getByLabelText('JSON Schema'), {
      target: {
        value: JSON.stringify({ $ref: 'dm-dddddddddddddddddddddddddddddddd' }, null, 2),
      },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(screen.getByText(/target was not found|数据模型保存失败/)).toBeTruthy(),
    );

    fireEvent.change(screen.getByLabelText('JSON Schema'), {
      target: { value: JSON.stringify({ $ref: DM_USER }, null, 2) },
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.datamodelUpdate).toHaveBeenCalledTimes(3));
    const last = vi.mocked(desktopClient.datamodelUpdate).mock.calls[2]?.[0];
    expect(last?.datamodel.schema).toEqual({ $ref: DM_USER });
  });

  it('keeps an unsaved DataModel draft after switching tabs', async () => {
    await renderApp();
    await openUserEditor();
    fireEvent.change(screen.getByLabelText('名称'), { target: { value: 'UnsavedDraft' } });
    const tabs = screen.getAllByRole('tab');
    fireEvent.click(tabs[0] as HTMLElement);
    await waitFor(() => expect(screen.queryByLabelText('JSON Schema')).toBeNull());
    fireEvent.click(screen.getByRole('tab', { name: /UnsavedDraft/ }));
    await waitFor(() =>
      expect((screen.getByLabelText('名称') as HTMLInputElement).value).toBe('UnsavedDraft'),
    );
  });

  it('creates into the second collection when that section starts the dialog', async () => {
    await renderApp();
    const createButtons = screen.getAllByLabelText('新建数据模型');
    expect(createButtons.length).toBe(2);
    fireEvent.click(createButtons[1] as HTMLElement);
    fireEvent.change(screen.getByLabelText('名称'), { target: { value: 'BetaModel' } });
    fireEvent.click(screen.getByRole('button', { name: '创建' }));
    await waitFor(() =>
      expect(desktopClient.datamodelCreate).toHaveBeenCalledWith(
        expect.objectContaining({ collectionId: COL_B }),
      ),
    );
  });
});
