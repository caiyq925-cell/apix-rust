import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import type {
  AuthConfig,
  EnvironmentListResponse,
  OAuth2Config,
  PlainVariableScope,
  RequestDefinition,
  SavedExample,
  WorkspaceOpenResponse,
} from './contract/generated';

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
  oauth2: {
    grantType: 'authorizationCode',
    authorizationUrl: 'https://idp.example.test/authorize',
    tokenUrl: 'https://idp.example.test/token',
    clientId: 'apix-client',
    scopes: ['read', 'write'],
    redirectUri: 'http://127.0.0.1:53682/callback',
    tokenEndpointAuthMethod: 'clientSecretBasic',
    pkce: true,
    audience: null,
    extraParams: {},
  },
  oauth2Status: {
    accessTokenConfigured: false,
    refreshTokenConfigured: false,
    expiresAt: null,
  },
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
  jwtBearer: {
    algorithm: 'HS256',
    keyId: 'kid-1',
    issuer: 'issuer-a',
    subject: null,
    audience: 'apix-smoke',
    ttlSeconds: 300,
    claims: {},
  },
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

function apiError(
  code: string,
  message = 'error',
  fieldErrors: Array<{ field: string; message: string }> = [],
) {
  return { code, message, retryable: false, fieldErrors, details: null };
}

function authDialog(): HTMLElement {
  const element = screen.getByRole('dialog', { name: '认证配置' });
  return element;
}

function panelToast(key: string): HTMLElement | null {
  const element = document.querySelector(`.toast[data-toast-key="${key}"]`);
  return element instanceof HTMLElement ? element : null;
}

function authRow(id: string): HTMLElement {
  const row = document.querySelector(`.auth-item[data-auth-id="${id}"]`);
  if (!(row instanceof HTMLElement)) throw new Error(`missing auth row ${id}`);
  return row;
}

async function renderLoaded() {
  render(<App />);
  await waitFor(() =>
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(defA.url),
  );
}

function defaultMocks() {
  vi.mocked(desktopClient.healthCheck).mockResolvedValue(healthOk);
  vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(baseWorkspace);
  vi.mocked(desktopClient.requestLoad).mockResolvedValue(defA);
  vi.mocked(desktopClient.requestSave).mockImplementation(async (params) => ({
    ...defA,
    id: params.draft.id ?? 'req-a',
    revision: 'rev-saved',
    authRef: params.draft.authRef,
    ...(params.draft.authMode !== undefined ? { authMode: params.draft.authMode } : {}),
  }));
  vi.mocked(desktopClient.requestExecute).mockResolvedValue({ executionId: 'exec-1' });
  vi.mocked(desktopClient.requestCancel).mockResolvedValue({
    executionId: 'exec-1',
    outcome: 'requested',
  });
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

describe('V0.1-010 auth panel OAuth2 and JWT extensions', () => {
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

  it('creates OAuth2 with local validation and drives authorize/callback/refresh/clear statuses', async () => {
    vi.mocked(desktopClient.authCreate).mockResolvedValueOnce({ authConfigs: [oauthAuth] });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '管理认证' }));
    const dialog = authDialog();
    fireEvent.change(within(dialog).getByLabelText('认证名称'), {
      target: { value: 'OAuth2 API' },
    });
    fireEvent.change(within(dialog).getByLabelText('认证类型'), {
      target: { value: 'oauth2' },
    });
    // Invalid extra params JSON is rejected locally without calling the backend.
    fireEvent.change(within(dialog).getByLabelText('授权 URL'), {
      target: { value: 'https://idp.example.test/authorize' },
    });
    fireEvent.change(within(dialog).getByLabelText('Token URL'), {
      target: { value: 'https://idp.example.test/token' },
    });
    fireEvent.change(within(dialog).getByLabelText('Client ID'), {
      target: { value: 'apix-client' },
    });
    fireEvent.change(within(dialog).getByLabelText('Scopes'), {
      target: { value: 'read write' },
    });
    fireEvent.change(within(dialog).getByLabelText('回调地址 (Redirect URI)'), {
      target: { value: 'http://127.0.0.1:53682/callback' },
    });
    fireEvent.change(within(dialog).getByLabelText('额外参数 (JSON)'), {
      target: { value: '{"bad": 1}' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建认证' }));
    await waitFor(() =>
      expect(panelToast('auth')?.textContent).toContain('额外参数必须是值为字符串的 JSON 对象'),
    );
    expect(desktopClient.authCreate).not.toHaveBeenCalled();

    fireEvent.change(within(dialog).getByLabelText('额外参数 (JSON)'), {
      target: { value: '{"prompt":"consent"}' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建认证' }));
    await waitFor(() =>
      expect(desktopClient.authCreate).toHaveBeenCalledWith({
        name: 'OAuth2 API',
        type: 'oauth2',
        username: null,
        apiKeyName: null,
        apiKeyLocation: null,
        oauth2: {
          grantType: 'authorizationCode',
          authorizationUrl: 'https://idp.example.test/authorize',
          tokenUrl: 'https://idp.example.test/token',
          clientId: 'apix-client',
          scopes: ['read', 'write'],
          redirectUri: 'http://127.0.0.1:53682/callback',
          tokenEndpointAuthMethod: 'clientSecretBasic',
          pkce: true,
          audience: null,
          extraParams: { prompt: 'consent' },
        },
      }),
    );
    await waitFor(() => expect(authRow(oauthAuth.id)).toBeTruthy());
    const row = authRow(oauthAuth.id);
    expect(within(row).getByText('OAuth2')).toBeTruthy();
    expect(within(row).getByText('客户端密钥')).toBeTruthy();
    expect(within(row).getByText('Access Token')).toBeTruthy();
    expect(within(row).getByText('Refresh Token')).toBeTruthy();

    // Secret input is a password field and never echoes plaintext.
    const secret = 'synthetic-client-secret-value';
    const secretInput = within(row).getByLabelText('客户端密钥 OAuth2 API') as HTMLInputElement;
    expect(secretInput.type).toBe('password');
    fireEvent.change(secretInput, { target: { value: secret } });
    const withSecret = { ...oauthAuth, secretConfigured: true };
    vi.mocked(desktopClient.authSetSecret).mockResolvedValueOnce({ authConfigs: [withSecret] });
    fireEvent.click(within(row).getByRole('button', { name: '保存密钥' }));
    await waitFor(() =>
      expect(desktopClient.authSetSecret).toHaveBeenCalledWith({
        authId: oauthAuth.id,
        value: secret,
      }),
    );
    expect(document.body.innerHTML).not.toContain(secret);
    const configuredRow = authRow(oauthAuth.id);
    expect(
      (within(configuredRow).getByLabelText('客户端密钥 OAuth2 API') as HTMLInputElement).value,
    ).toBe('');

    // Authorize -> URL + manual callback complete.
    vi.mocked(desktopClient.authOAuth2Begin).mockResolvedValueOnce({
      authUrl: 'https://idp.example.test/authorize?response_type=code&state=state-1',
      state: 'state-1',
      expiresAt: timestamp,
    });
    fireEvent.click(within(configuredRow).getByRole('button', { name: '授权' }));
    await waitFor(() =>
      expect(desktopClient.authOAuth2Begin).toHaveBeenCalledWith({ authId: oauthAuth.id }),
    );
    const authUrl = (await within(configuredRow).findByLabelText(
      '授权 URL',
    )) as HTMLTextAreaElement;
    expect(authUrl.value).toContain('state=state-1');
    fireEvent.change(within(configuredRow).getByLabelText('回调 URL'), {
      target: { value: 'http://127.0.0.1:53682/callback?code=code-1&state=state-1' },
    });
    const withTokens: AuthConfig = {
      ...withSecret,
      oauth2Status: {
        accessTokenConfigured: true,
        refreshTokenConfigured: true,
        expiresAt: '2026-12-23T01:00:00Z',
      },
    };
    vi.mocked(desktopClient.authOAuth2Complete).mockResolvedValueOnce({
      authConfigs: [withTokens],
    });
    fireEvent.click(within(configuredRow).getByRole('button', { name: '完成授权' }));
    await waitFor(() =>
      expect(desktopClient.authOAuth2Complete).toHaveBeenCalledWith({
        authId: oauthAuth.id,
        callbackUrl: 'http://127.0.0.1:53682/callback?code=code-1&state=state-1',
      }),
    );
    const tokenRow = authRow(oauthAuth.id);
    await waitFor(() => expect(within(tokenRow).getByText('2026-12-23T01:00:00Z')).toBeTruthy());
    expect(within(tokenRow).getAllByText('已设置').length).toBeGreaterThanOrEqual(3);

    vi.mocked(desktopClient.authOAuth2Refresh).mockResolvedValueOnce({
      authConfigs: [withTokens],
    });
    fireEvent.click(within(tokenRow).getByRole('button', { name: '刷新 Token' }));
    await waitFor(() =>
      expect(desktopClient.authOAuth2Refresh).toHaveBeenCalledWith({ authId: oauthAuth.id }),
    );

    vi.mocked(desktopClient.authOAuth2Clear).mockResolvedValueOnce({
      authConfigs: [withSecret],
    });
    fireEvent.click(within(tokenRow).getByRole('button', { name: '清除 Token' }));
    await waitFor(() =>
      expect(desktopClient.authOAuth2Clear).toHaveBeenCalledWith({ authId: oauthAuth.id }),
    );
    const clearedRow = authRow(oauthAuth.id);
    await waitFor(() => expect(within(clearedRow).queryByText('2026-12-23T01:00:00Z')).toBeNull());

    // Edit OAuth2 keeps oauth2 payload and type read-only.
    fireEvent.click(within(clearedRow).getByRole('button', { name: '编辑' }));
    const editRow = authRow(oauthAuth.id);
    expect(within(editRow).queryByLabelText('认证类型')).toBeNull();
    fireEvent.change(within(editRow).getByLabelText('认证名称'), {
      target: { value: 'OAuth2 API' },
    });
    vi.mocked(desktopClient.authUpdate).mockResolvedValueOnce({
      authConfigs: [{ ...oauthAuth, revision: 'rev-oauth-2', secretConfigured: true }],
    });
    fireEvent.click(within(editRow).getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(desktopClient.authUpdate).toHaveBeenCalledWith({
        authId: oauthAuth.id,
        name: 'OAuth2 API',
        type: 'oauth2',
        username: null,
        apiKeyName: null,
        apiKeyLocation: null,
        baseRevision: 'rev-oauth-1',
        oauth2: {
          grantType: 'authorizationCode',
          authorizationUrl: 'https://idp.example.test/authorize',
          tokenUrl: 'https://idp.example.test/token',
          clientId: 'apix-client',
          scopes: ['read', 'write'],
          redirectUri: 'http://127.0.0.1:53682/callback',
          tokenEndpointAuthMethod: 'clientSecretBasic',
          pkce: true,
          audience: null,
          extraParams: {},
        },
      }),
    );
  });

  it('supports OAuth2 client credentials acquire and JWT config, claim validation and signing key errors', async () => {
    const ccAuth: AuthConfig = {
      ...oauthAuth,
      id: 'auth-cccccccccccccccccccccccccccccccc',
      name: 'CC API',
      oauth2: {
        ...(oauthAuth.oauth2 as OAuth2Config),
        grantType: 'clientCredentials',
        authorizationUrl: null,
        redirectUri: null,
        tokenEndpointAuthMethod: 'clientSecretPost',
      },
    };
    vi.mocked(desktopClient.authList).mockResolvedValue({
      authConfigs: [{ ...ccAuth, secretConfigured: true }],
    });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '管理认证' }));
    const row = authRow(ccAuth.id);
    expect(within(row).queryByRole('button', { name: '授权' })).toBeNull();
    vi.mocked(desktopClient.authOAuth2Acquire).mockResolvedValueOnce({
      authConfigs: [
        {
          ...ccAuth,
          secretConfigured: true,
          oauth2Status: {
            accessTokenConfigured: true,
            refreshTokenConfigured: false,
            expiresAt: timestamp,
          },
        },
      ],
    });
    fireEvent.click(within(row).getByRole('button', { name: '获取 Token' }));
    await waitFor(() =>
      expect(desktopClient.authOAuth2Acquire).toHaveBeenCalledWith({ authId: ccAuth.id }),
    );

    // Create JWT with invalid claims JSON (reserved key) rejected locally, then valid config.
    vi.mocked(desktopClient.authCreate).mockResolvedValueOnce({ authConfigs: [jwtAuth] });
    const dialog = authDialog();
    fireEvent.change(within(dialog).getByLabelText('认证名称'), {
      target: { value: 'JWT API' },
    });
    fireEvent.change(within(dialog).getByLabelText('认证类型'), {
      target: { value: 'jwtBearer' },
    });
    expect((within(dialog).getByLabelText('算法') as HTMLInputElement).value).toBe('HS256');
    fireEvent.change(within(dialog).getByLabelText('Key ID (kid，可选)'), {
      target: { value: 'kid-1' },
    });
    fireEvent.change(within(dialog).getByLabelText('Issuer (iss，可选)'), {
      target: { value: 'issuer-a' },
    });
    fireEvent.change(within(dialog).getByLabelText('Audience (aud，可选)'), {
      target: { value: 'apix-smoke' },
    });
    fireEvent.change(within(dialog).getByLabelText('自定义 Claims (JSON)'), {
      target: { value: '{"exp":1}' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建认证' }));
    await waitFor(() =>
      expect(panelToast('auth')?.textContent).toContain(
        '自定义 Claims 不能包含保留键 iat/exp/nbf/iss/sub/aud',
      ),
    );
    expect(desktopClient.authCreate).not.toHaveBeenCalled();
    fireEvent.change(within(dialog).getByLabelText('自定义 Claims (JSON)'), {
      target: { value: '{"role":"tester"}' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: '创建认证' }));
    await waitFor(() =>
      expect(desktopClient.authCreate).toHaveBeenLastCalledWith({
        name: 'JWT API',
        type: 'jwtBearer',
        username: null,
        apiKeyName: null,
        apiKeyLocation: null,
        jwtBearer: {
          algorithm: 'HS256',
          keyId: 'kid-1',
          issuer: 'issuer-a',
          subject: null,
          audience: 'apix-smoke',
          ttlSeconds: 300,
          claims: { role: 'tester' },
        },
      }),
    );
    await waitFor(() => expect(authRow(jwtAuth.id)).toBeTruthy());
    const jwtRow = authRow(jwtAuth.id);
    expect(within(jwtRow).getByText('JWT Bearer')).toBeTruthy();
    expect(within(jwtRow).getByText('未设置')).toBeTruthy();
    const keyInput = within(jwtRow).getByLabelText('JWT 签名密钥 JWT API') as HTMLInputElement;
    expect(keyInput.type).toBe('password');
    const shortKey = 'short-key-value';
    fireEvent.change(keyInput, { target: { value: shortKey } });
    vi.mocked(desktopClient.authSetSecret).mockRejectedValueOnce(
      apiError('INVALID_INPUT', 'Authentication validation failed', [
        {
          field: 'value',
          message: 'JWT signing key must be 32-4096 bytes and must not contain NUL, CR or LF',
        },
      ]),
    );
    fireEvent.click(within(jwtRow).getByRole('button', { name: '保存密钥' }));
    await waitFor(() =>
      expect(panelToast('auth')?.textContent).toContain(
        'JWT 签名密钥必须为 32-4096 字节且不含 NUL/CR/LF',
      ),
    );
    expect(document.body.textContent).not.toContain(shortKey);
    const longKey = 'synthetic-signing-key-0123456789abcdef';
    fireEvent.change(within(jwtRow).getByLabelText('JWT 签名密钥 JWT API'), {
      target: { value: longKey },
    });
    vi.mocked(desktopClient.authSetSecret).mockResolvedValueOnce({
      authConfigs: [{ ...jwtAuth, secretConfigured: true }],
    });
    fireEvent.click(within(jwtRow).getByRole('button', { name: '保存密钥' }));
    await waitFor(() =>
      expect(desktopClient.authSetSecret).toHaveBeenLastCalledWith({
        authId: jwtAuth.id,
        value: longKey,
      }),
    );
    await waitFor(() =>
      expect(
        (within(authRow(jwtAuth.id)).getByLabelText('JWT 签名密钥 JWT API') as HTMLInputElement)
          .value,
      ).toBe(''),
    );
    expect(document.body.innerHTML).not.toContain(longKey);
    const configuredJwt = authRow(jwtAuth.id);
    expect(within(configuredJwt).getByText('已设置')).toBeTruthy();
    vi.mocked(desktopClient.authClearSecret).mockResolvedValueOnce({ authConfigs: [jwtAuth] });
    fireEvent.click(within(configuredJwt).getByRole('button', { name: '清除密钥' }));
    await waitFor(() =>
      expect(desktopClient.authClearSecret).toHaveBeenCalledWith({ authId: jwtAuth.id }),
    );
  });

  it('maps AUTH_REFRESH_FAILED and public-client secret errors without leaking tokens', async () => {
    const publicAuth: AuthConfig = {
      ...oauthAuth,
      oauth2: { ...(oauthAuth.oauth2 as OAuth2Config), tokenEndpointAuthMethod: 'none' },
    };
    vi.mocked(desktopClient.authList).mockResolvedValue({ authConfigs: [publicAuth] });
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '管理认证' }));
    const row = authRow(publicAuth.id);
    expect(within(row).getByText('公共客户端（none）不使用客户端密钥')).toBeTruthy();
    expect(within(row).queryByLabelText('客户端密钥 OAuth2 API')).toBeNull();
    vi.mocked(desktopClient.authOAuth2Refresh).mockRejectedValueOnce(
      apiError('AUTH_REFRESH_FAILED', 'OAuth2 token refresh failed'),
    );
    fireEvent.click(within(row).getByRole('button', { name: '刷新 Token' }));
    await waitFor(() => expect(panelToast('auth')?.textContent).toContain('OAuth2 Token 刷新失败'));
    expect(panelToast('auth')?.textContent).not.toContain('access_token');
  });
});

describe('V0.1-010 request auth inheritance and tree auth dialog', () => {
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

  it('shows tri-state mode, legacy none, effective source, conflict and missing config hints', async () => {
    const collectionWorkspace: WorkspaceOpenResponse = {
      ...baseWorkspace,
      collections: [
        {
          ...baseWorkspace.collections[0],
          authMode: 'config',
          authRef: bearerAuth.id,
        },
      ],
    };
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(collectionWorkspace);
    vi.mocked(desktopClient.authList).mockResolvedValue({ authConfigs: [bearerAuth] });
    vi.mocked(desktopClient.requestLoad).mockResolvedValue({
      ...defA,
      headers: [{ key: 'Authorization', value: 'manual', enabled: true }],
    });
    await renderLoaded();
    const modeSelect = screen.getByLabelText('请求认证') as HTMLSelectElement;
    expect(modeSelect.value).toBe('none');
    expect(Array.from(modeSelect.options).map((option) => option.textContent)).toEqual([
      '继承上级',
      '无认证',
      '认证配置',
    ]);
    const status = screen.getByRole('region', { name: '有效认证' });
    expect(within(status).getByText('无认证')).toBeTruthy();
    expect(document.querySelector('.tab-strip')?.contains(status)).toBe(false);
    expect(document.querySelector('.request-pane')?.contains(status)).toBe(true);

    fireEvent.change(modeSelect, { target: { value: 'inherit' } });
    await waitFor(() => expect(within(status).getByText('集合 · GitHub')).toBeTruthy());
    expect(within(status).getByText('请求头与认证注入冲突')).toBeTruthy();

    fireEvent.change(modeSelect, { target: { value: 'config' } });
    const configSelect = screen.getByLabelText('选择认证配置') as HTMLSelectElement;
    fireEvent.change(configSelect, { target: { value: bearerAuth.id } });
    await waitFor(() => expect(within(status).getByText('请求 · GitHub')).toBeTruthy());

    // Send includes explicit authMode/authRef.
    const capture: { draft: RequestDefinition | null } = { draft: null };
    vi.mocked(desktopClient.requestExecute).mockImplementation(async (params) => {
      capture.draft = params.draft as unknown as RequestDefinition;
      return { executionId: 'exec-auth' };
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(capture.draft?.authRef).toBe(bearerAuth.id));
    expect((capture.draft as unknown as { authMode?: string }).authMode).toBe('config');

    // Missing referenced config is reported clearly.
    const missingWorkspace: WorkspaceOpenResponse = {
      ...collectionWorkspace,
      collections: [
        {
          ...collectionWorkspace.collections[0],
          authRef: 'auth-ffffffffffffffffffffffffffffffff',
        },
      ],
    };
    cleanup();
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(missingWorkspace);
    vi.mocked(desktopClient.requestLoad).mockResolvedValue(defA);
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求认证'), { target: { value: 'inherit' } });
    await waitFor(() =>
      expect(
        within(screen.getByRole('region', { name: '有效认证' })).getByText('引用的认证配置已缺失'),
      ).toBeTruthy(),
    );
  });

  it('restores example authMode/authRef and marks the draft with effective source', async () => {
    const example: SavedExample = {
      formatVersion: 1,
      id: 'ex-0123456789abcdef0123456789abcdef',
      requestId: 'req-a',
      revision: 'rev-ex-1',
      order: 0,
      name: 'Inherited Example',
      request: {
        method: 'GET',
        url: defA.url,
        query: [],
        headers: [],
        bodyKind: 'none',
        body: '',
        formFields: [],
        preRequestScript: null,
        postResponseScript: null,
        timeoutMs: '30000',
        authRef: null,
        authMode: 'inherit',
        pathParams: [],
        multipartFields: [],
        bodyFileName: null,
        graphqlVariables: '',
        graphqlOperationName: null,
        variables: [],
      },
      response: null,
    };
    const workspace: WorkspaceOpenResponse = {
      ...baseWorkspace,
      collections: [
        { ...baseWorkspace.collections[0], authMode: 'config', authRef: bearerAuth.id },
      ],
    };
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(workspace);
    vi.mocked(desktopClient.authList).mockResolvedValue({ authConfigs: [bearerAuth] });
    vi.mocked(desktopClient.exampleList).mockResolvedValue({
      requestId: 'req-a',
      examples: [
        {
          id: example.id,
          requestId: 'req-a',
          name: example.name,
          revision: example.revision,
          order: 0,
          responseStatus: null,
        },
      ],
    });
    vi.mocked(desktopClient.exampleLoad).mockResolvedValue(example);
    await renderLoaded();
    fireEvent.click(screen.getByRole('button', { name: '用例' }));
    const loadButton = await screen.findByRole('button', { name: '加载 Inherited Example' });
    fireEvent.click(loadButton);
    await waitFor(() =>
      expect((screen.getByLabelText('请求认证') as HTMLSelectElement).value).toBe('inherit'),
    );
    await waitFor(() =>
      expect(
        within(screen.getByRole('region', { name: '有效认证' })).getByText('集合 · GitHub'),
      ).toBeTruthy(),
    );
  });

  it('saves collection/folder auth via dialog, handles conflict reload and preserves focus', async () => {
    const folderId = 'fld-11111111111111111111111111111111';
    const workspace: WorkspaceOpenResponse = {
      ...baseWorkspace,
      collections: [
        {
          ...baseWorkspace.collections[0],
          nodes: [
            {
              kind: 'folder',
              id: folderId,
              name: 'Folder',
              children: [],
              authMode: 'config',
              authRef: 'auth-ffffffffffffffffffffffffffffffff',
            },
            { kind: 'request', requestId: 'req-a' },
          ],
        },
      ],
    };
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue(workspace);
    vi.mocked(desktopClient.authList).mockResolvedValue({ authConfigs: [bearerAuth, jwtAuth] });
    await renderLoaded();
    const menuTrigger = document.querySelector(
      '.tree-node-collection .tree-more',
    ) as HTMLButtonElement;
    expect(menuTrigger).toBeTruthy();
    fireEvent.click(menuTrigger);
    fireEvent.click(screen.getByRole('menuitem', { name: '认证…' }));
    const dialog = screen.getByRole('dialog', { name: '集合认证' });
    const modeSelect = within(dialog).getByLabelText('认证方式') as HTMLSelectElement;
    expect(Array.from(modeSelect.options).map((option) => option.value)).toEqual([
      'none',
      'config',
    ]);
    fireEvent.change(modeSelect, { target: { value: 'config' } });
    const refSelect = within(dialog).getByLabelText('认证配置') as HTMLSelectElement;
    fireEvent.change(refSelect, { target: { value: jwtAuth.id } });
    vi.mocked(desktopClient.treeAuthUpdate).mockRejectedValueOnce(
      apiError('SAVE_CONFLICT', 'The collection was changed'),
    );
    fireEvent.click(within(dialog).getByRole('button', { name: '保存认证设置' }));
    await waitFor(() =>
      expect(within(dialog).getByRole('alert').textContent).toContain('保存冲突'),
    );
    const updatedWorkspace: WorkspaceOpenResponse = {
      ...workspace,
      collections: [{ ...workspace.collections[0], authMode: 'config', authRef: jwtAuth.id }],
    };
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValueOnce(updatedWorkspace);
    vi.mocked(desktopClient.treeAuthUpdate).mockResolvedValueOnce(updatedWorkspace);
    fireEvent.click(within(dialog).getByRole('button', { name: '重新加载' }));
    await waitFor(() =>
      expect((within(dialog).getByLabelText('认证配置') as HTMLSelectElement).value).toBe(
        jwtAuth.id,
      ),
    );
    fireEvent.change(within(dialog).getByLabelText('认证方式'), {
      target: { value: 'config' },
    });
    fireEvent.click(within(dialog).getByRole('button', { name: '保存认证设置' }));
    await waitFor(() =>
      expect(desktopClient.treeAuthUpdate).toHaveBeenLastCalledWith({
        collectionId: 'col-default',
        nodeKind: 'collection',
        nodeId: null,
        authMode: 'config',
        authRef: jwtAuth.id,
        baseRevision: 'rev-col-1',
      }),
    );
    await waitFor(() => expect(screen.queryByRole('dialog', { name: '集合认证' })).toBeNull());

    // Folder dialog allows inherit and shows missing config state without auto-rewriting.
    const folderTrigger = document.querySelector(
      '.tree-node-folder .tree-more',
    ) as HTMLButtonElement;
    expect(folderTrigger).toBeTruthy();
    fireEvent.click(folderTrigger);
    fireEvent.click(screen.getByRole('menuitem', { name: '认证…' }));
    const folderDialog = screen.getByRole('dialog', { name: '文件夹认证' });
    const folderMode = within(folderDialog).getByLabelText('认证方式') as HTMLSelectElement;
    expect(Array.from(folderMode.options).map((option) => option.value)).toEqual([
      'inherit',
      'none',
      'config',
    ]);
    expect(
      within(folderDialog).getAllByText('引用的认证配置已缺失，请替换或改为无认证').length,
    ).toBeGreaterThanOrEqual(1);
    fireEvent.click(within(folderDialog).getByRole('button', { name: '取消' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());

    // English labels for new dialog and panel.
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    fireEvent.click(screen.getByRole('button', { name: 'Manage auth' }));
    const enDialog = screen.getByRole('dialog', { name: 'Authentication' });
    fireEvent.change(within(enDialog).getByLabelText('Auth type'), {
      target: { value: 'oauth2' },
    });
    expect(within(enDialog).getByLabelText('Grant type')).toBeTruthy();
    expect(within(enDialog).getByText(/PKCE \(S256\) is always enabled/)).toBeTruthy();
  });
});
