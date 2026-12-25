import type {
  AuthMode,
  EndpointAuthEnvelopeDto,
  EndpointDto,
  EndpointDraftDto,
  EndpointHttpExtensionDto,
  EndpointOperationDto,
  EndpointScriptsDto,
  KeyValue,
  MultipartField,
  RequestDraft,
  RequestNetwork,
} from '../../contract/generated';

function cloneRows(rows: KeyValue[]): KeyValue[] {
  return rows.map((row) => ({ ...row }));
}

function cloneMultipart(fields: MultipartField[]): MultipartField[] {
  return fields.map((field) => ({ ...field }));
}

function cloneNetwork(network: RequestNetwork | undefined): RequestNetwork | undefined {
  return network === undefined ? undefined : { ...network };
}

/** Deep clone for endpoint drafts; all fields are JSON-compatible DTO values. */
export function cloneEndpoint(endpoint: EndpointDto): EndpointDto {
  return {
    id: endpoint.id,
    revision: endpoint.revision,
    name: endpoint.name,
    protocol: endpoint.protocol,
    path: endpoint.path,
    params: cloneRows(endpoint.params),
    ...(endpoint.description !== undefined ? { description: endpoint.description } : {}),
    tags: [...endpoint.tags],
    metadata: {
      ...endpoint.metadata,
      ...(endpoint.metadata.source !== undefined
        ? { source: { ...endpoint.metadata.source } }
        : {}),
    },
    operation: {
      protocol: endpoint.operation.protocol,
      ...(endpoint.operation.auth !== undefined
        ? {
            auth: {
              ...(endpoint.operation.auth.mode !== undefined
                ? { mode: endpoint.operation.auth.mode }
                : {}),
              ...(endpoint.operation.auth.ref !== undefined
                ? { ref: endpoint.operation.auth.ref }
                : {}),
            },
          }
        : {}),
      variables: cloneRows(endpoint.operation.variables),
      scripts: { ...endpoint.operation.scripts },
      execution: {
        timeoutMs: endpoint.operation.execution.timeoutMs,
        ...(endpoint.operation.execution.network !== undefined
          ? { network: { ...endpoint.operation.execution.network } }
          : {}),
      },
      extension: {
        ...endpoint.operation.extension,
        query: cloneRows(endpoint.operation.extension.query),
        headers: cloneRows(endpoint.operation.extension.headers),
        formFields: cloneRows(endpoint.operation.extension.formFields),
        pathParams: cloneRows(endpoint.operation.extension.pathParams),
        multipartFields: cloneMultipart(endpoint.operation.extension.multipartFields),
      },
    },
  };
}

/** Builds the temporary RequestDraft used by shared request-editor controls (auth/network). */
export function endpointToRequestDraft(endpoint: EndpointDto): RequestDraft {
  const operation = endpoint.operation;
  const extension = operation.extension;
  return {
    id: null,
    name: endpoint.name,
    method: extension.method,
    url: extension.url,
    query: cloneRows(extension.query),
    headers: cloneRows(extension.headers),
    bodyKind: extension.bodyKind,
    body: extension.body,
    formFields: cloneRows(extension.formFields),
    preRequestScript: operation.scripts.preRequest ?? null,
    postResponseScript: operation.scripts.postResponse ?? null,
    timeoutMs: operation.execution.timeoutMs,
    baseRevision: endpoint.revision,
    authRef: operation.auth?.ref ?? null,
    authMode: operation.auth?.mode ?? 'inherit',
    pathParams: cloneRows(extension.pathParams),
    multipartFields: cloneMultipart(extension.multipartFields),
    bodyFileName: extension.bodyFileName ?? null,
    graphqlVariables: extension.graphqlVariables,
    graphqlOperationName: extension.graphqlOperationName ?? null,
    variables: cloneRows(operation.variables),
    ...(operation.execution.network !== undefined
      ? { network: cloneNetwork(operation.execution.network) }
      : {}),
  };
}

export function authEnvelopeFromDraft(
  draft: RequestDraft,
  current: EndpointAuthEnvelopeDto | undefined,
): EndpointAuthEnvelopeDto | undefined {
  const mode: AuthMode = draft.authMode ?? 'inherit';
  if (mode === 'config') {
    return {
      mode: 'config',
      ...(draft.authRef !== null && draft.authRef !== undefined ? { ref: draft.authRef } : {}),
    };
  }
  if (mode === 'inherit') {
    if (current === undefined && draft.authRef === null) return undefined;
    return { mode: 'inherit' };
  }
  return { mode: 'none' };
}

function scriptsFromDraft(draft: RequestDraft): EndpointScriptsDto {
  const scripts: EndpointScriptsDto = {};
  if (draft.preRequestScript !== null && draft.preRequestScript !== '') {
    scripts.preRequest = draft.preRequestScript;
  }
  if (draft.postResponseScript !== null && draft.postResponseScript !== '') {
    scripts.postResponse = draft.postResponseScript;
  }
  return scripts;
}

/** Writes the temporary RequestDraft back onto endpoint.operation, preserving endpoint metadata. */
export function writeRequestDraftToEndpoint(
  endpoint: EndpointDto,
  draft: RequestDraft,
): EndpointDto {
  const extension: EndpointHttpExtensionDto = {
    method: draft.method,
    url: draft.url,
    query: cloneRows(draft.query),
    headers: cloneRows(draft.headers),
    bodyKind: draft.bodyKind,
    body: draft.body,
    formFields: cloneRows(draft.formFields),
    pathParams: cloneRows(draft.pathParams),
    multipartFields: cloneMultipart(draft.multipartFields),
    ...(draft.bodyFileName !== null ? { bodyFileName: draft.bodyFileName } : {}),
    graphqlVariables: draft.graphqlVariables,
    ...(draft.graphqlOperationName !== null
      ? { graphqlOperationName: draft.graphqlOperationName }
      : {}),
  };
  const operation: EndpointOperationDto = {
    protocol: endpoint.operation.protocol,
    ...(authEnvelopeFromDraft(draft, endpoint.operation.auth) !== undefined
      ? { auth: authEnvelopeFromDraft(draft, endpoint.operation.auth) }
      : {}),
    variables: cloneRows(draft.variables),
    scripts: scriptsFromDraft(draft),
    execution: {
      timeoutMs: draft.timeoutMs.trim() === '' ? '30000' : draft.timeoutMs,
      ...(draft.network !== undefined ? { network: cloneNetwork(draft.network) } : {}),
    },
    extension,
  };
  return { ...endpoint, operation };
}

function sortValue(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(sortValue);
  if (value !== null && typeof value === 'object') {
    const record = value as Record<string, unknown>;
    const output: Record<string, unknown> = {};
    for (const key of Object.keys(record).sort()) {
      const entry = record[key];
      if (entry !== undefined) output[key] = sortValue(entry);
    }
    return output;
  }
  return value;
}

function normalizeNetwork(network: RequestNetwork | undefined): unknown {
  if (network === undefined) return null;
  const entries = Object.entries(network).filter(([, value]) => value !== undefined);
  if (entries.length === 0) return null;
  return Object.fromEntries(entries);
}

function normalizeEndpoint(endpoint: EndpointDto): unknown {
  const operation = endpoint.operation;
  const extension = operation.extension;
  return {
    name: endpoint.name,
    protocol: endpoint.protocol,
    path: endpoint.path,
    params: endpoint.params,
    description: endpoint.description ?? null,
    tags: endpoint.tags,
    metadata: {
      source: endpoint.metadata.source ?? null,
      operationKey: endpoint.metadata.operationKey ?? null,
      createdAt: endpoint.metadata.createdAt ?? null,
      updatedAt: endpoint.metadata.updatedAt ?? null,
      updatedBy: endpoint.metadata.updatedBy ?? null,
    },
    operation: {
      protocol: operation.protocol,
      auth:
        operation.auth === undefined
          ? null
          : { mode: operation.auth.mode ?? null, ref: operation.auth.ref ?? null },
      variables: operation.variables,
      scripts: {
        preRequest: operation.scripts.preRequest ?? null,
        postResponse: operation.scripts.postResponse ?? null,
      },
      execution: {
        timeoutMs: operation.execution.timeoutMs,
        network: normalizeNetwork(operation.execution.network),
      },
      extension: {
        method: extension.method,
        url: extension.url,
        query: extension.query,
        headers: extension.headers,
        bodyKind: extension.bodyKind,
        body: extension.body,
        formFields: extension.formFields,
        pathParams: extension.pathParams,
        multipartFields: extension.multipartFields,
        bodyFileName: extension.bodyFileName ?? null,
        graphqlVariables: extension.graphqlVariables,
        graphqlOperationName: extension.graphqlOperationName ?? null,
      },
    },
  };
}

/** Stable fingerprint of editable endpoint fields (ignores id/revision). */
export function endpointFingerprint(endpoint: EndpointDto): string {
  return JSON.stringify(sortValue(normalizeEndpoint(endpoint)));
}

export function endpointsEqual(left: EndpointDto, right: EndpointDto): boolean {
  return endpointFingerprint(left) === endpointFingerprint(right);
}

export function newEndpointDraft(name: string, method: string): EndpointDraftDto {
  return {
    name: name.trim(),
    protocol: 'http',
    path: '/',
    params: [],
    tags: [],
    metadata: {},
    operation: {
      protocol: 'http',
      auth: { mode: 'inherit' },
      variables: [],
      scripts: {},
      execution: { timeoutMs: '30000' },
      extension: {
        method: method.toUpperCase(),
        url: 'http://localhost/',
        query: [],
        headers: [],
        bodyKind: 'none',
        body: '',
        formFields: [],
        pathParams: [],
        multipartFields: [],
        graphqlVariables: '',
      },
    },
  };
}

export function endpointToDraftDto(endpoint: EndpointDto, name?: string): EndpointDraftDto {
  return {
    name: name ?? endpoint.name,
    protocol: endpoint.protocol,
    path: endpoint.path,
    params: cloneRows(endpoint.params),
    ...(endpoint.description !== undefined ? { description: endpoint.description } : {}),
    tags: [...endpoint.tags],
    metadata: {
      ...endpoint.metadata,
      ...(endpoint.metadata.source !== undefined
        ? { source: { ...endpoint.metadata.source } }
        : {}),
    },
    operation: cloneEndpoint(endpoint).operation,
  };
}

export function endpointSummaryFromDto(endpoint: EndpointDto): {
  name: string;
  method: string;
  path: string;
} {
  return {
    name: endpoint.name,
    method: endpoint.operation.extension.method.toUpperCase(),
    path: endpoint.path,
  };
}
