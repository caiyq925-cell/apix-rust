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
  BodySlice,
  CancelResponse,
  ExecuteResponse,
  ExecutionEvent,
  HealthResponse,
  HistoryPage,
  RequestDefinition,
  RequestDraft,
  WorkspaceOpenResponse,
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
  preRequestScript: null,
  postResponseScript: null,
  timeoutMs: '30000',
  baseRevision: 'rev-1',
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
  preRequestScript: null,
  postResponseScript: null,
  timeoutMs: '30000',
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
});
