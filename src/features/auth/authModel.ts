import type {
  AuthConfig,
  AuthCreateParams,
  AuthMode,
  AuthType,
  AuthUpdateParams,
  CollectionNode,
  CollectionSummary,
  JwtBearerConfig,
  OAuth2Config,
  OAuth2GrantType,
  RequestDraft,
  TokenEndpointAuthMethod,
  WorkspaceOpenResponse,
} from '../../contract/generated';
import type { MessageKey } from '../../i18n';

export interface OAuth2FormValues {
  grantType: OAuth2GrantType;
  authorizationUrl: string;
  tokenUrl: string;
  clientId: string;
  scopes: string;
  redirectUri: string;
  tokenEndpointAuthMethod: TokenEndpointAuthMethod;
  audience: string;
  extraParams: string;
}

export interface JwtFormValues {
  keyId: string;
  issuer: string;
  subject: string;
  audience: string;
  ttlSeconds: string;
  claims: string;
}

export interface AuthEditorValues {
  name: string;
  type: AuthType;
  username: string;
  apiKeyName: string;
  apiKeyLocation: 'header' | 'query';
  oauth2: OAuth2FormValues;
  jwtBearer: JwtFormValues;
}

export function emptyOAuth2Form(): OAuth2FormValues {
  return {
    grantType: 'authorizationCode',
    authorizationUrl: '',
    tokenUrl: '',
    clientId: '',
    scopes: '',
    redirectUri: '',
    tokenEndpointAuthMethod: 'clientSecretBasic',
    audience: '',
    extraParams: '',
  };
}

export function emptyJwtForm(): JwtFormValues {
  return {
    keyId: '',
    issuer: '',
    subject: '',
    audience: '',
    ttlSeconds: '300',
    claims: '',
  };
}

export function oauth2FormFromConfig(config?: OAuth2Config | null): OAuth2FormValues {
  if (!config) return emptyOAuth2Form();
  return {
    grantType: config.grantType,
    authorizationUrl: config.authorizationUrl ?? '',
    tokenUrl: config.tokenUrl,
    clientId: config.clientId,
    scopes: config.scopes.join(' '),
    redirectUri: config.redirectUri ?? '',
    tokenEndpointAuthMethod: config.tokenEndpointAuthMethod,
    audience: config.audience ?? '',
    extraParams:
      Object.keys(config.extraParams).length > 0 ? JSON.stringify(config.extraParams) : '',
  };
}

export function jwtFormFromConfig(config?: JwtBearerConfig | null): JwtFormValues {
  if (!config) return emptyJwtForm();
  return {
    keyId: config.keyId ?? '',
    issuer: config.issuer ?? '',
    subject: config.subject ?? '',
    audience: config.audience ?? '',
    ttlSeconds: String(config.ttlSeconds),
    claims: Object.keys(config.claims).length > 0 ? JSON.stringify(config.claims) : '',
  };
}

export function editorValuesFromAuth(auth: AuthConfig): AuthEditorValues {
  return {
    name: auth.name,
    type: auth.type,
    username: auth.username ?? '',
    apiKeyName: auth.apiKeyName ?? '',
    apiKeyLocation: auth.apiKeyLocation ?? 'header',
    oauth2: oauth2FormFromConfig(auth.oauth2),
    jwtBearer: jwtFormFromConfig(auth.jwtBearer),
  };
}

export function emptyEditorValues(): AuthEditorValues {
  return {
    name: '',
    type: 'bearer',
    username: '',
    apiKeyName: '',
    apiKeyLocation: 'header',
    oauth2: emptyOAuth2Form(),
    jwtBearer: emptyJwtForm(),
  };
}

export function parseScopes(raw: string): string[] {
  return raw
    .split(/[\s,]+/)
    .map((item) => item.trim())
    .filter((item) => item.length > 0);
}

export type ParseResult<T> = { ok: true; value: T } | { ok: false; errorKey: MessageKey };

export function parseStringMapJson(raw: string): ParseResult<Record<string, string>> {
  const trimmed = raw.trim();
  if (trimmed === '') return { ok: true, value: {} };
  try {
    const parsed: unknown = JSON.parse(trimmed);
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
      return { ok: false, errorKey: 'authOAuth2ExtraParamsInvalid' };
    }
    const result: Record<string, string> = {};
    for (const [key, value] of Object.entries(parsed)) {
      if (typeof value !== 'string') return { ok: false, errorKey: 'authOAuth2ExtraParamsInvalid' };
      result[key] = value;
    }
    return { ok: true, value: result };
  } catch {
    return { ok: false, errorKey: 'authOAuth2ExtraParamsInvalid' };
  }
}

const RESERVED_JWT_CLAIMS = new Set(['iat', 'exp', 'nbf', 'iss', 'sub', 'aud']);

export function parseClaimsJson(raw: string): ParseResult<Record<string, unknown>> {
  const trimmed = raw.trim();
  if (trimmed === '') return { ok: true, value: {} };
  try {
    const parsed: unknown = JSON.parse(trimmed);
    if (typeof parsed !== 'object' || parsed === null || Array.isArray(parsed)) {
      return { ok: false, errorKey: 'authJwtClaimsInvalid' };
    }
    for (const key of Object.keys(parsed)) {
      if (RESERVED_JWT_CLAIMS.has(key)) return { ok: false, errorKey: 'authJwtClaimsReserved' };
    }
    return { ok: true, value: parsed as Record<string, unknown> };
  } catch {
    return { ok: false, errorKey: 'authJwtClaimsInvalid' };
  }
}

function nullIfEmpty(value: string): string | null {
  return value === '' ? null : value;
}

export function buildOAuth2Config(values: OAuth2FormValues): ParseResult<OAuth2Config> {
  const extra = parseStringMapJson(values.extraParams);
  if (!extra.ok) return extra;
  return {
    ok: true,
    value: {
      grantType: values.grantType,
      authorizationUrl: nullIfEmpty(values.authorizationUrl.trim()),
      tokenUrl: values.tokenUrl.trim(),
      clientId: values.clientId.trim(),
      scopes: parseScopes(values.scopes),
      redirectUri: nullIfEmpty(values.redirectUri.trim()),
      tokenEndpointAuthMethod: values.tokenEndpointAuthMethod,
      pkce: true,
      audience: nullIfEmpty(values.audience.trim()),
      extraParams: extra.value,
    },
  };
}

export function buildJwtConfig(values: JwtFormValues): ParseResult<JwtBearerConfig> {
  const ttl = Number(values.ttlSeconds);
  if (!Number.isInteger(ttl) || ttl < 1 || ttl > 86400) {
    return { ok: false, errorKey: 'authJwtTtlInvalid' };
  }
  const claims = parseClaimsJson(values.claims);
  if (!claims.ok) return claims;
  return {
    ok: true,
    value: {
      algorithm: 'HS256',
      keyId: nullIfEmpty(values.keyId.trim()),
      issuer: nullIfEmpty(values.issuer.trim()),
      subject: nullIfEmpty(values.subject.trim()),
      audience: nullIfEmpty(values.audience.trim()),
      ttlSeconds: ttl,
      claims: claims.value as JwtBearerConfig['claims'],
    },
  };
}

export interface BuiltAuthPayload {
  params: AuthCreateParams | AuthUpdateParams | null;
  errorKey?: MessageKey;
}

export function buildAuthCreateParams(values: AuthEditorValues): BuiltAuthPayload {
  const name = values.name.trim();
  const legacy = {
    name,
    type: values.type,
    username: values.type === 'basic' ? values.username : null,
    apiKeyName: values.type === 'apiKey' ? values.apiKeyName : null,
    apiKeyLocation: values.type === 'apiKey' ? values.apiKeyLocation : null,
  };
  if (values.type === 'oauth2') {
    const built = buildOAuth2Config(values.oauth2);
    if (!built.ok) return { params: null, errorKey: built.errorKey };
    return { params: { ...legacy, oauth2: built.value } as AuthCreateParams };
  }
  if (values.type === 'jwtBearer') {
    const built = buildJwtConfig(values.jwtBearer);
    if (!built.ok) return { params: null, errorKey: built.errorKey };
    return { params: { ...legacy, jwtBearer: built.value } as AuthCreateParams };
  }
  return { params: legacy as AuthCreateParams };
}

export function buildAuthUpdateParams(
  auth: AuthConfig,
  values: AuthEditorValues,
): BuiltAuthPayload {
  const name = values.name.trim();
  const legacy = {
    authId: auth.id,
    name,
    type: values.type,
    username: values.type === 'basic' ? values.username : null,
    apiKeyName: values.type === 'apiKey' ? values.apiKeyName : null,
    apiKeyLocation: values.type === 'apiKey' ? values.apiKeyLocation : null,
    baseRevision: auth.revision,
  };
  if (values.type === 'oauth2') {
    const built = buildOAuth2Config(values.oauth2);
    if (!built.ok) return { params: null, errorKey: built.errorKey };
    return { params: { ...legacy, oauth2: built.value } as AuthUpdateParams };
  }
  if (values.type === 'jwtBearer') {
    const built = buildJwtConfig(values.jwtBearer);
    if (!built.ok) return { params: null, errorKey: built.errorKey };
    return { params: { ...legacy, jwtBearer: built.value } as AuthUpdateParams };
  }
  return { params: legacy as AuthUpdateParams };
}

export function authTypeLabelKey(authType: AuthType): MessageKey {
  switch (authType) {
    case 'bearer':
      return 'authTypeBearer';
    case 'basic':
      return 'authTypeBasic';
    case 'apiKey':
      return 'authTypeApiKey';
    case 'oauth2':
      return 'authTypeOAuth2';
    case 'jwtBearer':
      return 'authTypeJwtBearer';
  }
}

// ---------------------------------------------------------------------------
// Effective authentication inheritance (mirrors backend resolution)
// ---------------------------------------------------------------------------

export type FolderNode = Extract<CollectionNode, { kind: 'folder' }>;

export function findFolderChainForRequest(
  nodes: CollectionNode[],
  requestId: string,
): FolderNode[] {
  const visit = (items: CollectionNode[], trail: FolderNode[]): FolderNode[] | null => {
    for (const node of items) {
      if (node.kind === 'request') {
        if (node.requestId === requestId) return trail;
      } else {
        const found = visit(node.children, [...trail, node]);
        if (found !== null) return found;
      }
    }
    return null;
  };
  const chain = visit(nodes, []);
  return chain === null ? [] : [...chain].reverse();
}

/** Folder chain (nearest-first) for a target folder id, including the target folder itself. */
export function findFolderChainForFolder(nodes: CollectionNode[], folderId: string): FolderNode[] {
  const visit = (items: CollectionNode[], trail: FolderNode[]): FolderNode[] | null => {
    for (const node of items) {
      if (node.kind !== 'folder') continue;
      const next = [...trail, node];
      if (node.id === folderId) return next;
      const found = visit(node.children, next);
      if (found !== null) return found;
    }
    return null;
  };
  const chain = visit(nodes, []);
  return chain === null ? [] : [...chain].reverse();
}

/** Placement context for an unsaved draft (new request inside a collection/folder). */
export interface PendingRequestPlacement {
  collectionId: string;
  parentFolderId: string | null;
}

export type AuthSource = 'request' | 'folder' | 'collection' | 'none';

export interface EffectiveAuthSummary {
  source: AuthSource;
  authId: string | null;
  authName: string | null;
  missing: boolean;
}

export function normalizedRequestAuthMode(
  draft: Pick<RequestDraft, 'authMode' | 'authRef'>,
): AuthMode {
  if (draft.authMode !== undefined) return draft.authMode;
  return draft.authRef !== null && draft.authRef !== '' ? 'config' : 'none';
}

export function resolveEffectiveAuth(
  draft: Pick<RequestDraft, 'id' | 'authMode' | 'authRef'>,
  pendingPlacement: PendingRequestPlacement | null,
  collection: CollectionSummary | null,
  authConfigs: AuthConfig[],
): EffectiveAuthSummary {
  const finish = (source: AuthSource, authId: string | null): EffectiveAuthSummary => {
    if (authId === null) return { source, authId: null, authName: null, missing: false };
    const config = authConfigs.find((item) => item.id === authId) ?? null;
    return {
      source,
      authId,
      authName: config?.name ?? null,
      missing: config === null,
    };
  };
  const mode = normalizedRequestAuthMode(draft);
  if (mode === 'config') return finish('request', draft.authRef ?? null);
  if (mode === 'none') return finish('none', null);
  let chain: FolderNode[] = [];
  if (collection !== null) {
    if (draft.id !== null) {
      chain = findFolderChainForRequest(collection.nodes, draft.id);
    } else if (
      pendingPlacement !== null &&
      pendingPlacement.collectionId === collection.id &&
      pendingPlacement.parentFolderId !== null
    ) {
      chain = findFolderChainForFolder(collection.nodes, pendingPlacement.parentFolderId);
    }
  }
  for (const folder of chain) {
    const folderMode: AuthMode = folder.authMode ?? 'inherit';
    if (folderMode === 'inherit') continue;
    if (folderMode === 'none') return finish('none', null);
    return finish('folder', folder.authRef ?? null);
  }
  const collectionMode: AuthMode = collection?.authMode ?? 'none';
  if (collectionMode === 'config') return finish('collection', collection?.authRef ?? null);
  return finish('none', null);
}

export function sourceLabelKey(source: AuthSource): MessageKey {
  switch (source) {
    case 'request':
      return 'authSourceRequest';
    case 'folder':
      return 'authSourceFolder';
    case 'collection':
      return 'authSourceCollection';
    case 'none':
      return 'authSourceNone';
  }
}

/** Collection that owns a saved request or receives an unsaved draft placement. */
export function findRequestCollection(
  workspace: WorkspaceOpenResponse | null,
  draftId: string | null,
  activeCollectionId: string | null,
  pendingPlacement: PendingRequestPlacement | null,
): CollectionSummary | null {
  if (workspace === null) return null;
  if (draftId !== null) {
    const owner = workspace.collections.find((collection) =>
      JSON.stringify(collection.nodes).includes(`"requestId":"${draftId}"`),
    );
    if (owner !== undefined) return owner;
  } else if (pendingPlacement !== null) {
    const pending = workspace.collections.find((item) => item.id === pendingPlacement.collectionId);
    if (pending !== undefined) return pending;
  }
  if (activeCollectionId !== null) {
    const active = workspace.collections.find((item) => item.id === activeCollectionId);
    if (active !== undefined) return active;
  }
  return workspace.collections[0] ?? null;
}

/** Header name injected by an effective auth config, or null when none is injected. */
export function injectedHeaderName(config: AuthConfig | null): string | null {
  if (config === null) return null;
  if (config.type === 'bearer' || config.type === 'basic') return 'Authorization';
  if (config.type === 'oauth2' || config.type === 'jwtBearer') return 'Authorization';
  if (config.type === 'apiKey' && config.apiKeyLocation === 'header') {
    return config.apiKeyName ?? null;
  }
  return null;
}

export interface RequestAuthView {
  summary: EffectiveAuthSummary;
  effectiveConfig: AuthConfig | null;
  hasHeaderConflict: boolean;
}

/** Single source for the request auth summary, missing-config state and Header conflict hint. */
export function resolveRequestAuthView(
  draft: RequestDraft,
  configs: AuthConfig[],
  workspace: WorkspaceOpenResponse | null,
  activeCollectionId: string | null,
  pendingPlacement: PendingRequestPlacement | null,
): RequestAuthView {
  const placement = draft.id === null ? pendingPlacement : null;
  const collection = findRequestCollection(workspace, draft.id, activeCollectionId, placement);
  const summary = resolveEffectiveAuth(draft, placement, collection, configs);
  const effectiveConfig =
    summary.authId !== null ? (configs.find((item) => item.id === summary.authId) ?? null) : null;
  const conflictHeader = injectedHeaderName(effectiveConfig);
  const hasHeaderConflict =
    conflictHeader !== null &&
    draft.headers.some(
      (header) => header.enabled && header.key.toLowerCase() === conflictHeader.toLowerCase(),
    );
  return { summary, effectiveConfig, hasHeaderConflict };
}

export function collectionAuthMode(collection: CollectionSummary): AuthMode {
  return collection.authMode ?? 'none';
}

export function folderAuthMode(folder: FolderNode | null): AuthMode {
  return folder?.authMode ?? 'inherit';
}
