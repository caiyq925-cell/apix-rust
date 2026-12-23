import {
  type ApiError,
  type CancelOutcome,
  type ExecutionEvent,
  PREVIEW_LIMIT_BYTES,
  type RequestDefinition,
  type RequestDraft,
  type SavedExampleRequest,
  type SavedExampleResponse,
} from './contract/generated';

export function blankDraft(): RequestDraft {
  return {
    id: null,
    name: undefined,
    method: 'GET',
    url: '',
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
  };
}

export function draftFromDefinition(definition: RequestDefinition): RequestDraft {
  return {
    id: definition.id,
    name: definition.name ?? undefined,
    method: definition.method,
    url: definition.url,
    query: definition.query.map((row) => ({ ...row })),
    headers: definition.headers.map((row) => ({ ...row })),
    bodyKind: definition.bodyKind,
    body: definition.body,
    formFields: definition.formFields.map((row) => ({ ...row })),
    preRequestScript: definition.preRequestScript,
    postResponseScript: definition.postResponseScript,
    timeoutMs: definition.timeoutMs,
    baseRevision: definition.revision,
    authRef: definition.authRef,
  };
}

export type ExecutionPhase =
  | 'starting'
  | 'running'
  | 'cancelling'
  | 'completed'
  | 'failed'
  | 'cancelled';

/**
 * Handshake state for one local execution context.
 *
 * Frozen rules:
 * 1. One active execution context at a time. `handleExecute` only starts a new context when
 *    the previous one is terminal AND its execute handshake has settled (Promise resolved or
 *    rejected). A terminal event that arrives before `request_execute` resolves keeps the
 *    context terminal but still blocks new sends until the handshake settles.
 * 2. Every event belongs to the context whose `runId` owns the Channel callback AND must match
 *    the executionId bound to the context. The first event (or the execute response, whichever
 *    arrives first) binds the executionId; later events with another executionId are stale and
 *    ignored. Events after a terminal phase are ignored.
 * 3. `cancelRequested` records user intent and never changes `phase`. `phase` becomes
 *    `cancelling` only when `request_cancel` really returns `requested`/`alreadyRequested`;
 *    `alreadyFinished` leaves the phase to the terminal event; only a terminal event ends the
 *    execution. Repeated cancel clicks are ignored while intent/in-flight is already recorded.
 */
export type HandshakeState = 'pending' | 'settled';

export interface ExecutionState {
  runId: number;
  executionId: string | null;
  phase: ExecutionPhase;
  handshake: HandshakeState;
  cancelRequested: boolean;
  cancelInFlight: boolean;
  cancelOutcome: CancelOutcome | null;
  httpStatus: number | null;
  headers: { key: string; value: string; enabled: boolean }[];
  preview: string;
  previewTruncated: boolean;
  previewInvalidUtf8: boolean;
  receivedBytes: string;
  durationMs: string | null;
  bodySizeBytes: string | null;
  error: ApiError | null;
  lastSequence: string | null;
  lastEventType: string | null;
  eventCount: number;
}

export function newExecutionState(runId: number): ExecutionState {
  return {
    runId,
    executionId: null,
    phase: 'starting',
    handshake: 'pending',
    cancelRequested: false,
    cancelInFlight: false,
    cancelOutcome: null,
    httpStatus: null,
    headers: [],
    preview: '',
    previewTruncated: false,
    previewInvalidUtf8: false,
    receivedBytes: '0',
    durationMs: null,
    bodySizeBytes: null,
    error: null,
    lastSequence: null,
    lastEventType: null,
    eventCount: 0,
  };
}

export function isTerminalPhase(phase: ExecutionPhase): boolean {
  return phase === 'completed' || phase === 'failed' || phase === 'cancelled';
}

export function isActiveExecution(state: ExecutionState | null): boolean {
  return state !== null && !isTerminalPhase(state.phase);
}

/** New Send is accepted only when no context exists or the previous context is fully done. */
export function canAcceptNewExecution(state: ExecutionState | null): boolean {
  return state === null || (isTerminalPhase(state.phase) && state.handshake === 'settled');
}

export function applyExecutionEvent(state: ExecutionState, event: ExecutionEvent): ExecutionState {
  if (isTerminalPhase(state.phase)) return state;
  if (state.executionId !== null && state.executionId !== event.executionId) return state;
  const sequence = BigInt(event.sequence);
  if (state.lastSequence !== null && sequence <= BigInt(state.lastSequence)) {
    return state;
  }
  const base: ExecutionState = {
    ...state,
    executionId: event.executionId,
    lastSequence: event.sequence,
    lastEventType: event.type,
    eventCount: state.eventCount + 1,
  };
  switch (event.type) {
    case 'started':
      return {
        ...base,
        phase: base.phase === 'starting' ? 'running' : base.phase,
      };
    case 'responseMetadata':
      return { ...base, httpStatus: event.statusCode, headers: event.headers };
    case 'progress':
      return { ...base, receivedBytes: event.receivedBytes };
    case 'preview': {
      const combined = base.preview + event.text;
      return {
        ...base,
        preview:
          combined.length > PREVIEW_LIMIT_BYTES ? combined.slice(0, PREVIEW_LIMIT_BYTES) : combined,
        previewTruncated: base.previewTruncated || event.truncated,
        previewInvalidUtf8: base.previewInvalidUtf8 || event.invalidUtf8,
      };
    }
    case 'completed':
      return {
        ...base,
        phase: 'completed',
        cancelInFlight: false,
        httpStatus: event.statusCode,
        durationMs: event.durationMs,
        bodySizeBytes: event.bodySizeBytes,
        previewTruncated: base.previewTruncated || event.previewTruncated,
        previewInvalidUtf8: base.previewInvalidUtf8 || event.previewInvalidUtf8,
      };
    case 'failed':
      return {
        ...base,
        phase: 'failed',
        cancelInFlight: false,
        error: event.error,
        durationMs: event.durationMs,
        bodySizeBytes: event.bodySizeBytes,
        httpStatus: event.httpStatus ?? base.httpStatus,
        previewTruncated: base.previewTruncated || event.previewTruncated,
        previewInvalidUtf8: base.previewInvalidUtf8 || event.previewInvalidUtf8,
      };
    case 'cancelled':
      return {
        ...base,
        phase: 'cancelled',
        cancelInFlight: false,
        durationMs: event.durationMs,
        bodySizeBytes: event.bodySizeBytes,
        httpStatus: event.httpStatus ?? base.httpStatus,
        previewTruncated: base.previewTruncated || event.previewTruncated,
        previewInvalidUtf8: base.previewInvalidUtf8 || event.previewInvalidUtf8,
      };
  }
}

/** Handles `request_execute` resolving; never clears a terminal state reached by events. */
export function applyExecuteResponse(state: ExecutionState, executionId: string): ExecutionState {
  if (state.handshake === 'settled') return state;
  if (state.executionId !== null && state.executionId !== executionId) {
    return { ...state, handshake: 'settled' };
  }
  const next: ExecutionState = {
    ...state,
    executionId: state.executionId ?? executionId,
    handshake: 'settled',
  };
  if (next.phase === 'starting') {
    next.phase = 'running';
  }
  return next;
}

/** Handles `request_execute` rejecting; a pre-event rejection is cleared by the caller. */
export function applyExecuteRejection(state: ExecutionState, error: ApiError): ExecutionState {
  if (state.handshake === 'settled') return state;
  if (isTerminalPhase(state.phase)) {
    return { ...state, handshake: 'settled' };
  }
  return {
    ...state,
    handshake: 'settled',
    phase: 'failed',
    cancelInFlight: false,
    error,
  };
}

/** Records the user's cancel intent without changing the phase. */
export function applyCancelIntent(state: ExecutionState): ExecutionState {
  if (isTerminalPhase(state.phase) || state.cancelRequested) return state;
  return { ...state, cancelRequested: true };
}

/** Marks the cancel IPC as in flight once an executionId is known. */
export function beginCancelRequest(state: ExecutionState): ExecutionState {
  if (isTerminalPhase(state.phase) || state.cancelInFlight || state.executionId === null) {
    return state;
  }
  if (state.cancelOutcome !== null) return state;
  return { ...state, cancelRequested: true, cancelInFlight: true };
}

/** Applies a real `request_cancel` result; only requested/alreadyRequested move to cancelling. */
export function applyCancelResult(
  state: ExecutionState,
  executionId: string,
  outcome: CancelOutcome,
): ExecutionState {
  if (state.executionId !== executionId) return state;
  if (isTerminalPhase(state.phase)) {
    return { ...state, cancelInFlight: false, cancelOutcome: outcome };
  }
  const next: ExecutionState = { ...state, cancelInFlight: false, cancelOutcome: outcome };
  if (
    (outcome === 'requested' || outcome === 'alreadyRequested') &&
    (next.phase === 'running' || next.phase === 'starting')
  ) {
    next.phase = 'cancelling';
  }
  return next;
}

/** Cancel IPC failed: keep the real phase, allow the user to request cancellation again. */
export function applyCancelError(state: ExecutionState, executionId: string): ExecutionState {
  if (state.executionId !== executionId) return state;
  return { ...state, cancelInFlight: false, cancelRequested: false };
}

export function toApiError(error: unknown): ApiError {
  if (typeof error === 'object' && error !== null && 'code' in error && 'message' in error) {
    const candidate = error as Partial<ApiError>;
    return {
      code: typeof candidate.code === 'string' ? candidate.code : 'IPC_ERROR',
      message: typeof candidate.message === 'string' ? candidate.message : 'IPC error',
      retryable: Boolean(candidate.retryable),
      fieldErrors: Array.isArray(candidate.fieldErrors) ? candidate.fieldErrors : [],
      details: candidate.details ?? null,
    };
  }
  return {
    code: 'IPC_ERROR',
    message: typeof error === 'string' ? error : 'IPC error',
    retryable: true,
    fieldErrors: [],
    details: null,
  };
}

export function decodeBase64Text(base64: string): string {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return new TextDecoder('utf-8').decode(bytes);
}

export function savedExampleRequestFromDraft(draft: RequestDraft): SavedExampleRequest {
  return {
    method: draft.method,
    url: draft.url,
    query: draft.query.map((row) => ({ ...row })),
    headers: draft.headers.map((row) => ({ ...row })),
    bodyKind: draft.bodyKind,
    body: draft.body,
    formFields: draft.formFields.map((row) => ({ ...row })),
    preRequestScript: draft.preRequestScript,
    postResponseScript: draft.postResponseScript,
    timeoutMs: draft.timeoutMs,
    authRef: draft.authRef,
  };
}

export function exampleResponseFromExecution(execution: ExecutionState): SavedExampleResponse {
  return {
    status: execution.httpStatus ?? 0,
    headers: execution.headers.map((header) => ({ key: header.key, value: header.value })),
    body: execution.preview,
    bodyTruncated: execution.previewTruncated,
    bodyInvalidUtf8: execution.previewInvalidUtf8,
    bodyBytes: execution.bodySizeBytes ?? execution.receivedBytes ?? '0',
    durationMs: execution.durationMs,
  };
}

/** Builds the editable draft for a loaded example while keeping request identity and base revision. */
export function draftFromExample(
  snapshot: SavedExampleRequest,
  base: RequestDraft,
  requestId: string,
): RequestDraft {
  return {
    id: requestId,
    name: base.name,
    method: snapshot.method,
    url: snapshot.url,
    query: snapshot.query.map((row) => ({ ...row })),
    headers: snapshot.headers.map((row) => ({ ...row })),
    bodyKind: snapshot.bodyKind,
    body: snapshot.body,
    formFields: snapshot.formFields.map((row) => ({ ...row })),
    preRequestScript: snapshot.preRequestScript,
    postResponseScript: snapshot.postResponseScript,
    timeoutMs: snapshot.timeoutMs,
    baseRevision: base.baseRevision,
    authRef: snapshot.authRef,
  };
}

/** Truncates the base name (by UTF-8 bytes) so `name + suffix` fits the 128-byte limit. */
export function exampleCopyName(name: string, suffix: string): string {
  const encoder = new TextEncoder();
  let base = name;
  while (base.length > 0 && encoder.encode(`${base}${suffix}`).length > 128) {
    base = base.slice(0, -1);
  }
  base = base.trim();
  return base.length > 0 ? `${base}${suffix}` : suffix.trim().slice(0, 128);
}

export function normalizeTimeoutInput(raw: string): string {
  const digits = raw.replace(/\D/g, '').replace(/^0+(?=\d)/, '');
  if (digits.length === 0) return '0';
  return digits.slice(0, 9);
}
