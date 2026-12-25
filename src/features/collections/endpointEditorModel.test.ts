import { describe, expect, it } from 'vitest';
import type {
  EndpointDto,
  EndpointTreeSummary,
  WorkspaceOpenResponse,
} from '../../contract/generated';
import {
  endpointFingerprint,
  endpointToDraftDto,
  endpointToRequestDraft,
  endpointsEqual,
  newEndpointDraft,
  writeRequestDraftToEndpoint,
} from './endpointEditorModel';
import { applyEndpointTreeToWorkspace, findEndpointParentFolderId } from './endpointTreeModel';

const COL = 'col-0123456789abcdef0123456789abcdef';
const EP = 'ep-0123456789abcdef0123456789abcdef';
const FOLDER = 'fld-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';

function endpoint(): EndpointDto {
  return {
    id: EP,
    revision: 'rev-0123456789abcdef0123456789abcdef',
    name: 'Get user',
    protocol: 'http',
    path: '/users/{id}',
    params: [{ key: 'id', value: '1', enabled: true }],
    description: 'Fetch a user',
    tags: ['users'],
    metadata: {
      source: { kind: 'openapi', key: 'spec.yaml' },
      operationKey: 'getUser',
      createdAt: '2026-12-25T00:00:00Z',
    },
    operation: {
      protocol: 'http',
      auth: { mode: 'config', ref: 'auth-0123456789abcdef0123456789abcdef' },
      variables: [{ key: 'user', value: '1', enabled: true }],
      scripts: { preRequest: 'pre', postResponse: 'post' },
      execution: { timeoutMs: '4500', network: { followRedirects: false } },
      extension: {
        method: 'GET',
        url: '{{base}}/users/{id}',
        query: [{ key: 'q', value: '1', enabled: true }],
        headers: [{ key: 'Accept', value: 'application/json', enabled: true }],
        bodyKind: 'json',
        body: '{"a":1}',
        formFields: [],
        pathParams: [{ key: 'id', value: '1', enabled: true }],
        multipartFields: [],
        graphqlVariables: '',
      },
    },
  };
}

describe('endpoint editor model', () => {
  it('maps Endpoint operation to a temporary RequestDraft and back without data loss', () => {
    const source = endpoint();
    const draft = endpointToRequestDraft(source);
    expect(draft.method).toBe('GET');
    expect(draft.url).toBe('{{base}}/users/{id}');
    expect(draft.authMode).toBe('config');
    expect(draft.authRef).toBe('auth-0123456789abcdef0123456789abcdef');
    expect(draft.preRequestScript).toBe('pre');
    expect(draft.postResponseScript).toBe('post');
    expect(draft.timeoutMs).toBe('4500');
    expect(draft.network).toEqual({ followRedirects: false });
    expect(draft.variables).toEqual(source.operation.variables);

    const roundtrip = writeRequestDraftToEndpoint(source, draft);
    expect(roundtrip).toEqual(source);
    expect(endpointsEqual(roundtrip, source)).toBe(true);
  });

  it('detects changes and ignores id/revision for dirty comparison', () => {
    const source = endpoint();
    const revised = { ...source, revision: 'rev-ffffffffffffffffffffffffffffffff' };
    expect(endpointFingerprint(source)).toBe(endpointFingerprint(revised));
    expect(endpointsEqual(source, revised)).toBe(true);

    const edited = writeRequestDraftToEndpoint(source, {
      ...endpointToRequestDraft(source),
      url: '{{base}}/users/me',
    });
    expect(endpointsEqual(source, edited)).toBe(false);
    const editedAgain = writeRequestDraftToEndpoint(source, {
      ...endpointToRequestDraft(source),
      url: '{{base}}/users/me',
    });
    expect(endpointsEqual(edited, editedAgain)).toBe(true);
  });

  it('preserves absent auth when the draft stays at default inherit', () => {
    const source = endpoint();
    const withoutAuth: EndpointDto = {
      ...source,
      operation: {
        protocol: 'http',
        variables: [],
        scripts: {},
        execution: { timeoutMs: '30000' },
        extension: {
          method: 'GET',
          url: 'http://example.test/ok',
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
    const draft = endpointToRequestDraft(withoutAuth);
    expect(draft.authMode).toBe('inherit');
    expect(writeRequestDraftToEndpoint(withoutAuth, draft).operation.auth).toBeUndefined();
    expect(endpointsEqual(withoutAuth, writeRequestDraftToEndpoint(withoutAuth, draft))).toBe(true);
  });

  it('builds drafts for create and copy', () => {
    const created = newEndpointDraft('New endpoint', 'post');
    expect(created.name).toBe('New endpoint');
    expect(created.path).toBe('/');
    expect(created.operation.extension.method).toBe('POST');
    expect(created.operation.extension.url).toBe('http://localhost/');
    expect(created.operation.extension.bodyKind).toBe('none');
    expect(created.operation.auth).toEqual({ mode: 'inherit' });

    const copy = endpointToDraftDto(endpoint(), 'Get user (副本)');
    expect(copy.name).toBe('Get user (副本)');
    expect('id' in copy).toBe(false);
    expect(copy.operation).toEqual(endpoint().operation);
  });

  it('finds parent folders and replaces endpoint tree summaries in a workspace', () => {
    const tree: EndpointTreeSummary = {
      collectionId: COL,
      revision: 'rev-old',
      nodes: [
        {
          kind: 'folder',
          id: FOLDER,
          name: 'Users',
          children: [
            { kind: 'endpoint', endpointId: EP, name: 'Get user', method: 'GET', path: '/u' },
          ],
        },
        { kind: 'endpoint', endpointId: 'ep-root', name: 'Root', method: 'GET', path: '/r' },
      ],
    };
    expect(findEndpointParentFolderId(tree, EP)).toEqual({ parentFolderId: FOLDER });
    expect(findEndpointParentFolderId(tree, 'ep-root')).toEqual({ parentFolderId: null });
    expect(findEndpointParentFolderId(tree, 'ep-missing')).toBeNull();

    const workspace: WorkspaceOpenResponse = {
      workspaceId: 'ws',
      workspaceName: 'V2',
      formatVersion: 2,
      collections: [],
      requests: [],
      endpointTrees: [tree],
    };
    const updated = applyEndpointTreeToWorkspace(workspace, { ...tree, revision: 'rev-new' });
    expect(updated.endpointTrees?.[0].revision).toBe('rev-new');
  });
});
