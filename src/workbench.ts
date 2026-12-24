import {
  type ApiError,
  type CancelOutcome,
  type ExecutionEvent,
  type KeyValue,
  MAX_MULTIPART_KEY_BYTES,
  MAX_PATH_PARAM_VALUE_BYTES,
  MAX_PATH_PARAMS,
  type MultipartField,
  type MultipartFieldKind,
  PREVIEW_LIMIT_BYTES,
  type RequestDefinition,
  type RequestDraft,
  type RequestExecuteParams,
  type RequestNetwork,
  type RequestPlacement,
  type SavedExampleRequest,
  type SavedExampleResponse,
} from './contract/generated';

export function cloneRequestNetwork(network: RequestNetwork): RequestNetwork {
  const clone: RequestNetwork = {};
  if (network.followRedirects !== undefined) clone.followRedirects = network.followRedirects;
  if (network.maxRedirects !== undefined) clone.maxRedirects = network.maxRedirects;
  if (network.preserveMethodOnRedirect !== undefined) {
    clone.preserveMethodOnRedirect = network.preserveMethodOnRedirect;
  }
  if (network.preserveAuthorizationOnCrossHost !== undefined) {
    clone.preserveAuthorizationOnCrossHost = network.preserveAuthorizationOnCrossHost;
  }
  if (network.removeRefererOnRedirect !== undefined) {
    clone.removeRefererOnRedirect = network.removeRefererOnRedirect;
  }
  if (network.retryMaxAttempts !== undefined) {
    clone.retryMaxAttempts = network.retryMaxAttempts;
  }
  if (network.retryAllowNonIdempotent !== undefined) {
    clone.retryAllowNonIdempotent = network.retryAllowNonIdempotent;
  }
  if (network.tlsInsecureSkipVerify !== undefined) {
    clone.tlsInsecureSkipVerify = network.tlsInsecureSkipVerify;
  }
  if (network.cookieJarDisabled !== undefined) {
    clone.cookieJarDisabled = network.cookieJarDisabled;
  }
  if (network.proxyMode !== undefined) clone.proxyMode = network.proxyMode;
  return clone;
}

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
    authMode: 'inherit',
    pathParams: [],
    multipartFields: [],
    bodyFileName: null,
    graphqlVariables: '',
    graphqlOperationName: null,
    variables: [],
  };
}

/** Builds execute params: only unsaved drafts carry placement context; saved requests use their
 * persisted tree location. Callers snapshot the inputs before awaiting the command. */
export function buildRequestExecuteParams(
  draft: RequestDraft,
  placement: Pick<RequestPlacement, 'collectionId' | 'parentFolderId'> | null,
  activeCollectionId: string | null,
  temporaryVariables: KeyValue[],
): RequestExecuteParams {
  const params: RequestExecuteParams = { draft };
  if (draft.id === null) {
    const targetCollectionId = placement?.collectionId ?? activeCollectionId;
    if (targetCollectionId !== null) params.collectionId = targetCollectionId;
    params.parentFolderId = placement?.parentFolderId ?? null;
  }
  if (temporaryVariables.length > 0) params.temporaryVariables = temporaryVariables;
  return params;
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
    ...(definition.authMode !== undefined ? { authMode: definition.authMode } : {}),
    pathParams: (definition.pathParams ?? []).map((row) => ({ ...row })),
    multipartFields: (definition.multipartFields ?? []).map((field) => ({ ...field })),
    bodyFileName: definition.bodyFileName ?? null,
    graphqlVariables: definition.graphqlVariables ?? '',
    graphqlOperationName: definition.graphqlOperationName ?? null,
    variables: (definition.variables ?? []).map((row) => ({ ...row })),
    ...(definition.network !== undefined
      ? { network: cloneRequestNetwork(definition.network) }
      : {}),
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
    ...(draft.authMode !== undefined ? { authMode: draft.authMode } : {}),
    pathParams: (draft.pathParams ?? []).map((row) => ({ ...row })),
    multipartFields: (draft.multipartFields ?? []).map((field) => ({ ...field })),
    bodyFileName: draft.bodyFileName ?? null,
    graphqlVariables: draft.graphqlVariables ?? '',
    graphqlOperationName: draft.graphqlOperationName ?? null,
    variables: (draft.variables ?? []).map((row) => ({ ...row })),
    ...(draft.network !== undefined ? { network: cloneRequestNetwork(draft.network) } : {}),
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
    pathParams: (snapshot.pathParams ?? []).map((row) => ({ ...row })),
    multipartFields: (snapshot.multipartFields ?? []).map((field) => ({ ...field })),
    bodyFileName: snapshot.bodyFileName ?? null,
    graphqlVariables: snapshot.graphqlVariables ?? '',
    graphqlOperationName: snapshot.graphqlOperationName ?? null,
    variables: (snapshot.variables ?? []).map((row) => ({ ...row })),
    baseRevision: base.baseRevision,
    authRef: snapshot.authRef,
    ...(snapshot.authMode !== undefined ? { authMode: snapshot.authMode } : {}),
    ...(snapshot.network !== undefined ? { network: cloneRequestNetwork(snapshot.network) } : {}),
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

export const MAX_PATH_PARAM_COUNT = MAX_PATH_PARAMS;
export const MAX_PATH_PARAM_VALUE_LENGTH = MAX_PATH_PARAM_VALUE_BYTES;
export const MAX_MULTIPART_KEY_LENGTH = MAX_MULTIPART_KEY_BYTES;
export const MAX_RESPONSE_DOWNLOAD_BYTES = 64 * 1024 * 1024;

function isPathParamKey(name: string): boolean {
  return /^[A-Za-z_][A-Za-z0-9_]*$/.test(name);
}

/** Detects unique `:name` and `{name}` placeholders in the URL path only. */
export function detectPathPlaceholders(rawUrl: string): string[] {
  const beforeSuffix = rawUrl.split(/[?#]/, 1)[0] ?? '';
  const schemeIndex = beforeSuffix.indexOf('://');
  if (schemeIndex < 0) return [];
  const afterScheme = beforeSuffix.slice(schemeIndex + 3);
  const pathIndex = afterScheme.indexOf('/');
  if (pathIndex < 0) return [];
  const path = afterScheme.slice(pathIndex);
  const output: string[] = [];
  let index = 0;
  while (index < path.length) {
    const char = path[index];
    if (char === '{') {
      if (path[index + 1] === '{') {
        const end = path.indexOf('}}', index + 2);
        index = end >= 0 ? end + 2 : index + 2;
        continue;
      }
      const end = path.indexOf('}', index + 1);
      if (end > index) {
        const name = path.slice(index + 1, end);
        if (isPathParamKey(name) && !output.includes(name)) output.push(name);
        index = end + 1;
        continue;
      }
      index += 1;
      continue;
    }
    if (char === ':' && (index === 0 || path[index - 1] === '/')) {
      let end = index + 1;
      while (end < path.length && /[A-Za-z0-9_]/.test(path[end])) end += 1;
      const name = path.slice(index + 1, end);
      if (isPathParamKey(name)) {
        if (!output.includes(name)) output.push(name);
        index = end;
        continue;
      }
    }
    index += 1;
  }
  return output;
}

export function resolvePathPlaceholders(
  rawUrl: string,
  pathParams: KeyValue[],
): { detected: string[]; missing: string[] } {
  const detected = detectPathPlaceholders(rawUrl);
  return {
    detected,
    missing: detected.filter((name) => !pathParams.some((row) => row.key === name && row.enabled)),
  };
}

export function withTemporaryVariables<T extends object>(
  temporaryVariables: KeyValue[],
  params: T,
): T & { temporaryVariables?: KeyValue[] } {
  return temporaryVariables.length > 0 ? { ...params, temporaryVariables } : params;
}

export function encodePathSegment(value: string): string {
  const bytes = new TextEncoder().encode(value);
  let output = '';
  for (const byte of bytes) {
    if (
      (byte >= 0x30 && byte <= 0x39) ||
      (byte >= 0x41 && byte <= 0x5a) ||
      (byte >= 0x61 && byte <= 0x7a) ||
      byte === 0x2d ||
      byte === 0x2e ||
      byte === 0x5f ||
      byte === 0x7e
    ) {
      output += String.fromCharCode(byte);
    } else {
      output += `%${byte.toString(16).toUpperCase().padStart(2, '0')}`;
    }
  }
  return output;
}

export function serializeBulkHeaders(headers: KeyValue[]): string {
  return headers
    .map((header) => `${header.enabled ? '' : '// '}${header.key}: ${header.value}`)
    .join('\n');
}

export type BulkHeaderIssueKind = 'missingColon' | 'emptyKey' | 'controlChars' | 'tooManyRows';

export interface BulkHeaderIssue {
  line: number;
  kind: BulkHeaderIssueKind;
}

function hasControlChars(value: string): boolean {
  for (let index = 0; index < value.length; index += 1) {
    const code = value.charCodeAt(index);
    if (code <= 0x1f || code === 0x7f) return true;
  }
  return false;
}

export function parseBulkHeaders(text: string): {
  headers: KeyValue[];
  errors: BulkHeaderIssue[];
} {
  const headers: KeyValue[] = [];
  const errors: BulkHeaderIssue[] = [];
  const lines = text.split(/\r?\n/);
  for (let index = 0; index < lines.length; index += 1) {
    const rawLine = lines[index];
    const trimmed = rawLine.trim();
    if (trimmed === '') continue;
    const lineNumber = index + 1;
    if (hasControlChars(rawLine)) {
      errors.push({ line: lineNumber, kind: 'controlChars' });
      continue;
    }
    let disabled = false;
    let content = trimmed;
    if (content.startsWith('//')) {
      disabled = true;
      content = content.slice(2).trimStart();
    }
    const colonIndex = content.indexOf(':');
    if (colonIndex < 0) {
      errors.push({ line: lineNumber, kind: 'missingColon' });
      continue;
    }
    const key = content.slice(0, colonIndex).trim();
    const value = content.slice(colonIndex + 1).trim();
    if (key === '') {
      errors.push({ line: lineNumber, kind: 'emptyKey' });
      continue;
    }
    if (headers.length >= 256) {
      errors.push({ line: lineNumber, kind: 'tooManyRows' });
      continue;
    }
    if (key.indexOf('\u0000') >= 0 || value.indexOf('\u0000') >= 0) {
      errors.push({ line: lineNumber, kind: 'controlChars' });
      continue;
    }
    headers.push({ key, value, enabled: !disabled });
  }
  return { headers, errors };
}

export function arrayBufferToBase64(buffer: ArrayBuffer): string {
  const bytes = new Uint8Array(buffer);
  let binary = '';
  const chunkSize = 0x8000;
  for (let offset = 0; offset < bytes.length; offset += chunkSize) {
    const chunk = bytes.subarray(offset, offset + chunkSize);
    let part = '';
    for (let index = 0; index < chunk.length; index += 1) {
      part += String.fromCharCode(chunk[index]);
    }
    binary += part;
  }
  return btoa(binary);
}

export function readFileAsBase64(file: File): Promise<string> {
  if (typeof file.arrayBuffer === 'function') {
    return file.arrayBuffer().then(arrayBufferToBase64);
  }
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      if (reader.result instanceof ArrayBuffer) {
        resolve(arrayBufferToBase64(reader.result));
      } else {
        reject(new Error('Unable to read file'));
      }
    };
    reader.onerror = () => reject(reader.error ?? new Error('Unable to read file'));
    reader.readAsArrayBuffer(file);
  });
}

export function readFileAsText(file: File): Promise<string> {
  if (typeof file.text === 'function') {
    return file.text();
  }
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        resolve(reader.result);
      } else {
        reject(new Error('Unable to read file'));
      }
    };
    reader.onerror = () => reject(reader.error ?? new Error('Unable to read file'));
    reader.readAsText(file);
  });
}

export function base64DecodedByteLength(value: string): number {
  if (value === '') return 0;
  try {
    return atob(value).length;
  } catch {
    return 0;
  }
}

export function isValidMultipartKey(key: string): boolean {
  return (
    key.trim().length > 0 &&
    new TextEncoder().encode(key).length <= MAX_MULTIPART_KEY_LENGTH &&
    !hasControlChars(key)
  );
}

export function newMultipartField(kind: MultipartFieldKind = 'text'): MultipartField {
  return {
    key: '',
    kind,
    value: '',
    fileName: null,
    contentType: null,
    enabled: true,
  };
}

export function defaultResponseExampleName(draft: RequestDraft): string {
  const name = (draft.name ?? '').trim();
  const candidate = name.length > 0 ? name : `${draft.method} ${draft.url}`.trim();
  const safe = candidate.length > 0 ? candidate : 'Example';
  const encoder = new TextEncoder();
  let output = safe;
  while (output.length > 0 && encoder.encode(output).length > 128) {
    output = output.slice(0, -1);
  }
  return output.trim().length > 0 ? output.trim() : 'Example';
}

export function normalizeTimeoutInput(raw: string): string {
  const digits = raw.replace(/\D/g, '').replace(/^0+(?=\d)/, '');
  if (digits.length === 0) return '0';
  return digits.slice(0, 9);
}
