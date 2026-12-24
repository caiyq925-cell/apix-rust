import { describe, expect, it } from 'vitest';
import { PREVIEW_LIMIT_BYTES, type RequestDraft } from './contract/generated';
import {
  applyCancelIntent,
  applyCancelResult,
  applyExecuteResponse,
  applyExecutionEvent,
  arrayBufferToBase64,
  base64DecodedByteLength,
  beginCancelRequest,
  buildRequestExecuteParams,
  canAcceptNewExecution,
  decodeBase64Text,
  defaultResponseExampleName,
  detectPathPlaceholders,
  draftFromExample,
  type ExecutionState,
  exampleCopyName,
  exampleResponseFromExecution,
  newExecutionState,
  normalizeTimeoutInput,
  parseBulkHeaders,
  resolvePathPlaceholders,
  savedExampleRequestFromDraft,
  serializeBulkHeaders,
  toApiError,
  withTemporaryVariables,
} from './workbench';

describe('workbench execution state machine and helpers', () => {
  it('applies ordered events within one execution and ignores duplicate or out-of-order sequences', () => {
    let state = newExecutionState(1);
    state = applyExecutionEvent(state, {
      type: 'started',
      executionId: 'exec-1',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
    });
    expect(state.phase).toBe('running');
    expect(state.executionId).toBe('exec-1');
    state = applyExecutionEvent(state, {
      type: 'responseMetadata',
      executionId: 'exec-1',
      sequence: '2',
      timestamp: '2026-12-21T00:00:00Z',
      statusCode: 200,
      headers: [{ key: 'A', value: '1', enabled: true }],
    });
    const duplicate = applyExecutionEvent(state, {
      type: 'progress',
      executionId: 'exec-1',
      sequence: '2',
      timestamp: '2026-12-21T00:00:00Z',
      receivedBytes: '999',
    });
    expect(duplicate).toBe(state);
    const stale = applyExecutionEvent(state, {
      type: 'progress',
      executionId: 'exec-1',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
      receivedBytes: '999',
    });
    expect(stale).toBe(state);
    expect(state.receivedBytes).toBe('0');
  });

  it('binds identity from the first event and ignores events from another execution', () => {
    let state = newExecutionState(2);
    state = applyExecutionEvent(state, {
      type: 'preview',
      executionId: 'exec-old',
      sequence: '9',
      timestamp: '2026-12-21T00:00:00Z',
      text: 'old',
      truncated: false,
      invalidUtf8: false,
    });
    expect(state.executionId).toBe('exec-old');
    const polluted = applyExecutionEvent(state, {
      type: 'preview',
      executionId: 'exec-new',
      sequence: '10',
      timestamp: '2026-12-21T00:00:00Z',
      text: 'new',
      truncated: false,
      invalidUtf8: false,
    });
    expect(polluted).toBe(state);
    expect(state.preview).toBe('old');

    let fresh = newExecutionState(3);
    fresh = applyExecutionEvent(fresh, {
      type: 'started',
      executionId: 'exec-new',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
    });
    const lateOldEvent = applyExecutionEvent(fresh, {
      type: 'completed',
      executionId: 'exec-old',
      sequence: '99',
      timestamp: '2026-12-21T00:00:00Z',
      statusCode: 200,
      durationMs: '5',
      bodySizeBytes: '0',
      previewTruncated: false,
      previewInvalidUtf8: false,
    });
    expect(lateOldEvent).toBe(fresh);
    expect(fresh.phase).toBe('running');
  });

  it('bounds preview accumulation at the configured preview limit', () => {
    let state = newExecutionState(1);
    state = applyExecutionEvent(state, {
      type: 'preview',
      executionId: 'exec-1',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
      text: 'a'.repeat(PREVIEW_LIMIT_BYTES - 2),
      truncated: false,
      invalidUtf8: false,
    });
    state = applyExecutionEvent(state, {
      type: 'preview',
      executionId: 'exec-1',
      sequence: '2',
      timestamp: '2026-12-21T00:00:00Z',
      text: 'bbbb',
      truncated: true,
      invalidUtf8: true,
    });
    expect(state.preview.length).toBe(PREVIEW_LIMIT_BYTES);
    expect(state.previewTruncated).toBe(true);
    expect(state.previewInvalidUtf8).toBe(true);
  });

  it('keeps cancelling phase on late preview events and reaches cancelled terminal', () => {
    let state: ExecutionState = {
      ...newExecutionState(1),
      executionId: 'exec-1',
      phase: 'cancelling',
    };
    state = applyExecutionEvent(state, {
      type: 'preview',
      executionId: 'exec-1',
      sequence: '2',
      timestamp: '2026-12-21T00:00:00Z',
      text: 'partial',
      truncated: false,
      invalidUtf8: false,
    });
    expect(state.phase).toBe('cancelling');
    state = applyExecutionEvent(state, {
      type: 'cancelled',
      executionId: 'exec-1',
      sequence: '3',
      timestamp: '2026-12-21T00:00:00Z',
      durationMs: '9',
      bodySizeBytes: '7',
      httpStatus: 200,
      previewTruncated: false,
      previewInvalidUtf8: false,
    });
    expect(state.phase).toBe('cancelled');
    expect(state.preview).toBe('partial');
    expect(state.httpStatus).toBe(200);
    const afterTerminal = applyExecutionEvent(state, {
      type: 'preview',
      executionId: 'exec-1',
      sequence: '4',
      timestamp: '2026-12-21T00:00:00Z',
      text: 'late',
      truncated: false,
      invalidUtf8: false,
    });
    expect(afterTerminal).toBe(state);
  });

  it('handles execute response before Started and Started before execute response', () => {
    const beforeStarted = applyExecuteResponse(newExecutionState(1), 'exec-1');
    expect(beforeStarted.executionId).toBe('exec-1');
    expect(beforeStarted.phase).toBe('running');
    expect(beforeStarted.handshake).toBe('settled');
    const afterStartedEvent = applyExecutionEvent(beforeStarted, {
      type: 'started',
      executionId: 'exec-1',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
    });
    expect(afterStartedEvent.phase).toBe('running');
    expect(afterStartedEvent.eventCount).toBe(1);

    let startedFirst = applyExecutionEvent(newExecutionState(2), {
      type: 'started',
      executionId: 'exec-2',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
    });
    expect(startedFirst.phase).toBe('running');
    expect(startedFirst.handshake).toBe('pending');
    startedFirst = applyExecuteResponse(startedFirst, 'exec-2');
    expect(startedFirst.handshake).toBe('settled');
    expect(startedFirst.executionId).toBe('exec-2');
    expect(startedFirst.phase).toBe('running');

    let mismatch = applyExecutionEvent(newExecutionState(3), {
      type: 'started',
      executionId: 'exec-3',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
    });
    mismatch = applyExecuteResponse(mismatch, 'exec-other');
    expect(mismatch.executionId).toBe('exec-3');
    expect(mismatch.handshake).toBe('settled');
  });

  it('preserves a terminal reached before execute resolves and gates new sends until settled', () => {
    let state = newExecutionState(4);
    state = applyExecutionEvent(state, {
      type: 'started',
      executionId: 'exec-4',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
    });
    state = applyExecutionEvent(state, {
      type: 'cancelled',
      executionId: 'exec-4',
      sequence: '2',
      timestamp: '2026-12-21T00:00:00Z',
      durationMs: '4',
      bodySizeBytes: '0',
      httpStatus: null,
      previewTruncated: false,
      previewInvalidUtf8: false,
    });
    expect(state.phase).toBe('cancelled');
    expect(state.handshake).toBe('pending');
    expect(canAcceptNewExecution(state)).toBe(false);
    state = applyExecuteResponse(state, 'exec-4');
    expect(state.phase).toBe('cancelled');
    expect(state.handshake).toBe('settled');
    expect(canAcceptNewExecution(state)).toBe(true);
  });

  it('records cancel intent without changing phase and only real cancel results move state', () => {
    let state = applyExecutionEvent(newExecutionState(5), {
      type: 'started',
      executionId: 'exec-5',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
    });
    state = applyCancelIntent(state);
    expect(state.cancelRequested).toBe(true);
    expect(state.phase).toBe('running');
    expect(beginCancelRequest(state).cancelInFlight).toBe(true);

    // Intent before the execution id is known still works once Started arrives.
    let early = applyCancelIntent(newExecutionState(6));
    expect(early.cancelRequested).toBe(true);
    expect(early.phase).toBe('starting');
    expect(beginCancelRequest(early)).toBe(early);
    early = applyExecutionEvent(early, {
      type: 'started',
      executionId: 'exec-6',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
    });
    expect(early.phase).toBe('running');
    expect(beginCancelRequest(early).cancelInFlight).toBe(true);

    let cancelling = beginCancelRequest(state);
    const repeatedIntent = applyCancelIntent(cancelling);
    expect(repeatedIntent).toBe(cancelling);
    cancelling = applyCancelResult(cancelling, 'exec-5', 'requested');
    expect(cancelling.phase).toBe('cancelling');
    expect(cancelling.cancelInFlight).toBe(false);
    expect(cancelling.cancelOutcome).toBe('requested');
    expect(beginCancelRequest(cancelling)).toBe(cancelling);
    // A stale cancel response for another execution id is ignored.
    expect(applyCancelResult(cancelling, 'exec-other', 'alreadyFinished')).toBe(cancelling);
    // alreadyFinished does not fabricate a terminal or cancelling phase.
    const alreadyDone = applyCancelResult(state, 'exec-5', 'alreadyFinished');
    expect(alreadyDone.phase).toBe('running');
    expect(alreadyDone.cancelOutcome).toBe('alreadyFinished');
    const completed = applyExecutionEvent(alreadyDone, {
      type: 'completed',
      executionId: 'exec-5',
      sequence: '2',
      timestamp: '2026-12-21T00:00:00Z',
      statusCode: 200,
      durationMs: '5',
      bodySizeBytes: '0',
      previewTruncated: false,
      previewInvalidUtf8: false,
    });
    expect(completed.phase).toBe('completed');
    expect(applyCancelIntent(completed)).toBe(completed);
  });

  it('accepts a new execution only after the previous context is terminal and settled', () => {
    expect(canAcceptNewExecution(null)).toBe(true);
    const starting = newExecutionState(1);
    expect(canAcceptNewExecution(starting)).toBe(false);
    const running = applyExecuteResponse(starting, 'exec-1');
    expect(canAcceptNewExecution(running)).toBe(false);
    const terminalPending = {
      ...running,
      phase: 'completed' as const,
      handshake: 'pending' as const,
    };
    expect(canAcceptNewExecution(terminalPending)).toBe(false);
    expect(canAcceptNewExecution({ ...terminalPending, handshake: 'settled' })).toBe(true);
  });

  it('normalizes timeout input and decodes base64 and IPC errors', () => {
    expect(normalizeTimeoutInput('001200')).toBe('1200');
    expect(normalizeTimeoutInput('')).toBe('0');
    expect(normalizeTimeoutInput('12ab34')).toBe('1234');
    expect(normalizeTimeoutInput('123456789012')).toBe('123456789');
    expect(decodeBase64Text(btoa('hello'))).toBe('hello');
    expect(toApiError({ code: 'INVALID_INPUT', message: 'bad', retryable: false })).toEqual({
      code: 'INVALID_INPUT',
      message: 'bad',
      retryable: false,
      fieldErrors: [],
      details: null,
    });
    expect(toApiError('boom').code).toBe('IPC_ERROR');
  });

  it('builds saved example snapshots, response previews and bounded copy names', () => {
    const draft: RequestDraft = {
      id: 'req-1',
      name: 'Base name',
      method: 'POST',
      url: 'http://127.0.0.1:8787/login',
      query: [{ key: 'q', value: '1', enabled: true }],
      headers: [{ key: 'Accept', value: 'application/json', enabled: true }],
      bodyKind: 'json',
      body: '{"user":"demo"}',
      formFields: [],
      preRequestScript: null,
      postResponseScript: 'post',
      timeoutMs: '5000',
      baseRevision: 'rev-1',
      authRef: 'auth-0123456789abcdef0123456789abcdef',
      pathParams: [],
      multipartFields: [],
      bodyFileName: null,
      graphqlVariables: '',
      graphqlOperationName: null,
      variables: [],
    };
    const snapshot = savedExampleRequestFromDraft(draft);
    expect(snapshot).toEqual({
      method: 'POST',
      url: 'http://127.0.0.1:8787/login',
      query: [{ key: 'q', value: '1', enabled: true }],
      headers: [{ key: 'Accept', value: 'application/json', enabled: true }],
      bodyKind: 'json',
      body: '{"user":"demo"}',
      formFields: [],
      preRequestScript: null,
      postResponseScript: 'post',
      timeoutMs: '5000',
      authRef: 'auth-0123456789abcdef0123456789abcdef',
      pathParams: [],
      multipartFields: [],
      bodyFileName: null,
      graphqlVariables: '',
      graphqlOperationName: null,
      variables: [],
    });
    expect('id' in snapshot).toBe(false);
    expect('name' in snapshot).toBe(false);
    expect('baseRevision' in snapshot).toBe(false);

    const restored = draftFromExample(snapshot, draft, 'req-1');
    expect(restored.id).toBe('req-1');
    expect(restored.name).toBe('Base name');
    expect(restored.baseRevision).toBe('rev-1');
    expect(restored.url).toBe(draft.url);
    expect(restored.postResponseScript).toBe('post');
    expect(restored.authRef).toBe(draft.authRef);

    let state = newExecutionState(1);
    state = applyExecuteResponse(state, 'exec-1');
    state = applyExecutionEvent(state, {
      type: 'responseMetadata',
      executionId: 'exec-1',
      sequence: '1',
      timestamp: '2026-12-21T00:00:00Z',
      statusCode: 201,
      headers: [{ key: 'Set-Cookie', value: '[REDACTED]', enabled: true }],
    });
    state = applyExecutionEvent(state, {
      type: 'preview',
      executionId: 'exec-1',
      sequence: '2',
      timestamp: '2026-12-21T00:00:00Z',
      text: 'abc',
      truncated: true,
      invalidUtf8: true,
    });
    state = applyExecutionEvent(state, {
      type: 'completed',
      executionId: 'exec-1',
      sequence: '3',
      timestamp: '2026-12-21T00:00:00Z',
      statusCode: 201,
      durationMs: '12',
      bodySizeBytes: '3',
      previewTruncated: true,
      previewInvalidUtf8: true,
    });
    expect(exampleResponseFromExecution(state)).toEqual({
      status: 201,
      headers: [{ key: 'Set-Cookie', value: '[REDACTED]' }],
      body: 'abc',
      bodyTruncated: true,
      bodyInvalidUtf8: true,
      bodyBytes: '3',
      durationMs: '12',
    });

    const suffix = ' (副本)';
    const copied = exampleCopyName('a'.repeat(130), suffix);
    expect(new TextEncoder().encode(copied).length).toBeLessThanOrEqual(128);
    expect(copied.endsWith(suffix)).toBe(true);
    expect(exampleCopyName('Login', ' (copy)')).toBe('Login (copy)');
  });
  it('handles path placeholder detection, bulk headers parsing and file helpers', () => {
    expect(
      detectPathPlaceholders('http://127.0.0.1:8787/users/:id/items/{slug}?x=:ignored#:frag'),
    ).toEqual(['id', 'slug']);
    expect(detectPathPlaceholders('http://{host}:8787/api/{{env}}/:userId')).toEqual(['userId']);
    expect(detectPathPlaceholders('http://127.0.0.1:8787/plain')).toEqual([]);

    const headers = [
      { key: 'Accept', value: 'application/json', enabled: true },
      { key: 'X-Off', value: 'no', enabled: false },
      { key: 'X-Dup', value: 'one', enabled: true },
      { key: 'X-Dup', value: 'two:colon', enabled: true },
      { key: 'X-Empty', value: '', enabled: true },
    ];
    const serialized = serializeBulkHeaders(headers);
    expect(serialized).toContain('// X-Off: no');
    const parsed = parseBulkHeaders(serialized);
    expect(parsed.errors).toEqual([]);
    expect(parsed.headers).toEqual(headers);

    const invalid = parseBulkHeaders(
      `MissingColon\n: empty\nX: bad\u0007value\n${'H: v\n'.repeat(257)}`,
    );
    expect(invalid.errors[0]).toEqual({ line: 1, kind: 'missingColon' });
    expect(invalid.errors[1]).toEqual({ line: 2, kind: 'emptyKey' });
    expect(invalid.errors[2]).toEqual({ line: 3, kind: 'controlChars' });
    expect(invalid.errors.some((issue) => issue.kind === 'tooManyRows')).toBe(true);

    const small = new TextEncoder().encode('hello').buffer as ArrayBuffer;
    const base64 = arrayBufferToBase64(small);
    expect(base64).toBe('aGVsbG8=');
    expect(base64DecodedByteLength(base64)).toBe(5);
    expect(
      defaultResponseExampleName({
        id: null,
        method: 'POST',
        url: 'http://127.0.0.1:8787/very/long/path',
        query: [],
        headers: [],
        bodyKind: 'none',
        body: '',
        formFields: [],
        pathParams: [],
        multipartFields: [],
        bodyFileName: null,
        graphqlVariables: '',
        graphqlOperationName: null,
        variables: [],
        preRequestScript: null,
        postResponseScript: null,
        timeoutMs: '5000',
        baseRevision: null,
        authRef: null,
      }),
    ).toBe('POST http://127.0.0.1:8787/very/long/path');
  });
});

describe('workbench request execute placement helper', () => {
  const baseDraft: RequestDraft = {
    id: null,
    method: 'GET',
    url: 'http://127.0.0.1:8787/echo',
    query: [],
    headers: [],
    bodyKind: 'none',
    body: '',
    formFields: [],
    preRequestScript: null,
    postResponseScript: null,
    timeoutMs: '30000',
    baseRevision: null,
    authRef: null,
    pathParams: [],
    multipartFields: [],
    bodyFileName: null,
    graphqlVariables: '',
    graphqlOperationName: null,
    variables: [],
  };

  it('passes pending placement for unsaved drafts and ignores stale placement for saved requests', () => {
    const pending = buildRequestExecuteParams(
      baseDraft,
      { collectionId: 'col-1', parentFolderId: 'fld-1' },
      'col-active',
      [],
    );
    expect(pending).toEqual({
      draft: baseDraft,
      collectionId: 'col-1',
      parentFolderId: 'fld-1',
    });

    const rootDraft = buildRequestExecuteParams(baseDraft, null, 'col-active', []);
    expect(rootDraft).toEqual({
      draft: baseDraft,
      collectionId: 'col-active',
      parentFolderId: null,
    });

    const rootPlacement = buildRequestExecuteParams(
      baseDraft,
      { collectionId: 'col-1', parentFolderId: null },
      'col-active',
      [],
    );
    expect(rootPlacement).toEqual({
      draft: baseDraft,
      collectionId: 'col-1',
      parentFolderId: null,
    });

    const savedDraft: RequestDraft = { ...baseDraft, id: 'req-1', baseRevision: 'rev-1' };
    const temporaryVariables = [{ key: 'temp', value: '1', enabled: true }];
    const saved = buildRequestExecuteParams(
      savedDraft,
      { collectionId: 'col-stale', parentFolderId: 'fld-stale' },
      'col-active',
      temporaryVariables,
    );
    expect(saved).toEqual({ draft: savedDraft, temporaryVariables });
    expect(saved.collectionId).toBeUndefined();
    expect(saved.parentFolderId).toBeUndefined();
  });
});

describe('workbench request helpers extracted from App', () => {
  it('derives detected and missing path placeholders in one pass', () => {
    expect(
      resolvePathPlaceholders('https://example.test/users/{id}/posts/:slug', [
        { key: 'id', value: '1', enabled: true },
        { key: 'slug', value: '', enabled: false },
      ]),
    ).toEqual({ detected: ['id', 'slug'], missing: ['slug'] });
    expect(resolvePathPlaceholders('https://example.test/health', [])).toEqual({
      detected: [],
      missing: [],
    });
  });

  it('attaches temporary variables only when the session list is non-empty', () => {
    const params = { draft: { id: null } };
    const temporary = [{ key: 'temp', value: '1', enabled: true }];
    expect(withTemporaryVariables(temporary, params)).toEqual({
      draft: { id: null },
      temporaryVariables: temporary,
    });
    expect(withTemporaryVariables([], params)).toBe(params);
  });
});
