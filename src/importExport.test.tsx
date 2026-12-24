import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import type {
  ApiError,
  ImportApplyParams,
  ImportApplyResponse,
  ImportPlanCreateParams,
  ImportPlanResponse,
  NetworkLoadResponse,
  RequestDefinition,
  RequestExportCurlResponse,
  WorkspaceOpenResponse,
} from './contract/generated';
import { IPC_CONTRACT_VERSION } from './contract/generated';
import {
  buildImportPlanParams,
  deriveCurlFileName,
  filterDiagnostics,
  importedRequestLocation,
  updateVariableValue,
} from './features/importExport/importExportModel';
import { importExportMessages } from './features/importExport/messages';
import { apiErrorText } from './features/toast/errorMapping';
import { translate } from './i18n';
import { blankDraft } from './workbench';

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
    importPlanCreate: vi.fn(),
    importPlanDiscard: vi.fn(),
    importApply: vi.fn(),
    requestExportCurl: vi.fn(),
  },
  createEventChannel: vi.fn(),
}));

const healthOk = {
  status: 'ready' as const,
  contractVersion: IPC_CONTRACT_VERSION,
  timestamp: '2026-12-24T00:00:00Z',
};

const baseDefinition: RequestDefinition = {
  formatVersion: 1,
  id: 'req-1',
  revision: 'rev-1',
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

const baseWorkspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-1',
  workspaceName: 'Local Workspace',
  formatVersion: 1,
  collections: [
    {
      id: 'col-default',
      name: 'Default',
      revision: null,
      nodes: [{ kind: 'request', requestId: 'req-1' }],
      requestIds: ['req-1'],
    },
  ],
  requests: [{ id: 'req-1', method: 'GET', url: 'http://127.0.0.1:8787/ok', revision: 'rev-1' }],
};

const networkSettings = {
  followRedirects: true,
  maxRedirects: 5,
  preserveMethodOnRedirect: false,
  preserveAuthorizationOnCrossHost: false,
  removeRefererOnRedirect: true,
  retry: {
    maxAttempts: 1,
    backoffMs: '100',
    maxBackoffMs: '1000',
    jitter: false,
    totalDeadlineMs: null,
    allowNonIdempotent: false,
  },
  tls: { insecureSkipVerify: false },
  proxy: { mode: 'none' as const, url: null, noProxy: [] },
  cookieJar: { enabled: true, domainsAllowlist: [] },
};

const networkLoadResponse: NetworkLoadResponse = {
  revision: null,
  settings: networkSettings,
  certificates: { caConfigured: false, clientIdentityConfigured: false },
};

const environmentList = {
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

function apiError(code: string, message = 'error'): ApiError {
  return { code, message, retryable: false, fieldErrors: [], details: null };
}

function blobText(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result ?? ''));
    reader.onerror = () => reject(reader.error ?? new Error('read failed'));
    reader.readAsText(blob);
  });
}

function makePlan(overrides: Partial<ImportPlanResponse> = {}): ImportPlanResponse {
  return {
    planId: 'imp-1',
    format: 'curl',
    version: 'curl',
    sourceName: 'Pasted input',
    collectionName: 'cURL Import',
    collectionNameExists: false,
    items: [
      {
        itemId: 'item-1',
        sourcePath: 'curl',
        folderPath: [],
        name: 'Complete Request',
        method: 'GET',
        url: 'https://example.test/complete',
        selected: true,
        status: 'complete',
        diagnostics: [],
      },
      {
        itemId: 'item-2',
        sourcePath: 'curl.2',
        folderPath: ['Folder'],
        name: 'Partial Request',
        method: 'POST',
        url: 'https://example.test/partial',
        selected: true,
        status: 'partial',
        diagnostics: [
          {
            category: 'lostScript',
            sourcePath: 'event[0]',
            message: 'Script preserved but not executed',
            preserved: true,
          },
          {
            category: 'unrecognizedAuth',
            sourcePath: 'auth',
            message: 'Auth omitted',
            preserved: false,
          },
          {
            category: 'variableToConfirm',
            sourcePath: 'url',
            message: 'Confirm baseUrl',
            preserved: false,
          },
          {
            category: 'sourceConflict',
            sourcePath: 'url',
            message: 'Query definition mismatch',
            preserved: false,
          },
        ],
      },
      {
        itemId: 'item-3',
        sourcePath: 'curl.3',
        folderPath: [],
        name: 'Unsupported Request',
        method: 'TRACE',
        url: '',
        selected: false,
        status: 'unsupported',
        diagnostics: [
          {
            category: 'unsupported',
            sourcePath: 'curl.3',
            message: 'Method not supported',
            preserved: false,
          },
        ],
      },
    ],
    collectionVariables: [{ key: 'baseUrl', value: 'https://suggested.test', enabled: true }],
    variablesToConfirm: [
      { key: 'baseUrl', suggestedValue: 'https://suggested.test', sourcePath: 'url' },
    ],
    mappingReport: {
      summary: {
        total: 6,
        complete: 2,
        partial: 1,
        unsupported: 2,
        lostScript: 1,
        unrecognizedAuth: 1,
        variableToConfirm: 1,
        sourceConflict: 1,
        targetConstraint: 0,
      },
      entries: [
        {
          category: 'complete',
          sourcePath: 'curl',
          message: 'Imported completely',
          preserved: false,
        },
        {
          category: 'partial',
          sourcePath: 'curl.2',
          message: 'Imported with diagnostics',
          preserved: false,
        },
        {
          category: 'lostScript',
          sourcePath: 'event[0]',
          message: 'Script preserved but not executed',
          preserved: true,
        },
        {
          category: 'unrecognizedAuth',
          sourcePath: 'auth',
          message: 'Auth omitted',
          preserved: false,
        },
        {
          category: 'variableToConfirm',
          sourcePath: 'url',
          message: 'Confirm baseUrl',
          preserved: false,
        },
        {
          category: 'sourceConflict',
          sourcePath: 'url',
          message: 'Query definition mismatch',
          preserved: false,
        },
      ],
    },
    conflicts: [],
    ...overrides,
  };
}

function makeApplied(): ImportApplyResponse {
  const workspace: WorkspaceOpenResponse = {
    ...baseWorkspace,
    collections: [
      ...baseWorkspace.collections,
      {
        id: 'col-imported',
        name: 'My Import',
        revision: 'rev-col-imported',
        nodes: [{ kind: 'request', requestId: 'req-imported' }],
        requestIds: ['req-imported'],
      },
    ],
    requests: [
      ...baseWorkspace.requests,
      {
        id: 'req-imported',
        name: 'Complete Request',
        method: 'GET',
        url: 'https://example.test/complete',
        revision: 'rev-imported',
      },
    ],
  };
  return {
    collectionId: 'col-imported',
    collectionName: 'My Import',
    created: [
      {
        itemId: 'item-1',
        requestId: 'req-imported',
        name: 'Complete Request',
        sourcePath: 'curl',
      },
    ],
    skipped: [
      {
        itemId: 'item-2',
        sourcePath: 'curl.2',
        reason: 'sourceConflict',
        existingRequestId: 'req-existing',
      },
    ],
    conflicts: [
      {
        itemId: 'item-2',
        sourcePath: 'curl.2',
        sourceKind: 'curl',
        sourceKey: 'curl:abc',
        existingRequestId: 'req-existing',
        action: 'skip',
      },
    ],
    mappingReport: makePlan().mappingReport,
    workspace,
    firstRequestId: 'req-imported',
  };
}

async function renderReadyApp() {
  render(<App />);
  await waitFor(() =>
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).not.toBe(''),
  );
}

async function openImportPanel() {
  fireEvent.click(screen.getByRole('button', { name: '导入 / 导出' }));
  await waitFor(() => expect(document.getElementById('import-export-panel')).not.toBeNull());
  return document.getElementById('import-export-panel') as HTMLElement;
}

describe('V0.1-011 import/export UI', () => {
  beforeEach(() => {
    vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(baseWorkspace);
    vi.mocked(desktopClient.requestLoad)
      .mockReset()
      .mockImplementation((params) =>
        Promise.resolve({
          ...baseDefinition,
          id: params.requestId,
          name: params.requestId === 'req-imported' ? 'Complete Request' : undefined,
          url:
            params.requestId === 'req-imported'
              ? 'https://example.test/complete'
              : baseDefinition.url,
        }),
      );
    vi.mocked(desktopClient.requestSave).mockReset().mockResolvedValue(baseDefinition);
    vi.mocked(desktopClient.historyList)
      .mockReset()
      .mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(environmentList);
    vi.mocked(desktopClient.authList).mockReset().mockResolvedValue({ authConfigs: [] });
    vi.mocked(desktopClient.networkLoad).mockReset().mockResolvedValue(networkLoadResponse);
    vi.mocked(desktopClient.cookieJarList).mockReset().mockResolvedValue({ cookies: [] });
    vi.mocked(desktopClient.importPlanCreate).mockReset();
    vi.mocked(desktopClient.importPlanDiscard).mockReset().mockResolvedValue({ discarded: true });
    vi.mocked(desktopClient.importApply).mockReset();
    vi.mocked(desktopClient.requestExportCurl).mockReset();
    Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
  });

  afterEach(() => {
    cleanup();
    vi.restoreAllMocks();
  });

  it('parses pasted cURL, filters diagnostics, edits variables and applies with selected items', async () => {
    vi.mocked(desktopClient.importPlanCreate).mockResolvedValue(makePlan());
    vi.mocked(desktopClient.importApply).mockResolvedValue(makeApplied());
    await renderReadyApp();
    const panel = await openImportPanel();
    const textarea = within(panel).getByLabelText('粘贴 cURL 或文本');
    fireEvent.change(textarea, {
      target: { value: "curl -X POST 'https://example.test/partial'" },
    });
    fireEvent.click(within(panel).getByRole('button', { name: '解析预览' }));
    await waitFor(() => expect(desktopClient.importPlanCreate).toHaveBeenCalledTimes(1));
    const createParams = vi.mocked(desktopClient.importPlanCreate).mock
      .calls[0][0] as ImportPlanCreateParams;
    expect(createParams).toEqual({
      expectedKind: 'auto',
      files: [],
      text: "curl -X POST 'https://example.test/partial'",
    });
    await waitFor(() => expect(within(panel).getByText('导入预览')).toBeTruthy());
    expect(within(panel).getByText(/版本: curl/)).toBeTruthy();
    expect(within(panel).getByText('6')).toBeTruthy();

    const filter = within(panel).getByLabelText('诊断筛选');
    fireEvent.change(filter, { target: { value: 'lostScript' } });
    expect(panel.querySelectorAll('[data-category="lostScript"]').length).toBeGreaterThan(0);
    expect(panel.querySelectorAll('[data-category="unrecognizedAuth"]').length).toBe(0);

    const variableInput = within(panel).getByLabelText('待确认变量 baseUrl');
    fireEvent.change(variableInput, { target: { value: 'https://override.test' } });
    fireEvent.change(within(panel).getByLabelText('新集合名称'), {
      target: { value: 'My Import' },
    });
    fireEvent.change(within(panel).getByLabelText('冲突策略'), { target: { value: 'keepBoth' } });
    const partialCheckbox = within(panel).getByLabelText('导入条目 Partial Request');
    fireEvent.click(partialCheckbox);

    fireEvent.click(within(panel).getByRole('button', { name: '应用导入' }));
    await waitFor(() => expect(desktopClient.importApply).toHaveBeenCalledTimes(1));
    const applyParams = vi.mocked(desktopClient.importApply).mock.calls[0][0] as ImportApplyParams;
    expect(applyParams.planId).toBe('imp-1');
    expect(applyParams.selectedItemIds).toEqual(['item-1']);
    expect(applyParams.collectionName).toBe('My Import');
    expect(applyParams.conflictPolicy).toBe('keepBoth');
    expect(applyParams.variables).toEqual([
      { key: 'baseUrl', value: 'https://override.test', enabled: true },
    ]);
    await waitFor(() => expect(within(panel).getByText('应用结果')).toBeTruthy());
    expect(within(panel).getByText('My Import')).toBeTruthy();
    expect(within(panel).getByText(/新建请求 \(1\)/)).toBeTruthy();
    expect(within(panel).getByText(/跳过条目 \(1\)/)).toBeTruthy();
    await waitFor(() =>
      expect(desktopClient.requestLoad).toHaveBeenLastCalledWith({ requestId: 'req-imported' }),
    );
  });

  it('keeps preview on apply error and discards the server plan on request', async () => {
    vi.mocked(desktopClient.importPlanCreate).mockResolvedValue(makePlan());
    vi.mocked(desktopClient.importApply).mockRejectedValue(
      apiError('IMPORT_CONFLICT', 'collection exists'),
    );
    await renderReadyApp();
    const panel = await openImportPanel();
    fireEvent.change(within(panel).getByLabelText('粘贴 cURL 或文本'), {
      target: { value: "curl 'https://example.test/'" },
    });
    fireEvent.click(within(panel).getByRole('button', { name: '解析预览' }));
    await waitFor(() => expect(within(panel).getByText('导入预览')).toBeTruthy());
    fireEvent.click(within(panel).getByRole('button', { name: '应用导入' }));
    await waitFor(() => expect(screen.getByText(/新集合名称已存在/)).toBeTruthy());
    expect(within(panel).getByText('导入预览')).toBeTruthy();
    expect((within(panel).getByLabelText('待确认变量 baseUrl') as HTMLInputElement).value).toBe(
      'https://suggested.test',
    );
    fireEvent.click(within(panel).getByRole('button', { name: '丢弃预览' }));
    await waitFor(() =>
      expect(desktopClient.importPlanDiscard).toHaveBeenCalledWith({ planId: 'imp-1' }),
    );
    await waitFor(() => expect(within(panel).queryByText('导入预览')).toBeNull());
  });

  it('handles parse errors without losing the input and supports local files and directories', async () => {
    vi.mocked(desktopClient.importPlanCreate)
      .mockRejectedValueOnce(apiError('IMPORT_TOO_LARGE', 'too large'))
      .mockResolvedValue(makePlan());
    await renderReadyApp();
    const panel = await openImportPanel();
    const fileInput = within(panel).getByLabelText('选择本地文件') as HTMLInputElement;
    const file = new File(["curl 'https://example.test/file'"], 'cmd.sh', { type: 'text/plain' });
    fireEvent.change(fileInput, { target: { files: [file] } });
    await waitFor(() => expect(within(panel).getByText('cmd.sh')).toBeTruthy());
    fireEvent.click(within(panel).getByRole('button', { name: '解析预览' }));
    await waitFor(() => expect(screen.getByText(/导入内容超出大小或数量限制/)).toBeTruthy());
    expect((within(panel).getByLabelText('粘贴 cURL 或文本') as HTMLTextAreaElement).value).toBe(
      '',
    );
    fireEvent.click(within(panel).getByRole('button', { name: '解析预览' }));
    await waitFor(() => expect(within(panel).getByText('导入预览')).toBeTruthy());
    const params = vi.mocked(desktopClient.importPlanCreate).mock
      .calls[1][0] as ImportPlanCreateParams;
    expect(params.files).toEqual([{ path: 'cmd.sh', content: "curl 'https://example.test/file'" }]);
    expect(params.text).toBeUndefined();

    const dirInput = within(panel).getByLabelText('选择 Postman v3 目录') as HTMLInputElement;
    expect(dirInput.hasAttribute('webkitdirectory')).toBe(true);
    const definition = new File(['$kind: collection\nname: Dir\n'], 'definition.yaml');
    Object.defineProperty(definition, 'webkitRelativePath', {
      value: 'Root/.resources/definition.yaml',
    });
    fireEvent.change(dirInput, { target: { files: [definition] } });
    await waitFor(() => expect(within(panel).getByText(/Root\/.resources/)).toBeTruthy());
    fireEvent.change(within(panel).getByLabelText('来源格式'), { target: { value: 'postmanV3' } });
    fireEvent.click(within(panel).getByRole('button', { name: '解析预览' }));
    await waitFor(() => expect(desktopClient.importPlanCreate).toHaveBeenCalledTimes(3));
    const dirParams = vi.mocked(desktopClient.importPlanCreate).mock
      .calls[2][0] as ImportPlanCreateParams;
    expect(dirParams.expectedKind).toBe('postmanV3');
    expect(dirParams.files[0].path).toBe('Root/.resources/definition.yaml');
    expect(dirParams.text).toBeUndefined();
  });

  it('guards unsaved input with safe confirmation, Escape and focus restoration', async () => {
    await renderReadyApp();
    const panel = await openImportPanel();
    const closeButton = within(panel).getByLabelText('关闭导入导出面板');
    expect(document.activeElement).toBe(closeButton);
    fireEvent.change(within(panel).getByLabelText('粘贴 cURL 或文本'), {
      target: { value: "curl 'https://example.test/'" },
    });
    fireEvent.click(closeButton);
    await waitFor(() => expect(screen.getByRole('alertdialog')).toBeTruthy());
    const confirm = screen.getByRole('alertdialog');
    expect(confirm.textContent).toContain('导入预览或输入尚未应用，是否丢弃？');
    expect(document.activeElement).toBe(within(confirm).getByRole('button', { name: '保留预览' }));
    fireEvent.keyDown(confirm, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(document.getElementById('import-export-panel')).not.toBeNull();

    fireEvent.click(closeButton);
    await waitFor(() => expect(screen.getByRole('alertdialog')).toBeTruthy());
    fireEvent.click(screen.getByRole('button', { name: '丢弃并关闭' }));
    await waitFor(() => expect(document.getElementById('import-export-panel')).toBeNull());
    expect(document.activeElement).toBe(screen.getByRole('button', { name: '导入 / 导出' }));
  });

  it('is mutually exclusive with the network panel and discards a parsed plan when switching', async () => {
    vi.mocked(desktopClient.importPlanCreate).mockResolvedValue(makePlan());
    await renderReadyApp();
    const panel = await openImportPanel();
    fireEvent.change(within(panel).getByLabelText('粘贴 cURL 或文本'), {
      target: { value: "curl 'https://example.test/'" },
    });
    fireEvent.click(within(panel).getByRole('button', { name: '解析预览' }));
    await waitFor(() => expect(within(panel).getByText('导入预览')).toBeTruthy());
    const networkButton = screen.getByRole('button', { name: '网络' });
    fireEvent.click(networkButton);
    await waitFor(() => expect(screen.getByRole('alertdialog')).toBeTruthy());
    fireEvent.click(screen.getByRole('button', { name: '保留预览' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(document.getElementById('network-panel')).toBeNull();
    expect(document.getElementById('import-export-panel')).not.toBeNull();

    fireEvent.click(networkButton);
    await waitFor(() => expect(screen.getByRole('alertdialog')).toBeTruthy());
    fireEvent.click(screen.getByRole('button', { name: '丢弃并关闭' }));
    await waitFor(() => expect(document.getElementById('network-panel')).not.toBeNull());
    expect(document.getElementById('import-export-panel')).toBeNull();
    expect(desktopClient.importPlanDiscard).toHaveBeenCalledWith({ planId: 'imp-1' });
  });

  it('exports current cURL with clipboard/download and shows redacted diagnostics', async () => {
    const exported: RequestExportCurlResponse = {
      curl: "# AUTH_NOT_EXPORTED: configure manually\ncurl -X 'GET' 'http://127.0.0.1:8787/ok' -H 'Authorization: [REDACTED]'",
      redactedFields: ['auth', 'headers.Authorization', 'url.query.token'],
      diagnostics: [
        {
          category: 'unrecognizedAuth',
          sourcePath: 'auth',
          message: 'AUTH_NOT_EXPORTED: auth config not resolved',
          preserved: false,
        },
      ],
      authNotExported: true,
    };
    vi.mocked(desktopClient.requestExportCurl).mockResolvedValue(exported);
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText } });
    const createObjectURL = vi.fn((_blob: Blob) => 'blob:curl');
    Object.defineProperty(URL, 'createObjectURL', { configurable: true, value: createObjectURL });
    Object.defineProperty(URL, 'revokeObjectURL', { configurable: true, value: vi.fn() });
    const clickSpy = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {});
    let downloadName = '';
    Object.defineProperty(HTMLAnchorElement.prototype, 'download', {
      configurable: true,
      get: () => downloadName,
      set: (value: string) => {
        downloadName = value;
      },
    });
    await renderReadyApp();
    const panel = await openImportPanel();
    fireEvent.click(within(panel).getByRole('button', { name: '复制 cURL' }));
    await waitFor(() => expect(writeText).toHaveBeenCalledWith(exported.curl));
    expect(desktopClient.requestExportCurl).toHaveBeenCalledWith({ draft: expect.any(Object) });
    expect(within(panel).getByText(/认证配置未导出/)).toBeTruthy();
    expect(within(panel).getByText('headers.Authorization')).toBeTruthy();
    expect((within(panel).getByLabelText('cURL 命令') as HTMLTextAreaElement).value).toBe(
      exported.curl,
    );
    expect(within(panel).getAllByText(/AUTH_NOT_EXPORTED/).length).toBeGreaterThan(0);

    fireEvent.click(within(panel).getByRole('button', { name: '下载 .sh' }));
    await waitFor(() => expect(createObjectURL).toHaveBeenCalledTimes(1));
    expect(downloadName).toBe('ok.sh');
    expect(clickSpy).toHaveBeenCalled();
    const blob = createObjectURL.mock.calls[0][0] as Blob;
    expect(await blobText(blob)).toBe(exported.curl);
  });

  it('maps export errors and renders English copy', async () => {
    vi.mocked(desktopClient.requestExportCurl).mockRejectedValue(
      apiError('EXPORT_INVALID', 'invalid'),
    );
    await renderReadyApp();
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    fireEvent.click(screen.getByRole('button', { name: 'Import / Export' }));
    const panel = document.getElementById('import-export-panel') as HTMLElement;
    expect(within(panel).getByText('Source format')).toBeTruthy();
    expect(within(panel).getByRole('button', { name: 'Parse preview' })).toBeTruthy();
    fireEvent.click(within(panel).getByRole('button', { name: 'Copy cURL' }));
    await waitFor(() =>
      expect(screen.getByText(/Current request cannot be exported as cURL/)).toBeTruthy(),
    );
  });

  it('has paired zh/en message keys and maps all new error codes', () => {
    expect(Object.keys(importExportMessages.zh).sort()).toEqual(
      Object.keys(importExportMessages.en).sort(),
    );
    const codes = [
      'IMPORT_INVALID',
      'IMPORT_UNSUPPORTED',
      'IMPORT_TOO_LARGE',
      'IMPORT_PLAN_NOT_FOUND',
      'IMPORT_PLAN_EXPIRED',
      'IMPORT_CONFLICT',
      'EXPORT_INVALID',
    ];
    for (const code of codes) {
      for (const language of ['zh', 'en'] as const) {
        const text = apiErrorText(apiError(code), (key) => translate(language, key));
        expect(text.length).toBeGreaterThan(0);
        expect(text).not.toBe('error');
      }
    }
  });

  it('model helpers build params, filter diagnostics, edit variables and name downloads', () => {
    expect(
      buildImportPlanParams({
        expectedKind: 'auto',
        displayName: '  ',
        text: "curl 'https://x'",
        files: [],
      }),
    ).toEqual({ expectedKind: 'auto', files: [], text: "curl 'https://x'" });
    expect(
      buildImportPlanParams({
        expectedKind: 'openapi',
        displayName: ' API ',
        text: 'ignored',
        files: [{ path: 'openapi.yaml', content: 'openapi: 3.0.0' }],
      }),
    ).toEqual({
      expectedKind: 'openapi',
      displayName: 'API',
      files: [{ path: 'openapi.yaml', content: 'openapi: 3.0.0' }],
    });
    expect(filterDiagnostics(makePlan().items[1].diagnostics, 'lostScript')).toHaveLength(1);
    expect(updateVariableValue([{ key: 'a', value: '1', enabled: true }], 'a', '2')).toEqual([
      { key: 'a', value: '2', enabled: true },
    ]);
    expect(updateVariableValue([], 'b', '3')).toEqual([{ key: 'b', value: '3', enabled: true }]);
    const draft = blankDraft();
    draft.method = 'POST';
    draft.url = 'https://example.test/users/import';
    expect(deriveCurlFileName(draft)).toBe('import.sh');
    draft.name = 'Bad/Name * Test';
    expect(deriveCurlFileName(draft)).toBe('Bad-Name-Test.sh');
    const location = importedRequestLocation(
      {
        ...baseWorkspace,
        collections: [
          {
            id: 'col-1',
            name: 'Nested',
            revision: 'rev-1',
            nodes: [
              {
                kind: 'folder',
                id: 'fld-1',
                name: 'A',
                children: [
                  {
                    kind: 'folder',
                    id: 'fld-2',
                    name: 'B',
                    children: [{ kind: 'request', requestId: 'req-2' }],
                  },
                ],
              },
            ],
            requestIds: ['req-2'],
          },
        ],
      },
      'col-1',
      'req-2',
    );
    expect(location).toEqual({
      collectionKey: 'collection:col-1',
      folderIds: ['fld-1', 'fld-2'],
      folderId: 'fld-2',
    });
  });
});
