import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import type {
  ApiError,
  CookieView,
  EnvironmentListResponse,
  NetworkLoadResponse,
  NetworkSettings,
  PlainVariableScope,
  RequestDefinition,
  WorkspaceOpenResponse,
} from './contract/generated';
import {
  cleanRequestNetwork,
  DEFAULT_NETWORK_SETTINGS,
  isValidHostPattern,
  isValidProxyUrl,
  parseOptionalCount,
  parsePatternList,
  parseTriState,
  triStateValue,
  validateNetworkSettings,
  validateRequestNetwork,
} from './features/network/networkModel';
import { draftFromDefinition, draftFromExample, savedExampleRequestFromDraft } from './workbench';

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

const timestamp = '2026-12-21T00:00:00Z';
const healthOk = { status: 'ready' as const, contractVersion: '2', timestamp };
const emptyEnvironments: EnvironmentListResponse = {
  environments: [],
  activeEnvironmentId: null,
};
const globalsEmpty: PlainVariableScope = { variables: [], revision: null };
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
const workspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-net',
  workspaceName: 'Local Workspace',
  formatVersion: 1,
  collections: [
    {
      id: 'col-default',
      name: 'Default',
      revision: 'rev-col',
      nodes: [{ kind: 'request', requestId: 'req-a' }],
      requestIds: ['req-a'],
    },
  ],
  requests: [{ id: 'req-a', name: 'A Request', method: 'GET', url: defA.url, revision: 'rev-a' }],
};

const defaultSettings: NetworkSettings = {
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
};
const loadResponse = (
  revision: string | null = null,
  settings = defaultSettings,
): NetworkLoadResponse => ({
  revision,
  settings,
  certificates: { caConfigured: false, clientIdentityConfigured: false },
});
const cookie: CookieView = {
  domain: 'example.test',
  path: '/',
  name: 'sid',
  valueMasked: '••••',
  secure: true,
  httpOnly: true,
  sameSite: 'Lax',
  hostOnly: true,
  expiresAt: null,
};

function apiError(
  code: string,
  message = 'error',
  fieldErrors: ApiError['fieldErrors'] = [],
): ApiError {
  return { code, message, retryable: false, fieldErrors, details: null };
}

function panel(): HTMLElement {
  const element = document.getElementById('network-panel');
  if (!(element instanceof HTMLElement)) throw new Error('network panel missing');
  return element;
}
function toast(key: string): HTMLElement | null {
  const element = document.querySelector(`.toast[data-toast-key="${key}"]`);
  return element instanceof HTMLElement ? element : null;
}

async function renderLoaded() {
  render(<App />);
  await waitFor(() =>
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(defA.url),
  );
}

async function openNetworkPanel() {
  fireEvent.click(screen.getByRole('button', { name: '网络' }));
  await waitFor(() => expect(panel()).toBeTruthy());
  await waitFor(() => expect(within(panel()).getByLabelText('最大重定向次数')).toBeTruthy());
}

describe('V0.1-009 network settings panel and request network tab', () => {
  beforeEach(() => {
    window.localStorage.clear();
    vi.clearAllMocks();
    vi.mocked(desktopClient.healthCheck).mockResolvedValue(healthOk);
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(workspace);
    vi.mocked(desktopClient.requestLoad).mockResolvedValue(defA);
    vi.mocked(desktopClient.requestSave).mockImplementation(async (params) => ({
      ...defA,
      id: params.draft.id ?? 'req-a',
      revision: 'rev-saved',
      url: params.draft.url,
      variables: params.draft.variables,
      ...(params.draft.network !== undefined ? { network: params.draft.network } : {}),
    }));
    vi.mocked(desktopClient.requestExecute).mockResolvedValue({ executionId: 'exec-1' });
    vi.mocked(desktopClient.requestCancel).mockResolvedValue({
      executionId: 'exec-1',
      outcome: 'requested',
    });
    vi.mocked(desktopClient.historyList).mockResolvedValue({ items: [], nextCursor: null });
    vi.mocked(desktopClient.executionReadBody).mockReset();
    vi.mocked(desktopClient.environmentList).mockResolvedValue(emptyEnvironments);
    vi.mocked(desktopClient.authList).mockResolvedValue({ authConfigs: [] });
    vi.mocked(desktopClient.exampleList).mockResolvedValue({
      requestId: 'req-a',
      examples: [],
    });
    vi.mocked(desktopClient.exampleDelete).mockResolvedValue({
      requestId: 'req-a',
      examples: [],
    });
    vi.mocked(desktopClient.globalsLoad).mockResolvedValue(globalsEmpty);
    vi.mocked(desktopClient.globalsUpdate).mockImplementation(async ({ variables }) => ({
      variables,
      revision: 'rev-g2',
    }));
    vi.mocked(desktopClient.collectionVariablesLoad).mockResolvedValue({
      variables: [],
      revision: null,
    });
    vi.mocked(desktopClient.collectionVariablesUpdate).mockImplementation(
      async ({ variables }) => ({ variables, revision: 'rev-c2' }),
    );
    vi.mocked(desktopClient.networkLoad).mockResolvedValue(loadResponse());
    vi.mocked(desktopClient.networkUpdate).mockImplementation(async ({ settings }) => ({
      revision: 'rev-net-1',
      settings,
      certificates: { caConfigured: false, clientIdentityConfigured: false },
    }));
    vi.mocked(desktopClient.networkCertificateSet).mockResolvedValue({
      caConfigured: true,
      clientIdentityConfigured: false,
    });
    vi.mocked(desktopClient.networkCertificateClear).mockResolvedValue({
      caConfigured: false,
      clientIdentityConfigured: false,
    });
    vi.mocked(desktopClient.cookieJarList).mockResolvedValue({ cookies: [] });
    vi.mocked(desktopClient.cookieJarClear).mockResolvedValue({ cookies: [] });
    Object.defineProperty(window, '__TAURI_INTERNALS__', {
      configurable: true,
      value: {},
    });
  });

  afterEach(() => {
    cleanup();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  });

  it('loads, validates, saves, reverts and handles optimistic conflicts with reload', async () => {
    await renderLoaded();
    await openNetworkPanel();
    expect(desktopClient.networkLoad).toHaveBeenCalledTimes(1);
    const maxRedirects = within(panel()).getByLabelText('最大重定向次数') as HTMLInputElement;
    expect(maxRedirects.value).toBe('5');

    fireEvent.change(maxRedirects, { target: { value: '21' } });
    fireEvent.click(within(panel()).getByRole('button', { name: '保存网络设置' }));
    await waitFor(() => expect(toast('network')?.textContent).toContain('maxRedirects'));
    expect(desktopClient.networkUpdate).not.toHaveBeenCalled();

    fireEvent.change(maxRedirects, { target: { value: '3' } });
    fireEvent.click(within(panel()).getByLabelText('跳过 TLS 证书校验（不安全）'));
    expect(within(panel()).getByRole('alert').textContent).toContain('风险提示');
    fireEvent.click(within(panel()).getByRole('button', { name: '保存网络设置' }));
    await waitFor(() => expect(desktopClient.networkUpdate).toHaveBeenCalledTimes(1));
    expect(vi.mocked(desktopClient.networkUpdate).mock.calls[0][0]).toMatchObject({
      baseRevision: null,
      settings: { maxRedirects: 3, tls: { insecureSkipVerify: true } },
    });
    await waitFor(() => expect(toast('network')?.textContent).toContain('网络设置已保存'));
    expect(within(panel()).getByText('网络设置已保存')).toBeTruthy();

    fireEvent.click(within(panel()).getByLabelText('跟随重定向'));
    await waitFor(() => expect(within(panel()).getByText('网络设置未保存')).toBeTruthy());
    fireEvent.click(within(panel()).getByRole('button', { name: '还原' }));
    await waitFor(() =>
      expect((within(panel()).getByLabelText('跟随重定向') as HTMLInputElement).checked).toBe(true),
    );

    fireEvent.change(within(panel()).getByLabelText('最大重定向次数'), { target: { value: '4' } });
    vi.mocked(desktopClient.networkUpdate).mockRejectedValueOnce(apiError('SAVE_CONFLICT'));
    fireEvent.click(within(panel()).getByRole('button', { name: '保存网络设置' }));
    await waitFor(() => expect(toast('network')?.textContent).toContain('保存冲突'));
    expect((within(panel()).getByLabelText('最大重定向次数') as HTMLInputElement).value).toBe('4');
    expect(within(panel()).getByText('网络设置未保存')).toBeTruthy();
    const reloadedSettings = { ...defaultSettings, maxRedirects: 6 };
    vi.mocked(desktopClient.networkLoad).mockResolvedValueOnce(
      loadResponse('rev-net-2', reloadedSettings),
    );
    fireEvent.click(within(panel()).getByRole('button', { name: '重新加载' }));
    await waitFor(() =>
      expect((within(panel()).getByLabelText('最大重定向次数') as HTMLInputElement).value).toBe(
        '6',
      ),
    );
    expect(within(panel()).getByText('网络设置已保存')).toBeTruthy();
  });

  it('configures and clears session certificates without displaying PEM', async () => {
    await renderLoaded();
    await openNetworkPanel();
    const pem = '-----BEGIN CERTIFICATE-----\nSECRET-PEM-BODY\n-----END CERTIFICATE-----\n';
    const file = new File([pem], 'ca.pem', { type: 'text/plain' });
    const input = within(panel()).getByLabelText('选择 PEM 文件 自定义 CA 证书');
    fireEvent.change(input, { target: { files: [file] } });
    await waitFor(() =>
      expect(desktopClient.networkCertificateSet).toHaveBeenCalledWith({ kind: 'ca', pem }),
    );
    await waitFor(() => expect(within(panel()).getByText('已配置')).toBeTruthy());
    expect(panel().textContent).not.toContain('SECRET-PEM-BODY');
    expect(panel().textContent).toContain('仅保存在本次工作区会话内存');
    fireEvent.click(within(panel()).getByLabelText('清除证书 自定义 CA 证书'));
    await waitFor(() =>
      expect(desktopClient.networkCertificateClear).toHaveBeenCalledWith({ kind: 'ca' }),
    );
    await waitFor(() => expect(within(panel()).getAllByText('未配置').length).toBeGreaterThan(0));
  });

  it('shows masked cookie views and clears one domain or all cookies', async () => {
    vi.mocked(desktopClient.cookieJarList).mockResolvedValue({ cookies: [cookie] });
    vi.mocked(desktopClient.cookieJarClear).mockResolvedValueOnce({ cookies: [] });
    await renderLoaded();
    await openNetworkPanel();
    await waitFor(() => expect(within(panel()).getByText('example.test')).toBeTruthy());
    expect(panel().textContent).toContain('••••');
    expect(panel().textContent).not.toContain('raw-secret');
    fireEvent.click(within(panel()).getByRole('button', { name: '清除该域名 example.test' }));
    await waitFor(() =>
      expect(desktopClient.cookieJarClear).toHaveBeenCalledWith({ domain: 'example.test' }),
    );
    await waitFor(() => expect(within(panel()).getByText('当前没有会话 Cookie')).toBeTruthy());

    vi.mocked(desktopClient.cookieJarList).mockResolvedValue({ cookies: [cookie] });
    vi.mocked(desktopClient.cookieJarClear).mockResolvedValueOnce({ cookies: [] });
    fireEvent.click(within(panel()).getByRole('button', { name: '刷新 Cookie 列表' }));
    await waitFor(() => expect(within(panel()).getByText('example.test')).toBeTruthy());
    fireEvent.click(within(panel()).getByRole('button', { name: '清除全部 Cookie' }));
    await waitFor(() =>
      expect(desktopClient.cookieJarClear).toHaveBeenCalledWith({ domain: null }),
    );
  });

  it('edits request-level network overrides including explicit false and zero', async () => {
    await renderLoaded();
    fireEvent.click(screen.getByRole('tab', { name: '网络' }));
    await waitFor(() => expect(screen.getByText('请求级网络覆盖')).toBeTruthy());
    expect((screen.getByLabelText('跟随重定向') as HTMLSelectElement).value).toBe('inherit');
    fireEvent.change(screen.getByLabelText('跟随重定向'), { target: { value: 'false' } });
    fireEvent.change(screen.getByLabelText('最大重定向次数（覆盖）'), { target: { value: '0' } });
    fireEvent.change(screen.getByLabelText('最大尝试次数（覆盖）'), { target: { value: '2' } });
    fireEvent.change(screen.getByLabelText('跳过 TLS 证书校验（不安全）'), {
      target: { value: 'true' },
    });
    expect(screen.getByRole('alert').textContent).toContain('风险提示');
    expect(screen.getByText('未保存')).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));
    expect(vi.mocked(desktopClient.requestSave).mock.calls[0][0].draft.network).toEqual({
      followRedirects: false,
      maxRedirects: 0,
      retryMaxAttempts: 2,
      tlsInsecureSkipVerify: true,
    });
    fireEvent.change(screen.getByLabelText('跟随重定向'), { target: { value: 'inherit' } });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(2));
    expect(vi.mocked(desktopClient.requestSave).mock.calls[1][0].draft.network).toEqual({
      maxRedirects: 0,
      retryMaxAttempts: 2,
      tlsInsecureSkipVerify: true,
    });
  });

  it('round-trips request network overrides through saved example snapshots', () => {
    const base = {
      ...draftFromDefinition(defA),
      network: {
        followRedirects: false,
        maxRedirects: 0,
        proxyMode: 'direct' as const,
        cookieJarDisabled: true,
      },
    };
    const exampleRequest = savedExampleRequestFromDraft(base);
    const restored = draftFromExample(exampleRequest, draftFromDefinition(defA), 'req-a');
    expect(restored.network).toEqual(base.network);
    const old = { ...exampleRequest };
    delete old.network;
    expect(draftFromExample(old, draftFromDefinition(defA), 'req-a').network).toBeUndefined();
  });

  it('guards dirty close and panel switching with the shared confirmation toast', async () => {
    await renderLoaded();
    await openNetworkPanel();
    fireEvent.click(within(panel()).getByLabelText('跟随重定向'));
    fireEvent.keyDown(panel(), { key: 'Escape' });
    await waitFor(() => expect(toast('network-confirm')).not.toBeNull());
    const confirm = toast('network-confirm') as HTMLElement;
    expect(within(confirm).getByRole('button', { name: '保留草稿' })).toBeTruthy();
    expect(within(confirm).getByRole('button', { name: '放弃修改' })).toBeTruthy();
    fireEvent.click(within(confirm).getByRole('button', { name: '保留草稿' }));
    await waitFor(() => expect(toast('network-confirm')).toBeNull());
    expect(panel()).toBeTruthy();
    expect((within(panel()).getByLabelText('跟随重定向') as HTMLInputElement).checked).toBe(false);

    // Opening variables while network is dirty prompts before leaving network.
    fireEvent.click(screen.getByRole('button', { name: '变量' }));
    await waitFor(() => expect(toast('network-confirm')).not.toBeNull());
    expect(document.getElementById('variables-panel')).toBeNull();
    fireEvent.click(
      within(toast('network-confirm') as HTMLElement).getByRole('button', {
        name: '放弃修改',
      }),
    );
    await waitFor(() => expect(document.getElementById('variables-panel')).toBeTruthy());
    expect(document.getElementById('network-panel')).toBeNull();
  });

  it('supports English labels and focus return on clean close', async () => {
    await renderLoaded();
    await openNetworkPanel();
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    await waitFor(() =>
      expect(screen.getByRole('dialog', { name: 'Network settings' })).toBeTruthy(),
    );
    expect(within(panel()).getByRole('button', { name: 'Save network settings' })).toBeTruthy();
    fireEvent.keyDown(panel(), { key: 'Escape' });
    await waitFor(() => expect(document.getElementById('network-panel')).toBeNull());
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Network' })),
    );
  });

  it('refreshes the cookie list after a terminal execution', async () => {
    await renderLoaded();
    vi.mocked(desktopClient.cookieJarList).mockClear();
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (_params, onEvent) => {
      onEvent({
        executionId: 'exec-2',
        sequence: '1',
        timestamp,
        type: 'started',
      });
      onEvent({
        executionId: 'exec-2',
        sequence: '2',
        timestamp,
        type: 'completed',
        statusCode: 200,
        durationMs: '1',
        bodySizeBytes: '0',
        previewTruncated: false,
        previewInvalidUtf8: false,
      });
      return { executionId: 'exec-2' };
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(desktopClient.cookieJarList).toHaveBeenCalled());
  });
});

describe('networkModel validation and parsing', () => {
  it('validates default and boundary values with field errors', () => {
    expect(validateNetworkSettings(DEFAULT_NETWORK_SETTINGS)).toBeNull();
    const invalid = {
      ...DEFAULT_NETWORK_SETTINGS,
      maxRedirects: 21,
      retry: {
        ...DEFAULT_NETWORK_SETTINGS.retry,
        maxAttempts: 0,
        backoffMs: '60001',
        maxBackoffMs: '300001',
        totalDeadlineMs: '0',
      },
      proxy: {
        mode: 'custom' as const,
        url: 'http://user:pass@127.0.0.1:8080',
        noProxy: ['bad pattern'],
      },
      cookieJar: { enabled: true, domainsAllowlist: ['ftp://example.test'] },
    };
    const error = validateNetworkSettings(invalid);
    expect(error?.code).toBe('INVALID_INPUT');
    const fields = error?.fieldErrors.map((issue) => issue.field) ?? [];
    expect(fields).toEqual(
      expect.arrayContaining([
        'settings.maxRedirects',
        'settings.retry.maxAttempts',
        'settings.retry.backoffMs',
        'settings.retry.maxBackoffMs',
        'settings.retry.totalDeadlineMs',
        'settings.proxy.url',
        'settings.proxy.noProxy[0]',
        'settings.cookieJar.domainsAllowlist[0]',
      ]),
    );
  });

  it('validates requirement network override bounds', () => {
    expect(validateRequestNetwork(undefined)).toBeNull();
    expect(validateRequestNetwork({ maxRedirects: 0, retryMaxAttempts: 1 })).toBeNull();
    const error = validateRequestNetwork({ maxRedirects: 21, retryMaxAttempts: 0 });
    expect(error?.fieldErrors.map((issue) => issue.field)).toEqual([
      'network.maxRedirects',
      'network.retryMaxAttempts',
    ]);
  });

  it('parses host patterns, proxy URLs, tri-state values and explicit zero', () => {
    expect(isValidHostPattern('example.test')).toBe(true);
    expect(isValidHostPattern('*.example.test')).toBe(true);
    expect(isValidHostPattern('bad pattern')).toBe(false);
    expect(isValidHostPattern('http://example.test')).toBe(false);
    expect(isValidProxyUrl('http://127.0.0.1:8080')).toBe(true);
    expect(isValidProxyUrl('https://proxy.test:9443')).toBe(true);
    expect(isValidProxyUrl('socks5://127.0.0.1:1080')).toBe(false);
    expect(isValidProxyUrl('http://user:pass@proxy.test:8080')).toBe(false);
    expect(parsePatternList('a.test\n*.b.test, c.test')).toEqual(['a.test', '*.b.test', 'c.test']);
    expect(triStateValue(undefined)).toBe('inherit');
    expect(triStateValue(false)).toBe('false');
    expect(parseTriState('true')).toBe(true);
    expect(parseTriState('false')).toBe(false);
    expect(parseTriState('inherit')).toBeUndefined();
    expect(parseOptionalCount('0')).toBe(0);
    expect(parseOptionalCount('')).toBeUndefined();
    expect(parseOptionalCount('abc')).toBeUndefined();
    expect(cleanRequestNetwork({})).toBeUndefined();
    expect(cleanRequestNetwork({ followRedirects: false, maxRedirects: 0 })).toEqual({
      followRedirects: false,
      maxRedirects: 0,
    });
  });
});
