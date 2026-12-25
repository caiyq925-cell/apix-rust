import { describe, expect, it } from 'vitest';
import type {
  CollectionSummary,
  EndpointTreeSummary,
  RequestSummary,
} from '../../contract/generated';
import {
  EndpointTreeStructureError,
  findEndpointInTrees,
  findEndpointTreeFolder,
  flattenEndpointTree,
  treeEndpointFolderKey,
  treeEndpointKey,
  validateEndpointTreeIds,
} from './endpointTreeModel';
import { flattenVisibleTree } from './treeModel';

const COL = 'col-0123456789abcdef0123456789abcdef';
const FOLDER_A = 'fld-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
const FOLDER_B = 'fld-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb';
const EP_A = 'ep-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
const EP_B = 'ep-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb';

function tree(nodes: EndpointTreeSummary['nodes']): EndpointTreeSummary {
  return { collectionId: COL, revision: 'rev-0123456789abcdef0123456789abcdef', nodes };
}

const endpointNode = (endpointId: string, name: string, method: string, path: string) => ({
  kind: 'endpoint' as const,
  endpointId,
  name,
  method,
  path,
});

describe('endpointTreeModel pure helpers', () => {
  it('handles an empty endpoint tree', () => {
    const value = tree([]);
    expect(validateEndpointTreeIds(value)).toBeUndefined();
    expect(flattenEndpointTree(value, COL, `collection:${COL}`, 2, new Set())).toEqual([]);
    expect(findEndpointInTrees([value], EP_A)).toBeNull();
  });

  it('flattens a single-level endpoint', () => {
    const value = tree([endpointNode(EP_A, 'Ping', 'GET', '/ping')]);
    expect(flattenEndpointTree(value, COL, `collection:${COL}`, 2, new Set())).toEqual([
      {
        key: treeEndpointKey(EP_A),
        kind: 'endpoint',
        id: EP_A,
        collectionId: COL,
        parentKey: `collection:${COL}`,
        parentFolderId: null,
        level: 2,
        name: 'Ping',
        endpoint: { endpointId: EP_A, name: 'Ping', method: 'GET', path: '/ping' },
      },
    ]);
  });

  it('flattens nested folders and endpoints in DFS order with collapse support', () => {
    const value = tree([
      {
        kind: 'folder',
        id: FOLDER_A,
        name: 'Users',
        children: [
          endpointNode(EP_A, 'Get user', 'GET', '/users/{id}'),
          {
            kind: 'folder',
            id: FOLDER_B,
            name: 'Admin',
            children: [endpointNode(EP_B, 'List admins', 'POST', '/admins')],
          },
        ],
      },
      endpointNode('ep-cccccccccccccccccccccccccccccccc', 'Root ping', 'HEAD', '/ping'),
    ]);
    const items = flattenEndpointTree(value, COL, `collection:${COL}`, 2, new Set());
    expect(items.map((item) => [item.kind, item.key, item.level])).toEqual([
      ['endpoint-folder', treeEndpointFolderKey(FOLDER_A), 2],
      ['endpoint', treeEndpointKey(EP_A), 3],
      ['endpoint-folder', treeEndpointFolderKey(FOLDER_B), 3],
      ['endpoint', treeEndpointKey(EP_B), 4],
      ['endpoint', treeEndpointKey('ep-cccccccccccccccccccccccccccccccc'), 2],
    ]);
    expect(items[1].parentKey).toBe(treeEndpointFolderKey(FOLDER_A));
    expect(items[3].parentKey).toBe(treeEndpointFolderKey(FOLDER_B));
    expect(items[3].endpoint).toEqual({
      endpointId: EP_B,
      name: 'List admins',
      method: 'POST',
      path: '/admins',
    });

    const collapsed = new Set([treeEndpointFolderKey(FOLDER_A)]);
    expect(
      flattenEndpointTree(value, COL, `collection:${COL}`, 2, collapsed).map((item) => item.key),
    ).toEqual([
      treeEndpointFolderKey(FOLDER_A),
      treeEndpointKey('ep-cccccccccccccccccccccccccccccccc'),
    ]);

    expect(findEndpointTreeFolder(value, FOLDER_B)?.name).toBe('Admin');
    expect(findEndpointTreeFolder(value, 'fld-dddddddddddddddddddddddddddddddd')).toBeNull();
    expect(findEndpointInTrees([value], EP_B)).toEqual({
      collectionId: COL,
      endpoint: endpointNode(EP_B, 'List admins', 'POST', '/admins'),
    });
  });

  it('rejects duplicate folder or endpoint ids', () => {
    const duplicateFolder = tree([
      {
        kind: 'folder',
        id: FOLDER_A,
        name: 'One',
        children: [{ kind: 'folder', id: FOLDER_A, name: 'Two', children: [] }],
      },
    ]);
    expect(() => validateEndpointTreeIds(duplicateFolder)).toThrow(EndpointTreeStructureError);
    expect(() =>
      flattenEndpointTree(duplicateFolder, COL, `collection:${COL}`, 2, new Set()),
    ).toThrow(`Duplicate endpoint tree id: ${FOLDER_A}`);

    const duplicateEndpoint = tree([
      endpointNode(EP_A, 'One', 'GET', '/one'),
      endpointNode(EP_A, 'Two', 'GET', '/two'),
    ]);
    expect(() => validateEndpointTreeIds(duplicateEndpoint)).toThrow(EndpointTreeStructureError);
    expect(findEndpointInTrees([duplicateEndpoint], EP_A)?.endpoint.name).toBe('One');
  });

  it('appends endpoint tree rows after legacy collection nodes in flattenVisibleTree', () => {
    const collections: CollectionSummary[] = [
      {
        id: COL,
        name: 'API',
        revision: 'rev-0123456789abcdef0123456789abcdef',
        nodes: [{ kind: 'request', requestId: 'req-0123456789abcdef0123456789abcdef' }],
        requestIds: ['req-0123456789abcdef0123456789abcdef'],
      },
    ];
    const requests: RequestSummary[] = [
      {
        id: 'req-0123456789abcdef0123456789abcdef',
        name: 'Legacy',
        method: 'GET',
        url: 'http://example.test/legacy',
        revision: 'rev-0123456789abcdef0123456789abcdef',
      },
    ];
    const endpointTrees = [tree([endpointNode(EP_A, 'Ping', 'GET', '/ping')])];
    const items = flattenVisibleTree(collections, requests, new Set(), endpointTrees);
    expect(items.map((item) => item.kind)).toEqual(['collection', 'request', 'endpoint']);
    expect(items[2].key).toBe(treeEndpointKey(EP_A));
  });
});
