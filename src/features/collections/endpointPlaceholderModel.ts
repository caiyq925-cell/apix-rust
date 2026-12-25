import type {
  AuthConfig,
  CollectionSummary,
  EndpointDto,
  EffectiveEndpointDto,
} from '../../contract/generated';
import { type EffectiveAuthSummary, resolveEffectiveAuth } from '../auth/authModel';

const SYNTHETIC_COLLECTION: CollectionSummary = {
  id: 'endpoint-effective',
  name: '',
  revision: null,
  nodes: [],
  requestIds: [],
};

/**
 * Reuses `resolveEffectiveAuth` to resolve the auth display name/missing state. The inputs are
 * assembled from the endpoint's own `operation.auth` and the backend-resolved `effective.auth`
 * (source + authId); no authentication logic is duplicated here.
 */
export function endpointAuthSummary(
  endpoint: EndpointDto,
  effective: EffectiveEndpointDto,
  authConfigs: AuthConfig[],
): EffectiveAuthSummary {
  const source = effective.auth.source;
  const authId = effective.auth.authId ?? null;
  const operationAuth = endpoint.operation.auth;
  if (source === 'endpoint') {
    return resolveEffectiveAuth(
      {
        id: null,
        authMode: operationAuth?.mode ?? (operationAuth?.ref ? 'config' : 'none'),
        authRef: operationAuth?.ref ?? null,
      },
      null,
      null,
      authConfigs,
    );
  }
  if (source === 'folder' || source === 'collection') {
    const collection: CollectionSummary = {
      ...SYNTHETIC_COLLECTION,
      authMode: 'config',
      authRef: authId ?? undefined,
    };
    const summary = resolveEffectiveAuth(
      { id: null, authMode: 'inherit', authRef: null },
      null,
      collection,
      authConfigs,
    );
    return { ...summary, source };
  }
  return resolveEffectiveAuth(
    { id: null, authMode: 'none', authRef: null },
    null,
    { ...SYNTHETIC_COLLECTION, authMode: 'none' },
    authConfigs,
  );
}
