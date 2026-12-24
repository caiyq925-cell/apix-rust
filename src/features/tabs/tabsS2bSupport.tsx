import { vi } from 'vitest';
import { desktopClient } from '../../contract/client';
import type {
  ExecutionEvent,
  RequestDefinition,
  WorkspaceOpenResponse,
} from '../../contract/generated';
import { definition, definitions } from './tabsTestSupport';

export const LONG_REQUESTS: Record<string, RequestDefinition> = {
  'req-long-1': definition(
    'req-long-1',
    'GET',
    'http://api.test/v1/organizations/acme-corporation/projects/alpha-project/items/one?include=details&verbose=true',
    'rev-long-1',
  ),
  'req-long-2': definition(
    'req-long-2',
    'POST',
    'http://api.test/v1/organizations/acme-corporation/projects/alpha-project/items/two?include=details&verbose=true',
    'rev-long-2',
  ),
  'req-long-3': definition(
    'req-long-3',
    'PUT',
    'http://api.test/v1/organizations/acme-corporation/projects/alpha-project/items/three?include=details&verbose=true',
    'rev-long-3',
  ),
  'req-long-4': definition(
    'req-long-4',
    'PATCH',
    'http://api.test/v1/organizations/acme-corporation/projects/alpha-project/items/four?include=details&verbose=true',
    'rev-long-4',
  ),
  'req-long-5': definition(
    'req-long-5',
    'DELETE',
    'http://api.test/v1/organizations/acme-corporation/projects/alpha-project/items/five?include=details&verbose=true',
    'rev-long-5',
  ),
  'req-long-6': definition(
    'req-long-6',
    'HEAD',
    'http://api.test/v1/organizations/acme-corporation/projects/alpha-project/items/six?include=details&verbose=true',
    'rev-long-6',
  ),
  'req-long-7': definition(
    'req-long-7',
    'OPTIONS',
    'http://api.test/v1/organizations/acme-corporation/projects/alpha-project/items/seven?include=details&verbose=true',
    'rev-long-7',
  ),
  'req-long-8': definition(
    'req-long-8',
    'GET',
    'http://api.test/v1/organizations/acme-corporation/projects/alpha-project/items/eight?include=details&verbose=true',
    'rev-long-8',
  ),
};

export function longTitlesWorkspace(): WorkspaceOpenResponse {
  const ids = Object.keys(LONG_REQUESTS);
  return {
    workspaceId: 'ws-long-titles',
    workspaceName: 'Long Titles Workspace',
    formatVersion: 1,
    collections: [
      {
        id: 'col-long',
        name: 'Long Requests',
        revision: 'rev-col-long',
        nodes: ids.map((requestId) => ({ kind: 'request' as const, requestId })),
        requestIds: ids,
      },
    ],
    requests: ids.map((id) => {
      const def = LONG_REQUESTS[id];
      return {
        id,
        name: def.name,
        method: def.method,
        url: def.url,
        revision: def.revision,
      };
    }),
  };
}

export function installS2bDefaults(
  defs: Record<string, RequestDefinition> = {},
  workspace?: WorkspaceOpenResponse,
): void {
  const definitionMap = { ...definitions, ...LONG_REQUESTS, ...defs };
  vi.mocked(desktopClient.healthCheck)
    .mockReset()
    .mockResolvedValue({
      status: 'ready' as const,
      contractVersion: '2' as const,
      timestamp: '2026-12-24T00:00:00Z',
    });
  vi.mocked(desktopClient.workspaceOpen)
    .mockReset()
    .mockResolvedValue(workspace ?? longTitlesWorkspace());
  vi.mocked(desktopClient.requestLoad)
    .mockReset()
    .mockImplementation(async ({ requestId }) => {
      const found = definitionMap[requestId];
      if (found === undefined) throw new Error(`missing request ${requestId}`);
      return found;
    });
  vi.mocked(desktopClient.requestSave)
    .mockReset()
    .mockImplementation(async ({ draft }) => ({
      ...(Object.values(definitionMap)[0] as RequestDefinition),
      ...draft,
      id: draft.id ?? 'req-new',
      name: draft.name,
      revision: 'rev-saved',
    }));
  vi.mocked(desktopClient.requestExecute).mockReset().mockResolvedValue({ executionId: 'exec-1' });
  vi.mocked(desktopClient.requestCancel).mockReset().mockResolvedValue({
    executionId: 'exec-1',
    outcome: 'requested',
  });
  vi.mocked(desktopClient.historyList)
    .mockReset()
    .mockResolvedValue({ items: [], nextCursor: null });
  vi.mocked(desktopClient.executionReadBody).mockReset();
  vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue({
    environments: [],
    activeEnvironmentId: null,
  });
  vi.mocked(desktopClient.authList).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.exampleList)
    .mockReset()
    .mockImplementation(async ({ requestId }) => ({
      requestId,
      examples: [],
    }));
  vi.mocked(desktopClient.exampleDelete).mockReset();
  vi.mocked(desktopClient.globalsLoad)
    .mockReset()
    .mockResolvedValue({ variables: [], revision: null });
  vi.mocked(desktopClient.collectionVariablesLoad)
    .mockReset()
    .mockResolvedValue({ variables: [], revision: null });
  vi.mocked(desktopClient.collectionVariablesUpdate)
    .mockReset()
    .mockImplementation(async ({ variables }) => ({ variables, revision: 'rev-saved' }));
  vi.mocked(desktopClient.globalsUpdate)
    .mockReset()
    .mockImplementation(async ({ variables }) => ({ variables, revision: 'rev-saved' }));
  vi.mocked(desktopClient.networkLoad)
    .mockReset()
    .mockResolvedValue({
      revision: null,
      settings: {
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
        proxy: { mode: 'none', url: null, noProxy: [] },
        cookieJar: { enabled: true, domainsAllowlist: [] },
      },
      certificates: { caConfigured: false, clientIdentityConfigured: false },
    });
  vi.mocked(desktopClient.cookieJarList).mockReset().mockResolvedValue({ cookies: [] });
  vi.mocked(desktopClient.requestDelete).mockReset();
  Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
  window.localStorage.removeItem('apix.workbench.splitRatio');
  window.localStorage.removeItem('apix.tree.collapsed');
}

export function restoreS2bEnvironment(): void {
  Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  window.localStorage.removeItem('apix.workbench.splitRatio');
  window.localStorage.removeItem('apix.tree.collapsed');
}

export function startedEvent(executionId: string, sequence: number): ExecutionEvent {
  return {
    type: 'started',
    executionId,
    sequence: String(sequence),
    timestamp: '2026-12-24T00:00:00Z',
  };
}

export function completedEvent(executionId: string, sequence: number): ExecutionEvent {
  return {
    type: 'completed',
    executionId,
    sequence: String(sequence),
    timestamp: '2026-12-24T00:00:00Z',
    statusCode: 200,
    durationMs: '5',
    bodySizeBytes: '2',
    previewTruncated: false,
    previewInvalidUtf8: false,
  };
}
