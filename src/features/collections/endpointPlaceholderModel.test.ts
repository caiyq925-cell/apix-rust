import { describe, expect, it } from 'vitest';
import type {
  AuthConfig,
  EndpointAuthEnvelopeDto,
  EndpointDto,
  EffectiveEndpointDto,
  EffectiveEndpointAuthSource,
} from '../../contract/generated';
import { endpointAuthSummary } from './endpointPlaceholderModel';

const AUTH_ID = 'auth-0123456789abcdef0123456789abcdef';

function endpointDto(auth?: EndpointAuthEnvelopeDto): EndpointDto {
  return {
    id: 'ep-0123456789abcdef0123456789abcdef',
    revision: 'rev-0123456789abcdef0123456789abcdef',
    name: 'Get user',
    protocol: 'http',
    path: '/users/{id}',
    params: [],
    tags: [],
    metadata: {},
    operation: {
      protocol: 'http',
      auth,
      variables: [],
      scripts: {},
      execution: { timeoutMs: '30000' },
      extension: {
        method: 'GET',
        url: 'http://example.test/users/{id}',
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

function effectiveDto(
  source: EffectiveEndpointAuthSource,
  authId: string | null,
): EffectiveEndpointDto {
  return {
    auth: { authId: authId ?? undefined, source },
    variables: [],
    scripts: {},
    execution: { timeoutMs: '30000' },
    networkSettings: {
      followRedirects: true,
      maxRedirects: 5,
      preserveMethodOnRedirect: false,
      preserveAuthorizationOnCrossHost: false,
      removeRefererOnRedirect: true,
      retry: {
        maxAttempts: 1,
        backoffMs: '500',
        maxBackoffMs: '30000',
        jitter: true,
        totalDeadlineMs: null,
        allowNonIdempotent: false,
      },
      tls: { insecureSkipVerify: false },
      proxy: { mode: 'none', url: null, noProxy: [] },
      cookieJar: { enabled: true, domainsAllowlist: [] },
    },
  };
}

const authConfig: AuthConfig = {
  id: AUTH_ID,
  name: 'Bearer Auth',
  type: 'bearer',
  revision: 'rev-0123456789abcdef0123456789abcdef',
  tokenSecretRef: null,
  username: null,
  passwordSecretRef: null,
  apiKeyName: null,
  apiKeyLocation: null,
  apiKeyValueSecretRef: null,
  secretConfigured: false,
};

describe('endpointAuthSummary', () => {
  it('reuses resolveEffectiveAuth for endpoint-level config auth', () => {
    const summary = endpointAuthSummary(
      endpointDto({ mode: 'config', ref: AUTH_ID }),
      effectiveDto('endpoint', AUTH_ID),
      [authConfig],
    );
    expect(summary).toEqual({
      source: 'request',
      authId: AUTH_ID,
      authName: 'Bearer Auth',
      missing: false,
    });
  });

  it('reports missing auth configs without inventing a name', () => {
    const summary = endpointAuthSummary(
      endpointDto({ mode: 'config', ref: AUTH_ID }),
      effectiveDto('endpoint', AUTH_ID),
      [],
    );
    expect(summary.source).toBe('request');
    expect(summary.authId).toBe(AUTH_ID);
    expect(summary.authName).toBeNull();
    expect(summary.missing).toBe(true);
  });

  it('maps folder and collection effective sources while resolving the config name', () => {
    const folder = endpointAuthSummary(
      endpointDto({ mode: 'inherit' }),
      effectiveDto('folder', AUTH_ID),
      [authConfig],
    );
    expect(folder).toEqual({
      source: 'folder',
      authId: AUTH_ID,
      authName: 'Bearer Auth',
      missing: false,
    });

    const collection = endpointAuthSummary(
      endpointDto(undefined),
      effectiveDto('collection', AUTH_ID),
      [authConfig],
    );
    expect(collection).toEqual({
      source: 'collection',
      authId: AUTH_ID,
      authName: 'Bearer Auth',
      missing: false,
    });
  });

  it('returns no auth for effective none', () => {
    const summary = endpointAuthSummary(
      endpointDto({ mode: 'inherit' }),
      effectiveDto('none', null),
      [authConfig],
    );
    expect(summary).toEqual({
      source: 'none',
      authId: null,
      authName: null,
      missing: false,
    });
  });
});
