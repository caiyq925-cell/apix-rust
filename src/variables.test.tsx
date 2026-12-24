import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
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
const REQUEST_ID = 'req-1';
const OTHER_REQUEST_ID = 'req-2';

const healthOk = {
  status: 'ready' as const,
  contractVersion: '2',
  timestamp,
};

const baseDefinition: RequestDefinition = {
  formatVersion: 1,
  id: REQUEST_ID,
  revision: 'rev-1',
  name: 'First',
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
  variables: [],
};

const secondDefinition: RequestDefinition = {
  ...baseDefinition,
  id: OTHER_REQUEST_ID,
  name: 'Second',
  url: 'http://127.0.0.1:8787/second',
};

const baseWorkspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-1',
  workspaceName: 'Local Workspace',
  formatVersion: 1,
  collections: [
    {
      id: 'col-default',
      name: 'Default',
      revision: 'rev-col-1',
      nodes: [{ kind: 'request', requestId: REQUEST_ID }],
      requestIds: [REQUEST_ID],
    },
    {
      id: 'col-work',
      name: 'Work',
      revision: 'rev-col-2',
      nodes: [{ kind: 'request', requestId: OTHER_REQUEST_ID }],
      requestIds: [OTHER_REQUEST_ID],
    },
  ],
  requests: [
    {
      id: REQUEST_ID,
      name: 'First',
      method: 'GET',
      url: 'http://127.0.0.1:8787/ok',
      revision: 'rev-1',
    },
    {
      id: OTHER_REQUEST_ID,
      name: 'Second',
      method: 'GET',
      url: 'http://127.0.0.1:8787/second',
      revision: 'rev-1',
    },
  ],
};

const SECRET_TEXT = 'TOP-SECRET-ENV-NEVER-DOM';

const environmentList: EnvironmentListResponse = {
  environments: [
    {
      id: 'env-default',
      name: 'Default',
      revision: 'env-rev-1',
      variables: [
        {
          key: 'env_plain',
          enabled: true,
          valueKind: 'plain',
          value: 'env-value',
          secretRef: null,
          secretConfigured: false,
        },
        {
          key: 'env_secret',
          enabled: true,
          valueKind: 'secret',
          value: SECRET_TEXT,
          secretRef: 'keychain://apix-rust/env/env-default/env_secret',
          secretConfigured: true,
        },
      ],
    },
  ],
  activeEnvironmentId: 'env-default',
};

const defaultGlobals: PlainVariableScope = {
  variables: [
    { key: 'global_only', value: 'global-value', enabled: true },
    { key: 'shared', value: 'global-shared', enabled: true },
  ],
  revision: 'rev-g1',
};

const defaultCollectionVariables: Record<string, PlainVariableScope> = {
  'col-default': {
    variables: [
      { key: 'collection_only', value: 'collection-value', enabled: true },
      { key: 'shared', value: 'collection-shared', enabled: true },
    ],
    revision: 'rev-c1',
  },
  'col-work': {
    variables: [{ key: 'work_var', value: 'work-value', enabled: true }],
    revision: 'rev-w1',
  },
};

function apiError(
  code: string,
  message = 'error',
  fieldErrors: ApiError['fieldErrors'] = [],
  details: Record<string, string> | null = null,
): ApiError {
  return { code, message, retryable: false, fieldErrors, details };
}

function toastElement(key: string): HTMLElement | null {
  const element = document.querySelector(`.toast[data-toast-key="${key}"]`);
  return element instanceof HTMLElement ? element : null;
}

function panel(): HTMLElement {
  const element = document.getElementById('variables-panel');
  if (!(element instanceof HTMLElement)) throw new Error('variables panel missing');
  return element;
}

async function renderLoaded() {
  render(<App />);
  await waitFor(() =>
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
      'http://127.0.0.1:8787/ok',
    ),
  );
}

async function openVariablesPanel() {
  fireEvent.click(screen.getByRole('button', { name: '变量' }));
  await waitFor(() => expect(panel()).toBeTruthy());
  await waitFor(() => expect(desktopClient.globalsLoad).toHaveBeenCalled());
  await waitFor(() => expect(within(panel()).getByLabelText('变量名 1')).toBeTruthy());
}

async function editRowValue(index: number, value: string) {
  const input = within(panel()).getByLabelText(`变量值 ${index + 1}`) as HTMLInputElement;
  fireEvent.change(input, { target: { value } });
  return input;
}

describe('V0.1-008 variable scopes and dynamic variables UI', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(desktopClient.healthCheck).mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(baseWorkspace);
    vi.mocked(desktopClient.requestLoad).mockImplementation(async ({ requestId }) =>
      requestId === REQUEST_ID ? baseDefinition : secondDefinition,
    );
    vi.mocked(desktopClient.requestSave).mockImplementation(async (params) => ({
      ...baseDefinition,
      id: params.draft.id ?? REQUEST_ID,
      revision: 'rev-2',
      method: params.draft.method,
      url: params.draft.url,
      query: params.draft.query,
      headers: params.draft.headers,
      bodyKind: params.draft.bodyKind,
      body: params.draft.body,
      formFields: params.draft.formFields,
      pathParams: params.draft.pathParams,
      multipartFields: params.draft.multipartFields,
      bodyFileName: params.draft.bodyFileName,
      graphqlVariables: params.draft.graphqlVariables,
      graphqlOperationName: params.draft.graphqlOperationName,
      variables: params.draft.variables,
    }));
    vi.mocked(desktopClient.requestExecute).mockResolvedValue({ executionId: 'exec-1' });
    vi.mocked(desktopClient.requestCancel).mockResolvedValue({
      executionId: 'exec-1',
      outcome: 'requested',
    });
    vi.mocked(desktopClient.historyList).mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.executionReadBody).mockReset();
    vi.mocked(desktopClient.environmentList).mockResolvedValue(environmentList);
    vi.mocked(desktopClient.environmentCreate).mockResolvedValue(environmentList);
    vi.mocked(desktopClient.environmentUpdate).mockResolvedValue(environmentList);
    vi.mocked(desktopClient.environmentDelete).mockResolvedValue(environmentList);
    vi.mocked(desktopClient.environmentSetActive).mockResolvedValue(environmentList);
    vi.mocked(desktopClient.environmentSetSecret).mockResolvedValue(environmentList);
    vi.mocked(desktopClient.environmentClearSecret).mockResolvedValue(environmentList);
    vi.mocked(desktopClient.authList).mockResolvedValue({ authConfigs: [] });
    vi.mocked(desktopClient.authCreate).mockResolvedValue({ authConfigs: [] });
    vi.mocked(desktopClient.authUpdate).mockResolvedValue({ authConfigs: [] });
    vi.mocked(desktopClient.authDelete).mockResolvedValue({ authConfigs: [] });
    vi.mocked(desktopClient.authSetSecret).mockResolvedValue({ authConfigs: [] });
    vi.mocked(desktopClient.authClearSecret).mockResolvedValue({ authConfigs: [] });
    vi.mocked(desktopClient.exampleList).mockResolvedValue({
      requestId: REQUEST_ID,
      examples: [],
    });
    vi.mocked(desktopClient.exampleLoad).mockReset();
    vi.mocked(desktopClient.exampleSave).mockReset();
    vi.mocked(desktopClient.exampleDelete).mockResolvedValue({
      requestId: REQUEST_ID,
      examples: [],
    });
    vi.mocked(desktopClient.globalsLoad).mockResolvedValue(defaultGlobals);
    vi.mocked(desktopClient.globalsUpdate).mockImplementation(async ({ variables }) => ({
      variables,
      revision: 'rev-g2',
    }));
    vi.mocked(desktopClient.collectionVariablesLoad).mockImplementation(
      async ({ collectionId }) =>
        defaultCollectionVariables[collectionId] ?? { variables: [], revision: null },
    );
    vi.mocked(desktopClient.collectionVariablesUpdate).mockImplementation(
      async ({ collectionId, variables }) => ({
        variables,
        revision: collectionId === 'col-default' ? 'rev-c2' : 'rev-w2',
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

  it('opens the unified panel, shows environment summary, effective order and dynamic names', async () => {
    await renderLoaded();
    await openVariablesPanel();
    const dialog = panel();
    expect(screen.getByRole('dialog', { name: '变量作用域' })).toBeTruthy();
    expect(within(dialog).getByRole('tab', { name: '全局' })).toBeTruthy();
    expect(within(dialog).getByRole('tab', { name: '集合' })).toBeTruthy();
    expect(within(dialog).getByRole('tab', { name: '请求' })).toBeTruthy();
    expect(within(dialog).getByRole('tab', { name: '临时' })).toBeTruthy();
    expect(within(dialog).getByText('Default')).toBeTruthy();
    expect(within(dialog).getByText('2 变量')).toBeTruthy();

    await waitFor(() =>
      expect(desktopClient.collectionVariablesLoad).toHaveBeenCalledWith({
        collectionId: 'col-default',
      }),
    );
    const effective = within(dialog).getByLabelText('生效顺序');
    expect(within(effective).getByText('env_plain')).toBeTruthy();
    const secretRow = effective.querySelector('[data-variable-effective-key="env_secret"]');
    expect(secretRow?.textContent).toContain('已设置');
    expect(secretRow?.textContent).not.toContain(SECRET_TEXT);
    expect(document.body.textContent).not.toContain(SECRET_TEXT);
    const sharedRow = effective.querySelector('[data-variable-effective-key="shared"]');
    expect(sharedRow?.getAttribute('data-variable-source')).toBe('collection');
    expect(sharedRow?.textContent).toContain('遮蔽来源');
    expect(sharedRow?.textContent).toContain('全局');
    for (const token of [
      '{{$guid}}',
      '{{$timestamp}}',
      '{{$isoTimestamp}}',
      '{{$randomInt}}',
      '{{$randomAlphaNumeric}}',
    ]) {
      expect(within(dialog).getByText(token)).toBeTruthy();
    }

    // Mutual exclusion with the environment panel; no unsaved draft means no confirm.
    fireEvent.click(within(dialog).getByRole('button', { name: '管理环境' }));
    await waitFor(() => expect(document.getElementById('variables-panel')).toBeNull());
    expect(document.getElementById('environment-panel')).toBeTruthy();

    // English localization.
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    fireEvent.click(screen.getByRole('button', { name: 'Variables' }));
    await waitFor(() => expect(panel()).toBeTruthy());
    expect(within(panel()).getByRole('tab', { name: 'Globals' })).toBeTruthy();
    expect(within(panel()).getByText('Variable scopes')).toBeTruthy();
    expect(within(panel()).getByText('Active environment')).toBeTruthy();
  });

  it('saves globals and collection variables with optimistic revisions, conflict preservation and revert', async () => {
    await renderLoaded();
    await openVariablesPanel();
    const dialog = panel();
    await editRowValue(1, 'global-value-edited');
    expect(within(dialog).getByText('变量未保存')).toBeTruthy();
    fireEvent.click(within(dialog).getByRole('button', { name: '保存变量' }));
    await waitFor(() =>
      expect(desktopClient.globalsUpdate).toHaveBeenCalledWith({
        variables: [
          { key: 'global_only', value: 'global-value', enabled: true },
          { key: 'shared', value: 'global-value-edited', enabled: true },
        ],
        baseRevision: 'rev-g1',
      }),
    );
    await waitFor(() => expect(toastElement('variables')?.textContent).toContain('变量已保存'));
    expect(within(dialog).getByText('变量已保存')).toBeTruthy();

    // Conflict keeps the draft and exposes Reload.
    vi.mocked(desktopClient.globalsUpdate).mockRejectedValueOnce(
      apiError('SAVE_CONFLICT', 'conflict', [], { currentRevision: 'rev-g9' }),
    );
    await editRowValue(1, 'conflict-draft');
    fireEvent.click(within(dialog).getByRole('button', { name: '保存变量' }));
    await waitFor(() => expect(toastElement('variables')?.textContent).toContain('保存冲突'));
    expect((within(dialog).getByLabelText('变量值 2') as HTMLInputElement).value).toBe(
      'conflict-draft',
    );
    expect(within(dialog).getByText('变量未保存')).toBeTruthy();
    const reloadButton = within(dialog).getByRole('button', { name: '重新加载' });
    vi.mocked(desktopClient.globalsLoad).mockResolvedValueOnce({
      variables: [{ key: 'server_var', value: 'server-value', enabled: true }],
      revision: 'rev-g10',
    });
    fireEvent.click(reloadButton);
    await waitFor(() =>
      expect((within(panel()).getByLabelText('变量名 1') as HTMLInputElement).value).toBe(
        'server_var',
      ),
    );
    expect(within(panel()).getByText('变量已保存')).toBeTruthy();
    expect(toastElement('variables')?.textContent).toContain('已重新加载最新变量');

    // Revert restores the last saved baseline.
    await editRowValue(0, 'reverted-draft');
    fireEvent.click(within(panel()).getByRole('button', { name: '还原' }));
    expect((within(panel()).getByLabelText('变量值 1') as HTMLInputElement).value).toBe(
      'server-value',
    );

    // Collection scope uses its own revision and saves independently.
    fireEvent.click(within(panel()).getByRole('tab', { name: '集合' }));
    await waitFor(() =>
      expect(desktopClient.collectionVariablesLoad).toHaveBeenCalledWith({
        collectionId: 'col-default',
      }),
    );
    await waitFor(() =>
      expect((within(panel()).getByLabelText('变量名 1') as HTMLInputElement).value).toBe(
        'collection_only',
      ),
    );
    await editRowValue(1, 'collection-edited');
    fireEvent.click(within(panel()).getByRole('button', { name: '保存变量' }));
    await waitFor(() =>
      expect(desktopClient.collectionVariablesUpdate).toHaveBeenCalledWith({
        collectionId: 'col-default',
        variables: [
          { key: 'collection_only', value: 'collection-value', enabled: true },
          { key: 'shared', value: 'collection-edited', enabled: true },
        ],
        baseRevision: 'rev-c1',
      }),
    );
    vi.mocked(desktopClient.collectionVariablesUpdate).mockRejectedValueOnce(
      apiError('SAVE_CONFLICT', 'conflict', [], { currentRevision: 'rev-c9' }),
    );
    await editRowValue(1, 'collection-conflict-draft');
    fireEvent.click(within(panel()).getByRole('button', { name: '保存变量' }));
    await waitFor(() => expect(toastElement('variables')?.textContent).toContain('保存冲突'));
    expect((within(panel()).getByLabelText('变量值 2') as HTMLInputElement).value).toBe(
      'collection-conflict-draft',
    );
    expect(within(panel()).getByRole('button', { name: '重新加载' })).toBeTruthy();
  });

  it('confirms unsaved globals drafts on scope switch and close with safe default focus', async () => {
    await renderLoaded();
    await openVariablesPanel();
    await editRowValue(1, 'unsaved-global');
    const collectionTab = within(panel()).getByRole('tab', { name: '集合' });
    fireEvent.click(collectionTab);
    await waitFor(() => expect(toastElement('variables-confirm')).not.toBeNull());
    const confirmToast = toastElement('variables-confirm') as HTMLElement;
    expect(confirmToast.getAttribute('role')).toBe('alertdialog');
    expect(confirmToast.textContent).toContain('变量草稿尚未保存');
    const keep = within(confirmToast).getByRole('button', { name: '保留草稿' });
    const discard = within(confirmToast).getByRole('button', { name: '放弃修改' });
    await waitFor(() => expect(document.activeElement).toBe(keep));
    fireEvent.keyDown(keep, { key: 'Tab' });
    expect(document.activeElement).toBe(discard);
    fireEvent.keyDown(discard, { key: 'Tab' });
    expect(document.activeElement).toBe(keep);
    fireEvent.keyDown(confirmToast, { key: 'Escape' });
    await waitFor(() => expect(toastElement('variables-confirm')).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(collectionTab));
    expect(within(panel()).getByRole('tab', { name: '全局' }).getAttribute('aria-selected')).toBe(
      'true',
    );
    expect((within(panel()).getByLabelText('变量值 2') as HTMLInputElement).value).toBe(
      'unsaved-global',
    );
    expect(desktopClient.globalsUpdate).not.toHaveBeenCalled();

    // Closing with unsaved draft confirms; cancel keeps panel + draft; accept discards.
    const closeButton = within(panel()).getByRole('button', { name: '关闭变量面板' });
    fireEvent.click(closeButton);
    await waitFor(() => expect(toastElement('variables-confirm')).not.toBeNull());
    fireEvent.click(
      within(toastElement('variables-confirm') as HTMLElement).getByRole('button', {
        name: '保留草稿',
      }),
    );
    await waitFor(() => expect(toastElement('variables-confirm')).toBeNull());
    expect(panel()).toBeTruthy();
    expect((within(panel()).getByLabelText('变量值 2') as HTMLInputElement).value).toBe(
      'unsaved-global',
    );
    fireEvent.click(closeButton);
    await waitFor(() => expect(toastElement('variables-confirm')).not.toBeNull());
    vi.mocked(desktopClient.globalsLoad).mockResolvedValueOnce(defaultGlobals);
    fireEvent.click(
      within(toastElement('variables-confirm') as HTMLElement).getByRole('button', {
        name: '放弃修改',
      }),
    );
    await waitFor(() => expect(document.getElementById('variables-panel')).toBeNull());
    expect(document.activeElement).toBe(screen.getByRole('button', { name: '变量' }));
    await openVariablesPanel();
    expect((within(panel()).getByLabelText('变量值 2') as HTMLInputElement).value).toBe(
      'global-shared',
    );
  });

  it('ties Request variables to request dirty/save, keeps Temporary across requests and clears on reload', async () => {
    await renderLoaded();
    await openVariablesPanel();
    fireEvent.click(within(panel()).getByRole('tab', { name: '请求' }));
    expect(within(panel()).queryByRole('button', { name: '保存变量' })).toBeNull();
    fireEvent.click(within(panel()).getByRole('button', { name: /添加变量/ }));
    const keyInput = within(panel()).getByLabelText('变量名 1') as HTMLInputElement;
    const valueInput = within(panel()).getByLabelText('变量值 1') as HTMLInputElement;
    fireEvent.change(keyInput, { target: { value: 'req_var' } });
    fireEvent.change(valueInput, { target: { value: 'request-value' } });
    expect(screen.getByText('未保存')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(desktopClient.requestSave).toHaveBeenCalledWith(
        expect.objectContaining({
          draft: expect.objectContaining({
            variables: [{ key: 'req_var', value: 'request-value', enabled: true }],
          }),
        }),
      ),
    );
    await waitFor(() => expect(screen.getByText('已保存')).toBeTruthy());
    expect(desktopClient.globalsUpdate).not.toHaveBeenCalled();

    // Temporary variables: not dirty, passed to execution/save, retained across request switch.
    fireEvent.click(within(panel()).getByRole('tab', { name: '临时' }));
    fireEvent.click(within(panel()).getByRole('button', { name: /添加变量/ }));
    fireEvent.change(within(panel()).getByLabelText('变量名 1'), {
      target: { value: 'temp_var' },
    });
    fireEvent.change(within(panel()).getByLabelText('变量值 1'), {
      target: { value: 'temporary-value' },
    });
    expect(screen.getByText('已保存')).toBeTruthy();
    expect(within(panel()).getByText('temporary-value', { selector: 'span' })).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(desktopClient.requestExecute).toHaveBeenCalledWith(
        expect.objectContaining({
          draft: expect.objectContaining({ id: REQUEST_ID }),
          temporaryVariables: [{ key: 'temp_var', value: 'temporary-value', enabled: true }],
        }),
        expect.any(Function),
      ),
    );

    // Switch request: Temporary survives; Request variables reload from the second request.
    fireEvent.click(screen.getByText('Second'));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/second',
      ),
    );
    expect(within(panel()).getByLabelText('变量值 1')).toHaveProperty('value', 'temporary-value');
    fireEvent.click(within(panel()).getByRole('tab', { name: '请求' }));
    expect(within(panel()).queryByLabelText('变量名 1')).toBeNull();

    // Explicit clear removes Temporary variables.
    fireEvent.click(within(panel()).getByRole('tab', { name: '临时' }));
    fireEvent.click(within(panel()).getByRole('button', { name: '清空临时变量' }));
    expect(within(panel()).queryByLabelText('变量名 1')).toBeNull();

    // Re-add and trigger workspace reload: Temporary variables clear.
    fireEvent.click(within(panel()).getByRole('button', { name: /添加变量/ }));
    fireEvent.change(within(panel()).getByLabelText('变量名 1'), {
      target: { value: 'temp_again' },
    });
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValueOnce(baseWorkspace);
    vi.mocked(desktopClient.requestLoad).mockResolvedValueOnce(baseDefinition);
    fireEvent.click(screen.getByRole('button', { name: '刷新工作区' }));
    const refreshConfirm = await screen.findByRole('alertdialog');
    expect(refreshConfirm.textContent).toContain('刷新工作区会丢弃未保存的改动和运行中的请求');
    fireEvent.click(within(refreshConfirm).getByRole('button', { name: '确认刷新' }));
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(3));
    await waitFor(() => expect(within(panel()).queryByLabelText('变量名 1')).toBeNull());
  });

  it('validates enabled variable keys locally and exposes unknown dynamic errors', async () => {
    await renderLoaded();
    await openVariablesPanel();
    fireEvent.click(within(panel()).getByRole('button', { name: '添加变量' }));
    fireEvent.change(within(panel()).getByLabelText('变量名 3'), {
      target: { value: '$foo' },
    });
    fireEvent.click(within(panel()).getByRole('button', { name: '保存变量' }));
    await waitFor(() => expect(toastElement('variables')?.textContent).toContain('启用的变量名'));
    expect(within(toastElement('variables') as HTMLElement).getByText(/变量行 #3/)).toBeTruthy();
    expect(desktopClient.globalsUpdate).not.toHaveBeenCalled();

    vi.mocked(desktopClient.requestExecute).mockRejectedValueOnce(
      apiError('VARIABLE_UNRESOLVED', 'Unresolved variable references', [
        { field: 'url', message: 'Unresolved variable: $foo' },
      ]),
    );
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(toastElement('field')?.textContent).toContain('$foo'));
    expect(toastElement('field')?.textContent).toContain('URL 字段');
    expect(toastElement('field')?.textContent).not.toContain(SECRET_TEXT);
  });

  const fieldCases: Array<{
    label: string;
    field: string;
    errorTab: 'params' | 'headers' | 'body' | null;
    description: string;
    selector: string;
    definition: RequestDefinition;
  }> = [
    {
      label: 'url',
      field: 'url',
      errorTab: null,
      description: 'URL 字段',
      selector: '[data-field="url"]',
      definition: baseDefinition,
    },
    {
      label: 'query',
      field: 'query[0].value',
      errorTab: 'params',
      description: '查询参数 #1 · 值',
      selector: '[data-kv-kind="query"] [data-kv-row="0"] .kv-value',
      definition: {
        ...baseDefinition,
        query: [{ key: 'q', value: '{{missing}}', enabled: true }],
      },
    },
    {
      label: 'pathParams',
      field: 'pathParams[0].value',
      errorTab: 'params',
      description: 'Path 参数 #1 · 值',
      selector: '[data-kv-kind="pathParams"] [data-kv-row="0"] .kv-value',
      definition: {
        ...baseDefinition,
        pathParams: [{ key: 'id', value: '{{missing}}', enabled: true }],
      },
    },
    {
      label: 'headers',
      field: 'headers[1].key',
      errorTab: 'headers',
      description: '请求头 #2 · 名称',
      selector: '[data-kv-kind="headers"] [data-kv-row="1"] .kv-key',
      definition: {
        ...baseDefinition,
        headers: [
          { key: 'Accept', value: 'application/json', enabled: true },
          { key: '{{missing}}', value: 'v', enabled: true },
        ],
      },
    },
    {
      label: 'body',
      field: 'body',
      errorTab: 'body',
      description: '正文',
      selector: '[data-field="body"]',
      definition: { ...baseDefinition, bodyKind: 'raw', body: '{{missing}}' },
    },
    {
      label: 'formFields',
      field: 'formFields[0].value',
      errorTab: 'body',
      description: '表单字段 #1 · 值',
      selector: '[data-kv-kind="formFields"] [data-kv-row="0"] .kv-value',
      definition: {
        ...baseDefinition,
        bodyKind: 'formUrlEncoded',
        formFields: [{ key: 'f', value: '{{missing}}', enabled: true }],
      },
    },
    {
      label: 'multipartFields',
      field: 'multipartFields[0].value',
      errorTab: 'body',
      description: 'Multipart 文本字段 #1',
      selector: '.multipart-row[data-multipart-row="0"] .multipart-value',
      definition: {
        ...baseDefinition,
        bodyKind: 'formData',
        multipartFields: [
          {
            key: 'part',
            kind: 'text',
            value: '{{missing}}',
            fileName: null,
            contentType: null,
            enabled: true,
          },
        ],
      },
    },
    {
      label: 'graphqlVariables',
      field: 'graphqlVariables',
      errorTab: 'body',
      description: 'GraphQL 变量',
      selector: '[data-field="graphqlVariables"]',
      definition: {
        ...baseDefinition,
        bodyKind: 'graphql',
        body: 'query Q { ok }',
        graphqlVariables: '{"v":"{{missing}}"}',
      },
    },
  ];

  for (const testCase of fieldCases) {
    it(`focuses and highlights the unresolved ${testCase.label} field without sending a request`, async () => {
      vi.mocked(desktopClient.requestLoad).mockResolvedValue(testCase.definition);
      vi.mocked(desktopClient.requestExecute).mockRejectedValueOnce(
        apiError('VARIABLE_UNRESOLVED', 'Unresolved variable references', [
          { field: testCase.field, message: 'Unresolved variable: missing' },
        ]),
      );
      await renderLoaded();
      fireEvent.click(screen.getByRole('button', { name: '发送' }));
      await waitFor(() => expect(toastElement('field')?.textContent).toContain('missing'));
      const toast = toastElement('field') as HTMLElement;
      expect(toast.textContent).toContain('Unresolved variable: missing');
      expect(toast.textContent).toContain(testCase.description);
      expect(toast.textContent).not.toContain('http://127.0.0.1:8787/ok');
      expect(toast.textContent).not.toContain(SECRET_TEXT);
      if (testCase.errorTab !== null) {
        const tabName =
          testCase.errorTab === 'params'
            ? '参数'
            : testCase.errorTab === 'headers'
              ? '请求头'
              : '请求正文';
        await waitFor(() =>
          expect(screen.getByRole('tab', { name: tabName }).getAttribute('aria-selected')).toBe(
            'true',
          ),
        );
      }
      await waitFor(() => {
        const target = document.querySelector<HTMLElement>(testCase.selector);
        expect(target).not.toBeNull();
        expect(document.activeElement).toBe(target);
        expect(target?.classList.contains('variable-unresolved-target')).toBe(true);
        expect(target?.getAttribute('data-variable-unresolved')).toBe('true');
      });
      expect(desktopClient.requestExecute).toHaveBeenCalledTimes(1);
      expect(desktopClient.historyList).not.toHaveBeenCalledWith(
        expect.objectContaining({ cursor: 'should-not-happen' }),
      );
    });
  }
});
