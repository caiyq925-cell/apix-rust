import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { expect, vi } from 'vitest';
import { App } from '../../App';
import { desktopClient } from '../../contract/client';
import { IPC_CONTRACT_VERSION } from '../../contract/generated';
import type {
  ApiError,
  ExecutionEvent,
  RequestDefinition,
  WorkspaceOpenResponse,
} from '../../contract/generated';

export const healthOk = {
  status: 'ready' as const,
  contractVersion: IPC_CONTRACT_VERSION,
  timestamp: '2026-12-24T00:00:00Z',
};

export const definitions: Record<string, RequestDefinition> = {
  'req-a': definition('req-a', 'GET', 'http://api.test/a', 'rev-a'),
  'req-b': definition('req-b', 'POST', 'http://api.test/b', 'rev-b'),
  'req-c': definition('req-c', 'PUT', 'http://api.test/c', 'rev-c'),
  'req-d': definition('req-d', 'DELETE', 'http://api.test/d', 'rev-d'),
  'req-e': definition('req-e', 'PATCH', 'http://api.test/e', 'rev-e'),
};

export function definition(
  id: string,
  method: RequestDefinition['method'],
  url: string,
  revision: string,
): RequestDefinition {
  return {
    formatVersion: 1,
    id,
    name: id === 'req-a' ? 'Alpha' : undefined,
    revision,
    method,
    url,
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
  };
}

export function workspaceFixture(
  overrides: Partial<WorkspaceOpenResponse> = {},
): WorkspaceOpenResponse {
  return {
    workspaceId: 'ws-tabs-1',
    workspaceName: 'Tabs Workspace',
    formatVersion: 1,
    collections: [
      {
        id: 'col-a',
        name: 'Collection A',
        revision: 'rev-col-a',
        nodes: [{ kind: 'request', requestId: 'req-a' }],
        requestIds: ['req-a'],
      },
      {
        id: 'col-b',
        name: 'Collection B',
        revision: 'rev-col-b',
        nodes: [
          { kind: 'request', requestId: 'req-b' },
          { kind: 'request', requestId: 'req-c' },
          { kind: 'request', requestId: 'req-d' },
          { kind: 'request', requestId: 'req-e' },
        ],
        requestIds: ['req-b', 'req-c', 'req-d', 'req-e'],
      },
    ],
    requests: [
      { id: 'req-a', name: 'Alpha', method: 'GET', url: 'http://api.test/a', revision: 'rev-a' },
      { id: 'req-b', method: 'POST', url: 'http://api.test/b', revision: 'rev-b' },
      { id: 'req-c', method: 'PUT', url: 'http://api.test/c', revision: 'rev-c' },
      { id: 'req-d', method: 'DELETE', url: 'http://api.test/d', revision: 'rev-d' },
      { id: 'req-e', method: 'PATCH', url: 'http://api.test/e', revision: 'rev-e' },
    ],
    ...overrides,
  };
}

export function apiError(code: string, message = 'error'): ApiError {
  return { code, message, retryable: false, fieldErrors: [], details: null };
}

export interface Deferred<T> {
  promise: Promise<T>;
  resolve: (value: T) => void;
  reject: (reason?: unknown) => void;
}

export function deferred<T>(): Deferred<T> {
  let resolve: (value: T) => void = () => undefined;
  let reject: (reason?: unknown) => void = () => undefined;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

export interface ExecuteCall {
  params: Parameters<typeof desktopClient.requestExecute>[0];
  onEvent: (event: ExecutionEvent) => void;
  resolve: (value: { executionId: string }) => void;
  reject: (reason?: unknown) => void;
}

export function mockExecutions(): ExecuteCall[] {
  const calls: ExecuteCall[] = [];
  vi.mocked(desktopClient.requestExecute).mockImplementation(
    (params, onEvent) =>
      new Promise((resolve, reject) => {
        calls.push({ params, onEvent, resolve, reject });
      }),
  );
  return calls;
}

export function startedEvent(executionId: string, sequence: number): ExecutionEvent {
  return {
    type: 'started',
    executionId,
    sequence: String(sequence),
    timestamp: '2026-12-24T00:00:00Z',
  };
}

export function previewEvent(executionId: string, sequence: number, text: string): ExecutionEvent {
  return {
    type: 'preview',
    executionId,
    sequence: String(sequence),
    timestamp: '2026-12-24T00:00:00Z',
    text,
    truncated: false,
    invalidUtf8: false,
  };
}

export function completedEvent(executionId: string, sequence: number): ExecutionEvent {
  return {
    type: 'completed',
    executionId,
    sequence: String(sequence),
    timestamp: '2026-12-24T00:00:00Z',
    statusCode: 200,
    durationMs: '12',
    bodySizeBytes: '4',
    previewTruncated: false,
    previewInvalidUtf8: false,
  };
}

export function cancelledEvent(executionId: string, sequence: number): ExecutionEvent {
  return {
    type: 'cancelled',
    executionId,
    sequence: String(sequence),
    timestamp: '2026-12-24T00:00:00Z',
    durationMs: '5',
    bodySizeBytes: '0',
    httpStatus: null,
    previewTruncated: false,
    previewInvalidUtf8: false,
  };
}

export function tabElements(): HTMLElement[] {
  return Array.from(document.querySelectorAll<HTMLElement>('.tab-strip [role="tab"]'));
}

export function tabByTitle(pattern: RegExp): HTMLElement {
  const tab = tabElements().find((element) =>
    pattern.test(element.getAttribute('aria-label') ?? ''),
  );
  if (tab === undefined) throw new Error(`missing tab ${pattern}`);
  return tab;
}

export function closeButton(tab: HTMLElement): HTMLButtonElement {
  const button = tab.parentElement?.querySelector<HTMLButtonElement>('.tab-close');
  if (button === null || button === undefined) throw new Error('missing close button');
  return button;
}

export function findTreeRequest(pattern: RegExp): HTMLElement {
  const buttons = Array.from(
    document.querySelectorAll<HTMLElement>('.tree-node-request button.request-item'),
  );
  const found = buttons.find(
    (button) =>
      pattern.test(button.textContent ?? '') ||
      pattern.test(button.getAttribute('title') ?? '') ||
      pattern.test(
        `http://api.test/${(button.closest('[data-tree-key]')?.getAttribute('data-tree-key') ?? '').replace('request:req-', '')}`,
      ),
  );
  if (found === undefined) throw new Error(`missing tree request ${pattern}`);
  return found;
}

export async function openViaTree(pattern: RegExp, expectedUrl: string): Promise<void> {
  fireEvent.click(findTreeRequest(pattern));
  await waitFor(() => expect(urlInput().value).toBe(expectedUrl));
}

export function urlInput(): HTMLInputElement {
  return screen.getByLabelText('请求 URL') as HTMLInputElement;
}

export function toastByKey(key: string): HTMLElement | null {
  return document.querySelector<HTMLElement>(`.toast[data-toast-key="${key}"]`);
}

export function flushMicrotasks(rounds = 6): Promise<void> {
  return Array.from({ length: rounds }).reduce<Promise<void>>(
    (previous) =>
      previous.then(
        () =>
          new Promise<void>((resolve) => {
            setTimeout(resolve, 0);
          }),
      ),
    Promise.resolve(),
  );
}

export async function renderApp(expectedUrl = 'http://api.test/a'): Promise<void> {
  render(<App />);
  await waitFor(() => expect(urlInput().value).toBe(expectedUrl));
}
