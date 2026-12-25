import { beforeEach, describe, expect, it, vi } from 'vitest';

const { invokeMock, MockChannel } = vi.hoisted(() => {
  class HoistedMockChannel {
    onmessage: ((event: unknown) => void) | null = null;
  }
  return { invokeMock: vi.fn(), MockChannel: HoistedMockChannel };
});

vi.mock('@tauri-apps/api/core', () => ({
  invoke: invokeMock,
  Channel: MockChannel,
}));

import {
  IPC_CONTRACT_VERSION,
  WORKSPACE_FORMAT_VERSION,
  createEventChannel,
  desktopClient,
} from './client';
import type {
  ApiError,
  AuthListResponse,
  BodySlice,
  CancelResponse,
  EnvironmentListResponse,
  ExecuteResponse,
  ExecutionEvent,
  HealthResponse,
  HistoryPage,
  ImportApplyParams,
  ImportApplyResponse,
  ImportPlanCreateParams,
  ImportPlanResponse,
  RequestDefinition,
  RequestExportCurlParams,
  RequestExportCurlResponse,
  RequestDraft,
  SavedExample,
  SavedExampleDraft,
  SavedExampleListResponse,
  WorkspaceOpenResponse,
  EndpointFolderDto,
  EndpointTreeSummary,
} from './generated';

type MockChannelInstance = InstanceType<typeof MockChannel>;

const draft: RequestDraft = {
  id: 'req-1',
  method: 'POST',
  url: 'http://127.0.0.1:8787/echo',
  query: [],
  headers: [{ key: 'X-Dup', value: '1', enabled: true }],
  bodyKind: 'json',
  body: '{"a":1}',
  formFields: [],
  preRequestScript: null,
  postResponseScript: null,
  timeoutMs: '30000',
  baseRevision: 'rev-1',
  authRef: null,
  pathParams: [],
  multipartFields: [],
  bodyFileName: null,
  graphqlVariables: '',
  graphqlOperationName: null,
  variables: [],
};

const definition: RequestDefinition = {
  formatVersion: 1,
  id: 'req-1',
  revision: 'rev-2',
  method: 'POST',
  url: 'http://127.0.0.1:8787/echo',
  query: [],
  headers: [{ key: 'X-Dup', value: '1', enabled: true }],
  bodyKind: 'json',
  body: '{"a":1}',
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

const apiError: ApiError = {
  code: 'SAVE_CONFLICT',
  message: 'conflict',
  retryable: false,
  fieldErrors: [],
  details: { currentRevision: 'rev-2' },
};

describe('typed desktop client contract', () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it('keeps IPC and workspace format versions independent', () => {
    expect(IPC_CONTRACT_VERSION).toBe('2');
    expect(WORKSPACE_FORMAT_VERSION).toBe(1);
  });

  it('maps no-argument commands and parameterized command keys exactly', async () => {
    const health: HealthResponse = {
      status: 'ready',
      contractVersion: '2',
      timestamp: '2026-12-21T00:00:00Z',
    };
    const workspace: WorkspaceOpenResponse = {
      workspaceId: 'ws-1',
      workspaceName: 'Local Workspace',
      formatVersion: 1,
      collections: [],
      requests: [],
    };
    invokeMock.mockResolvedValueOnce(health);
    expect(await desktopClient.healthCheck()).toEqual(health);
    expect(invokeMock).toHaveBeenLastCalledWith('health_check');

    invokeMock.mockResolvedValueOnce(workspace);
    expect(await desktopClient.workspaceOpen()).toEqual(workspace);
    expect(invokeMock).toHaveBeenLastCalledWith('workspace_open');

    const environments: EnvironmentListResponse = {
      environments: [
        {
          id: 'env-default',
          name: 'Default',
          revision: 'env-rev-1',
          variables: [
            {
              key: 'host',
              enabled: true,
              valueKind: 'plain' as const,
              value: '127.0.0.1',
              secretRef: null,
              secretConfigured: false,
            },
          ],
        },
      ],
      activeEnvironmentId: 'env-default',
    };
    invokeMock.mockResolvedValueOnce(environments);
    expect(await desktopClient.environmentList()).toEqual(environments);
    expect(invokeMock).toHaveBeenLastCalledWith('environment_list');

    invokeMock.mockResolvedValueOnce(environments);
    expect(await desktopClient.environmentCreate({ name: 'Staging' })).toEqual(environments);
    expect(invokeMock).toHaveBeenLastCalledWith('environment_create', {
      params: { name: 'Staging' },
    });

    invokeMock.mockResolvedValueOnce(environments);
    const updateParams = {
      environmentId: 'env-default',
      name: 'Default',
      variables: [
        {
          key: 'host',
          enabled: true,
          valueKind: 'plain' as const,
          value: '127.0.0.1',
          secretRef: null,
          secretConfigured: false,
        },
      ],
      baseRevision: 'env-rev-1',
    };
    expect(await desktopClient.environmentUpdate(updateParams)).toEqual(environments);
    expect(invokeMock).toHaveBeenLastCalledWith('environment_update', { params: updateParams });

    invokeMock.mockResolvedValueOnce(environments);
    expect(await desktopClient.environmentDelete({ environmentId: 'env-default' })).toEqual(
      environments,
    );
    expect(invokeMock).toHaveBeenLastCalledWith('environment_delete', {
      params: { environmentId: 'env-default' },
    });

    invokeMock.mockResolvedValueOnce(environments);
    expect(await desktopClient.environmentSetActive({ environmentId: 'env-default' })).toEqual(
      environments,
    );
    expect(invokeMock).toHaveBeenLastCalledWith('environment_set_active', {
      params: { environmentId: 'env-default' },
    });

    invokeMock.mockResolvedValueOnce(environments);
    expect(
      await desktopClient.environmentSetSecret({
        environmentId: 'env-default',
        key: 'api_token',
        value: 'synthetic-client-secret',
      }),
    ).toEqual(environments);
    expect(invokeMock).toHaveBeenLastCalledWith('environment_set_secret', {
      params: {
        environmentId: 'env-default',
        key: 'api_token',
        value: 'synthetic-client-secret',
      },
    });

    invokeMock.mockResolvedValueOnce(environments);
    expect(
      await desktopClient.environmentClearSecret({
        environmentId: 'env-default',
        key: 'api_token',
      }),
    ).toEqual(environments);
    expect(invokeMock).toHaveBeenLastCalledWith('environment_clear_secret', {
      params: { environmentId: 'env-default', key: 'api_token' },
    });

    const authList: AuthListResponse = {
      authConfigs: [
        {
          id: 'auth-0123456789abcdef0123456789abcdef',
          name: 'Bearer',
          type: 'bearer',
          revision: 'auth-rev-1',
          tokenSecretRef: 'keychain://apix-rust/auth/auth-0123456789abcdef0123456789abcdef/token',
          username: null,
          passwordSecretRef: null,
          apiKeyName: null,
          apiKeyLocation: null,
          apiKeyValueSecretRef: null,
          secretConfigured: false,
        },
      ],
    };
    invokeMock.mockResolvedValueOnce(authList);
    expect(await desktopClient.authList()).toEqual(authList);
    expect(invokeMock).toHaveBeenLastCalledWith('auth_list');

    const createParams = {
      name: 'Bearer',
      type: 'bearer' as const,
      username: null,
      apiKeyName: null,
      apiKeyLocation: null,
    };
    invokeMock.mockResolvedValueOnce(authList);
    expect(await desktopClient.authCreate(createParams)).toEqual(authList);
    expect(invokeMock).toHaveBeenLastCalledWith('auth_create', { params: createParams });

    const authUpdateParams = {
      authId: 'auth-0123456789abcdef0123456789abcdef',
      name: 'Renamed',
      type: 'bearer' as const,
      username: null,
      apiKeyName: null,
      apiKeyLocation: null,
      baseRevision: 'auth-rev-1',
    };
    invokeMock.mockResolvedValueOnce(authList);
    expect(await desktopClient.authUpdate(authUpdateParams)).toEqual(authList);
    expect(invokeMock).toHaveBeenLastCalledWith('auth_update', { params: authUpdateParams });

    invokeMock.mockResolvedValueOnce(authList);
    expect(
      await desktopClient.authDelete({ authId: 'auth-0123456789abcdef0123456789abcdef' }),
    ).toEqual(authList);
    expect(invokeMock).toHaveBeenLastCalledWith('auth_delete', {
      params: { authId: 'auth-0123456789abcdef0123456789abcdef' },
    });

    const setSecretParams = {
      authId: 'auth-0123456789abcdef0123456789abcdef',
      value: 'synthetic-client-secret',
    };
    invokeMock.mockResolvedValueOnce(authList);
    expect(await desktopClient.authSetSecret(setSecretParams)).toEqual(authList);
    expect(invokeMock).toHaveBeenLastCalledWith('auth_set_secret', { params: setSecretParams });

    invokeMock.mockResolvedValueOnce(authList);
    expect(
      await desktopClient.authClearSecret({ authId: 'auth-0123456789abcdef0123456789abcdef' }),
    ).toEqual(authList);
    expect(invokeMock).toHaveBeenLastCalledWith('auth_clear_secret', {
      params: { authId: 'auth-0123456789abcdef0123456789abcdef' },
    });

    invokeMock.mockResolvedValueOnce(definition);
    expect(await desktopClient.requestLoad({ requestId: 'req-1' })).toEqual(definition);
    expect(invokeMock).toHaveBeenLastCalledWith('request_load', {
      params: { requestId: 'req-1' },
    });

    invokeMock.mockResolvedValueOnce(definition);
    expect(await desktopClient.requestSave({ draft })).toEqual(definition);
    expect(invokeMock).toHaveBeenLastCalledWith('request_save', { params: { draft } });

    const cancel: CancelResponse = { executionId: 'exec-1', outcome: 'requested' };
    invokeMock.mockResolvedValueOnce(cancel);
    expect(await desktopClient.requestCancel({ executionId: 'exec-1' })).toEqual(cancel);
    expect(invokeMock).toHaveBeenLastCalledWith('request_cancel', {
      params: { executionId: 'exec-1' },
    });

    const history: HistoryPage = { items: [], nextCursor: 'next' };
    invokeMock.mockResolvedValueOnce(history);
    expect(await desktopClient.historyList({ cursor: 'cur', limit: 10 })).toEqual(history);
    expect(invokeMock).toHaveBeenLastCalledWith('history_list', {
      params: { cursor: 'cur', limit: 10 },
    });

    const slice: BodySlice = {
      executionId: 'exec-1',
      offset: '0',
      returnedBytes: '3',
      totalBytes: '3',
      eof: true,
      utf8Valid: true,
      dataBase64: 'YWJj',
    };
    invokeMock.mockResolvedValueOnce(slice);
    expect(
      await desktopClient.executionReadBody({
        executionId: 'exec-1',
        offset: '0',
        length: '65536',
      }),
    ).toEqual(slice);
    expect(invokeMock).toHaveBeenLastCalledWith('execution_read_body', {
      params: { executionId: 'exec-1', offset: '0', length: '65536' },
    });
  });

  it('passes a Channel to request_execute and delivers streamed events', async () => {
    const response: ExecuteResponse = { executionId: 'exec-1' };
    invokeMock.mockResolvedValueOnce(response);
    const received: ExecutionEvent[] = [];
    const resultPromise = desktopClient.requestExecute({ draft }, (event) => {
      received.push(event);
    });
    expect(invokeMock).toHaveBeenCalledTimes(1);
    const [command, args] = invokeMock.mock.calls[0] as [
      string,
      { params: { draft: RequestDraft }; onEvent: MockChannelInstance },
    ];
    expect(command).toBe('request_execute');
    expect(args.params).toEqual({ draft });
    expect(args.onEvent).toBeInstanceOf(MockChannel);

    // Optional pending-draft placement fields are forwarded to the command unchanged.
    invokeMock.mockResolvedValueOnce(response);
    await desktopClient.requestExecute(
      {
        draft,
        collectionId: 'col-default',
        parentFolderId: 'fld-0123456789abcdef0123456789abcdef',
      },
      () => undefined,
    );
    expect(invokeMock).toHaveBeenLastCalledWith('request_execute', {
      params: {
        draft,
        collectionId: 'col-default',
        parentFolderId: 'fld-0123456789abcdef0123456789abcdef',
      },
      onEvent: expect.any(MockChannel),
    });
    const event: ExecutionEvent = {
      type: 'preview',
      executionId: 'exec-1',
      sequence: '9007199254740993',
      timestamp: '2026-12-21T00:00:00Z',
      text: 'hello',
      truncated: false,
      invalidUtf8: false,
    };
    args.onEvent.onmessage?.(event);
    expect(received).toEqual([event]);
    expect(await resultPromise).toEqual(response);
  });

  it('createEventChannel binds onmessage directly', () => {
    const received: ExecutionEvent[] = [];
    const channel = createEventChannel((event) => received.push(event));
    const event: ExecutionEvent = {
      type: 'started',
      executionId: 'exec-2',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
    };
    channel.onmessage?.(event);
    expect(received).toEqual([event]);
  });

  it('delivers channel events arriving before and after execute resolves', async () => {
    let resolveInvoke: (value: ExecuteResponse) => void = () => undefined;
    const pending = new Promise<ExecuteResponse>((resolve) => {
      resolveInvoke = resolve;
    });
    invokeMock.mockReturnValueOnce(pending);
    const received: ExecutionEvent[] = [];
    const call = desktopClient.requestExecute({ draft }, (event) => {
      received.push(event);
    });
    const [, args] = invokeMock.mock.calls[0] as [
      string,
      { params: { draft: RequestDraft }; onEvent: MockChannelInstance },
    ];
    const started: ExecutionEvent = {
      type: 'started',
      executionId: 'exec-1',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
    };
    args.onEvent.onmessage?.(started);
    expect(received).toEqual([started]);

    resolveInvoke({ executionId: 'exec-1' });
    expect(await call).toEqual({ executionId: 'exec-1' });

    const completed: ExecutionEvent = {
      type: 'completed',
      executionId: 'exec-1',
      sequence: '2',
      timestamp: '2026-12-21T00:00:00Z',
      statusCode: 200,
      durationMs: '5',
      bodySizeBytes: '0',
      previewTruncated: false,
      previewInvalidUtf8: false,
    };
    args.onEvent.onmessage?.(completed);
    expect(received).toEqual([started, completed]);
  });

  it('propagates structured ApiError rejections without rewriting parameters', async () => {
    const commands: Array<[() => Promise<unknown>, string, unknown]> = [
      [() => desktopClient.workspaceOpen(), 'workspace_open', undefined],
      [() => desktopClient.environmentList(), 'environment_list', undefined],
      [
        () => desktopClient.environmentCreate({ name: 'Staging' }),
        'environment_create',
        { params: { name: 'Staging' } },
      ],
      [
        () =>
          desktopClient.environmentUpdate({
            environmentId: 'env-default',
            name: 'Default',
            variables: [],
            baseRevision: 'env-rev-1',
          }),
        'environment_update',
        {
          params: {
            environmentId: 'env-default',
            name: 'Default',
            variables: [],
            baseRevision: 'env-rev-1',
          },
        },
      ],
      [
        () => desktopClient.environmentDelete({ environmentId: 'env-default' }),
        'environment_delete',
        { params: { environmentId: 'env-default' } },
      ],
      [
        () => desktopClient.environmentSetActive({ environmentId: 'env-default' }),
        'environment_set_active',
        { params: { environmentId: 'env-default' } },
      ],
      [() => desktopClient.authList(), 'auth_list', undefined],
      [
        () =>
          desktopClient.authCreate({
            name: 'Bearer',
            type: 'bearer',
            username: null,
            apiKeyName: null,
            apiKeyLocation: null,
          }),
        'auth_create',
        {
          params: {
            name: 'Bearer',
            type: 'bearer',
            username: null,
            apiKeyName: null,
            apiKeyLocation: null,
          },
        },
      ],
      [
        () =>
          desktopClient.authUpdate({
            authId: 'auth-0123456789abcdef0123456789abcdef',
            name: 'Renamed',
            type: 'bearer',
            username: null,
            apiKeyName: null,
            apiKeyLocation: null,
            baseRevision: 'auth-rev-1',
          }),
        'auth_update',
        {
          params: {
            authId: 'auth-0123456789abcdef0123456789abcdef',
            name: 'Renamed',
            type: 'bearer',
            username: null,
            apiKeyName: null,
            apiKeyLocation: null,
            baseRevision: 'auth-rev-1',
          },
        },
      ],
      [
        () => desktopClient.authDelete({ authId: 'auth-0123456789abcdef0123456789abcdef' }),
        'auth_delete',
        { params: { authId: 'auth-0123456789abcdef0123456789abcdef' } },
      ],
      [
        () =>
          desktopClient.authSetSecret({
            authId: 'auth-0123456789abcdef0123456789abcdef',
            value: 'synthetic-client-secret',
          }),
        'auth_set_secret',
        {
          params: {
            authId: 'auth-0123456789abcdef0123456789abcdef',
            value: 'synthetic-client-secret',
          },
        },
      ],
      [
        () => desktopClient.authClearSecret({ authId: 'auth-0123456789abcdef0123456789abcdef' }),
        'auth_clear_secret',
        { params: { authId: 'auth-0123456789abcdef0123456789abcdef' } },
      ],
      [
        () => desktopClient.requestLoad({ requestId: 'req-1' }),
        'request_load',
        { params: { requestId: 'req-1' } },
      ],
      [() => desktopClient.requestSave({ draft }), 'request_save', { params: { draft } }],
      [
        () => desktopClient.requestExecute({ draft }, () => undefined),
        'request_execute',
        undefined,
      ],
      [
        () => desktopClient.requestCancel({ executionId: 'exec-1' }),
        'request_cancel',
        { params: { executionId: 'exec-1' } },
      ],
      [
        () => desktopClient.historyList({ cursor: null, limit: 0 }),
        'history_list',
        { params: { cursor: null, limit: 0 } },
      ],
      [
        () =>
          desktopClient.executionReadBody({
            executionId: 'exec-1',
            offset: '0',
            length: '0',
          }),
        'execution_read_body',
        { params: { executionId: 'exec-1', offset: '0', length: '0' } },
      ],
    ];
    for (const [call, command, expectedArgs] of commands) {
      invokeMock.mockReset();
      invokeMock.mockRejectedValueOnce(apiError);
      await expect(call()).rejects.toEqual(apiError);
      if (expectedArgs === undefined) {
        if (command === 'request_execute') {
          const [name, args] = invokeMock.mock.calls[0] as [
            string,
            { params: { draft: RequestDraft }; onEvent: MockChannelInstance },
          ];
          expect(name).toBe(command);
          expect(args.params).toEqual({ draft });
          expect(args.onEvent).toBeInstanceOf(MockChannel);
        } else {
          expect(invokeMock).toHaveBeenCalledWith(command);
        }
      } else {
        expect(invokeMock).toHaveBeenCalledWith(command, expectedArgs);
      }
    }
  });

  it('maps saved example commands, params and returns without rewriting values', async () => {
    const requestId = 'req-0123456789abcdef0123456789abcdef';
    const exampleId = 'ex-0123456789abcdef0123456789abcdef';
    const list: SavedExampleListResponse = {
      requestId,
      examples: [
        {
          id: exampleId,
          requestId,
          name: 'Login success',
          revision: 'rev-0123456789abcdef0123456789abcdef',
          order: 1,
          responseStatus: 200,
        },
      ],
    };
    const saved: SavedExample = {
      formatVersion: 1,
      id: exampleId,
      requestId,
      revision: 'rev-0123456789abcdef0123456789abcdef',
      order: 1,
      name: 'Login success',
      request: {
        method: 'POST',
        url: 'http://127.0.0.1:8787/login',
        query: [],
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
      },
      response: {
        status: 200,
        headers: [{ key: 'Content-Type', value: 'application/json' }],
        body: '{"ok":true}',
        bodyTruncated: false,
        bodyInvalidUtf8: false,
        bodyBytes: '42',
        durationMs: '8',
      },
    };
    const draft: SavedExampleDraft = {
      id: null,
      requestId,
      name: 'Login success',
      request: saved.request,
      response: saved.response,
      baseRevision: null,
    };

    invokeMock.mockResolvedValueOnce(list);
    expect(await desktopClient.exampleList({ requestId })).toEqual(list);
    expect(invokeMock).toHaveBeenLastCalledWith('example_list', { params: { requestId } });

    invokeMock.mockResolvedValueOnce(saved);
    expect(await desktopClient.exampleLoad({ requestId, exampleId })).toEqual(saved);
    expect(invokeMock).toHaveBeenLastCalledWith('example_load', {
      params: { requestId, exampleId },
    });

    invokeMock.mockResolvedValueOnce(saved);
    expect(await desktopClient.exampleSave({ draft })).toEqual(saved);
    expect(invokeMock).toHaveBeenLastCalledWith('example_save', { params: { draft } });

    invokeMock.mockResolvedValueOnce(list);
    expect(await desktopClient.exampleDelete({ requestId, exampleId })).toEqual(list);
    expect(invokeMock).toHaveBeenLastCalledWith('example_delete', {
      params: { requestId, exampleId },
    });

    const error: ApiError = {
      code: 'EXAMPLE_NOT_FOUND',
      message: 'Saved example was not found',
      retryable: false,
      fieldErrors: [],
      details: null,
    };
    for (const [call, command, args] of [
      [() => desktopClient.exampleList({ requestId }), 'example_list', { params: { requestId } }],
      [
        () => desktopClient.exampleLoad({ requestId, exampleId }),
        'example_load',
        { params: { requestId, exampleId } },
      ],
      [() => desktopClient.exampleSave({ draft }), 'example_save', { params: { draft } }],
      [
        () => desktopClient.exampleDelete({ requestId, exampleId }),
        'example_delete',
        { params: { requestId, exampleId } },
      ],
    ] as Array<[() => Promise<unknown>, string, unknown]>) {
      invokeMock.mockReset();
      invokeMock.mockRejectedValueOnce(error);
      await expect(call()).rejects.toEqual(error);
      expect(invokeMock).toHaveBeenLastCalledWith(command, args);
    }
  });

  it('maps collection, folder, tree move and request delete commands and placement params', async () => {
    const workspace: WorkspaceOpenResponse = {
      workspaceId: 'ws-1',
      workspaceName: 'Local Workspace',
      formatVersion: 1,
      collections: [
        {
          id: 'col-default',
          name: 'Default',
          revision: 'rev-0123456789abcdef0123456789abcdef',
          nodes: [{ kind: 'request', requestId: 'req-1' }],
          requestIds: ['req-1'],
        },
      ],
      requests: [
        {
          id: 'req-1',
          name: 'Login',
          method: 'GET',
          url: 'http://127.0.0.1:8787/ok',
          revision: 'rev-1',
        },
      ],
    };
    const placement = {
      collectionId: 'col-default',
      parentFolderId: null,
      index: 0,
      baseRevision: 'rev-0123456789abcdef0123456789abcdef',
    };
    invokeMock.mockResolvedValueOnce(definition);
    expect(await desktopClient.requestSave({ draft, placement })).toEqual(definition);
    expect(invokeMock).toHaveBeenLastCalledWith('request_save', {
      params: { draft, placement },
    });

    const commands: [() => Promise<WorkspaceOpenResponse>, string, Record<string, unknown>][] = [
      [
        () => desktopClient.collectionCreate({ name: 'Second' }),
        'collection_create',
        { params: { name: 'Second' } },
      ],
      [
        () =>
          desktopClient.collectionUpdate({
            collectionId: 'col-default',
            name: 'Renamed',
            baseRevision: placement.baseRevision,
          }),
        'collection_update',
        {
          params: {
            collectionId: 'col-default',
            name: 'Renamed',
            baseRevision: placement.baseRevision,
          },
        },
      ],
      [
        () => desktopClient.collectionDelete({ collectionId: 'col-default' }),
        'collection_delete',
        { params: { collectionId: 'col-default' } },
      ],
      [
        () =>
          desktopClient.folderCreate({
            collectionId: 'col-default',
            parentFolderId: null,
            name: 'Auth',
            baseRevision: placement.baseRevision,
          }),
        'folder_create',
        {
          params: {
            collectionId: 'col-default',
            parentFolderId: null,
            name: 'Auth',
            baseRevision: placement.baseRevision,
          },
        },
      ],
      [
        () =>
          desktopClient.folderUpdate({
            collectionId: 'col-default',
            folderId: 'fld-0123456789abcdef0123456789abcdef',
            name: 'Auth 2',
            baseRevision: placement.baseRevision,
          }),
        'folder_update',
        {
          params: {
            collectionId: 'col-default',
            folderId: 'fld-0123456789abcdef0123456789abcdef',
            name: 'Auth 2',
            baseRevision: placement.baseRevision,
          },
        },
      ],
      [
        () =>
          desktopClient.folderDelete({
            collectionId: 'col-default',
            folderId: 'fld-0123456789abcdef0123456789abcdef',
            baseRevision: placement.baseRevision,
          }),
        'folder_delete',
        {
          params: {
            collectionId: 'col-default',
            folderId: 'fld-0123456789abcdef0123456789abcdef',
            baseRevision: placement.baseRevision,
          },
        },
      ],
      [
        () =>
          desktopClient.treeMove({
            collectionId: 'col-default',
            nodeKind: 'request',
            nodeId: 'req-1',
            targetParentFolderId: null,
            targetIndex: 2,
            baseRevision: placement.baseRevision,
          }),
        'tree_move',
        {
          params: {
            collectionId: 'col-default',
            nodeKind: 'request',
            nodeId: 'req-1',
            targetParentFolderId: null,
            targetIndex: 2,
            baseRevision: placement.baseRevision,
          },
        },
      ],
      [
        () => desktopClient.requestDelete({ requestId: 'req-1' }),
        'request_delete',
        { params: { requestId: 'req-1' } },
      ],
    ];
    for (const [call, command, expectedArgs] of commands) {
      invokeMock.mockReset();
      invokeMock.mockResolvedValueOnce(workspace);
      expect(await call()).toEqual(workspace);
      expect(invokeMock).toHaveBeenLastCalledWith(command, expectedArgs);

      invokeMock.mockReset();
      const apiError: ApiError = {
        code: command.startsWith('collection') ? 'COLLECTION_NOT_FOUND' : 'FOLDER_NOT_FOUND',
        message: 'missing',
        retryable: false,
        fieldErrors: [],
        details: null,
      };
      invokeMock.mockRejectedValueOnce(apiError);
      await expect(call()).rejects.toEqual(apiError);
      expect(invokeMock).toHaveBeenLastCalledWith(command, expectedArgs);
    }
  });

  it('maps variable scope commands, params and structured errors without rewriting values', async () => {
    const scope = {
      variables: [{ key: 'base', value: 'https://example.test', enabled: true }],
      revision: 'rev-0123456789abcdef0123456789abcdef',
    };
    const commands: Array<[() => Promise<unknown>, string, unknown]> = [
      [() => desktopClient.globalsLoad(), 'globals_load', undefined],
      [
        () =>
          desktopClient.globalsUpdate({
            variables: scope.variables,
            baseRevision: scope.revision,
          }),
        'globals_update',
        {
          params: {
            variables: scope.variables,
            baseRevision: scope.revision,
          },
        },
      ],
      [
        () => desktopClient.collectionVariablesLoad({ collectionId: 'col-default' }),
        'collection_variables_load',
        { params: { collectionId: 'col-default' } },
      ],
      [
        () =>
          desktopClient.collectionVariablesUpdate({
            collectionId: 'col-default',
            variables: scope.variables,
            baseRevision: null,
          }),
        'collection_variables_update',
        {
          params: {
            collectionId: 'col-default',
            variables: scope.variables,
            baseRevision: null,
          },
        },
      ],
    ];
    for (const [call, command, expectedArgs] of commands) {
      invokeMock.mockReset();
      invokeMock.mockResolvedValueOnce(scope);
      expect(await call()).toEqual(scope);
      if (expectedArgs === undefined) {
        expect(invokeMock).toHaveBeenLastCalledWith(command);
      } else {
        expect(invokeMock).toHaveBeenLastCalledWith(command, expectedArgs);
      }
      invokeMock.mockReset();
      const conflict: ApiError = {
        code: 'SAVE_CONFLICT',
        message: 'conflict',
        retryable: false,
        fieldErrors: [],
        details: { currentRevision: 'rev-next' },
      };
      invokeMock.mockRejectedValueOnce(conflict);
      await expect(call()).rejects.toEqual(conflict);
    }
  });

  it('maps V0.1-010 tree auth and OAuth2 commands with exact parameter keys', async () => {
    const authList: AuthListResponse = { authConfigs: [] };
    const workspace: WorkspaceOpenResponse = {
      workspaceId: 'ws-1',
      workspaceName: 'Local Workspace',
      formatVersion: 1,
      collections: [],
      requests: [],
    };
    const treeParams = {
      collectionId: 'col-0123456789abcdef0123456789abcdef',
      nodeKind: 'folder' as const,
      nodeId: 'fld-0123456789abcdef0123456789abcdef',
      authMode: 'config' as const,
      authRef: 'auth-0123456789abcdef0123456789abcdef',
      baseRevision: 'rev-1',
    };
    invokeMock.mockResolvedValueOnce(workspace);
    expect(await desktopClient.treeAuthUpdate(treeParams)).toEqual(workspace);
    expect(invokeMock).toHaveBeenLastCalledWith('tree_auth_update', { params: treeParams });

    const authId = 'auth-0123456789abcdef0123456789abcdef';
    const begin = {
      authUrl: 'https://idp.example.test/authorize?state=s',
      state: 's',
      expiresAt: '2026-12-23T00:00:00Z',
    };
    invokeMock.mockResolvedValueOnce(begin);
    expect(await desktopClient.authOAuth2Begin({ authId })).toEqual(begin);
    expect(invokeMock).toHaveBeenLastCalledWith('auth_oauth2_begin', { params: { authId } });

    const complete = { authId, callbackUrl: 'http://127.0.0.1:53682/callback?code=c&state=s' };
    invokeMock.mockResolvedValueOnce(authList);
    expect(await desktopClient.authOAuth2Complete(complete)).toEqual(authList);
    expect(invokeMock).toHaveBeenLastCalledWith('auth_oauth2_complete', { params: complete });

    for (const [method, command] of [
      [desktopClient.authOAuth2Acquire, 'auth_oauth2_acquire'],
      [desktopClient.authOAuth2Refresh, 'auth_oauth2_refresh'],
      [desktopClient.authOAuth2Clear, 'auth_oauth2_clear'],
    ] as const) {
      invokeMock.mockResolvedValueOnce(authList);
      expect(await method({ authId })).toEqual(authList);
      expect(invokeMock).toHaveBeenLastCalledWith(command, { params: { authId } });
    }
  });

  it('maps V0.1-011 import preview/apply/discard and cURL export commands', async () => {
    const summary = {
      total: 1,
      complete: 1,
      partial: 0,
      unsupported: 0,
      lostScript: 0,
      unrecognizedAuth: 0,
      variableToConfirm: 0,
      sourceConflict: 0,
      targetConstraint: 0,
    };
    const plan: ImportPlanResponse = {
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
          name: 'GET /ok',
          method: 'GET',
          url: 'https://example.test/ok',
          selected: true,
          status: 'complete',
          diagnostics: [],
        },
      ],
      collectionVariables: [],
      variablesToConfirm: [],
      mappingReport: { summary, entries: [] },
      conflicts: [],
    };
    const createParams: ImportPlanCreateParams = {
      expectedKind: 'auto',
      displayName: 'Lab',
      text: "curl 'https://example.test/ok'",
      files: [],
    };
    invokeMock.mockResolvedValueOnce(plan);
    expect(await desktopClient.importPlanCreate(createParams)).toEqual(plan);
    expect(invokeMock).toHaveBeenLastCalledWith('import_plan_create', { params: createParams });

    invokeMock.mockResolvedValueOnce({ discarded: true });
    expect(await desktopClient.importPlanDiscard({ planId: 'imp-1' })).toEqual({ discarded: true });
    expect(invokeMock).toHaveBeenLastCalledWith('import_plan_discard', {
      params: { planId: 'imp-1' },
    });

    const workspace: WorkspaceOpenResponse = {
      workspaceId: 'ws-1',
      workspaceName: 'Local Workspace',
      formatVersion: 1,
      collections: [],
      requests: [],
    };
    const applied: ImportApplyResponse = {
      collectionId: 'col-1',
      collectionName: 'Lab',
      created: [{ itemId: 'item-1', requestId: 'req-1', name: 'GET /ok', sourcePath: 'curl' }],
      skipped: [],
      conflicts: [],
      mappingReport: { summary, entries: [] },
      workspace,
      firstRequestId: 'req-1',
    };
    const applyParams: ImportApplyParams = {
      planId: 'imp-1',
      selectedItemIds: ['item-1'],
      collectionName: 'Lab',
      conflictPolicy: 'skip',
      variables: [{ key: 'baseUrl', value: 'https://example.test', enabled: true }],
    };
    invokeMock.mockResolvedValueOnce(applied);
    expect(await desktopClient.importApply(applyParams)).toEqual(applied);
    expect(invokeMock).toHaveBeenLastCalledWith('import_apply', { params: applyParams });

    const exported: RequestExportCurlResponse = {
      curl: "curl -X 'GET' 'https://example.test/ok'",
      redactedFields: [],
      diagnostics: [],
      authNotExported: false,
    };
    const exportParams: RequestExportCurlParams = { draft };
    invokeMock.mockResolvedValueOnce(exported);
    expect(await desktopClient.requestExportCurl(exportParams)).toEqual(exported);
    expect(invokeMock).toHaveBeenLastCalledWith('request_export_curl', {
      params: exportParams,
    });
  });

  it('maps endpoint folder load and delete commands with exact parameter keys', async () => {
    const collectionId = 'col-0123456789abcdef0123456789abcdef';
    const folderId = 'fld-0123456789abcdef0123456789abcdef';
    const treeRevision = 'rev-0123456789abcdef0123456789abcdef';
    const folder: EndpointFolderDto = {
      id: folderId,
      name: 'Users',
      authMode: 'config',
      authRef: 'auth-0123456789abcdef0123456789abcdef',
      variables: { mode: 'set', value: [{ key: 'region', value: 'eu', enabled: true }] },
      scripts: { mode: 'inherit' },
      network: { mode: 'inherit' },
      timeoutMs: { mode: 'inherit' },
      children: [],
    };
    const tree: EndpointTreeSummary = {
      collectionId,
      revision: treeRevision,
      nodes: [],
    };

    invokeMock.mockResolvedValueOnce(folder);
    expect(await desktopClient.endpointFolderLoad({ collectionId, folderId })).toEqual(folder);
    expect(invokeMock).toHaveBeenLastCalledWith('endpoint_folder_load', {
      params: { collectionId, folderId },
    });

    const deleteParams = { collectionId, folderId, baseTreeRevision: treeRevision };
    invokeMock.mockResolvedValueOnce(tree);
    expect(await desktopClient.endpointFolderDelete(deleteParams)).toEqual(tree);
    expect(invokeMock).toHaveBeenLastCalledWith('endpoint_folder_delete', {
      params: deleteParams,
    });

    invokeMock.mockResolvedValueOnce(folder);
    await desktopClient.endpointFolderLoad({ collectionId, folderId });
    expect(invokeMock).toHaveBeenLastCalledWith('endpoint_folder_load', {
      params: { collectionId, folderId },
    });
  });
});
