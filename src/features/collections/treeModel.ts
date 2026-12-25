import type {
  CollectionNode,
  CollectionSummary,
  EndpointTreeSummary,
  RequestSummary,
} from '../../contract/generated';
import { flattenEndpointTree } from './endpointTreeModel';

export interface VisibleEndpointItem {
  endpointId: string;
  name: string;
  method: string;
  path: string;
}

export interface VisibleTreeItem {
  key: string;
  kind: 'collection' | 'folder' | 'request' | 'endpoint-folder' | 'endpoint';
  id: string;
  collectionId: string;
  parentKey: string | null;
  parentFolderId: string | null;
  level: number;
  name: string;
  request?: RequestSummary;
  endpoint?: VisibleEndpointItem;
}

export type FolderNode = Extract<CollectionNode, { kind: 'folder' }>;

export const TREE_COLLAPSED_STORAGE_KEY = 'apix.tree.collapsed';

export function treeCollectionKey(collectionId: string): string {
  return `collection:${collectionId}`;
}

export function treeFolderKey(folderId: string): string {
  return `folder:${folderId}`;
}

export function treeRequestKey(requestId: string): string {
  return `request:${requestId}`;
}

export function loadCollapsedTree(): Set<string> {
  try {
    if (typeof window === 'undefined') return new Set();
    const raw = window.localStorage.getItem(TREE_COLLAPSED_STORAGE_KEY);
    if (raw === null) return new Set();
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return new Set();
    return new Set(parsed.filter((item): item is string => typeof item === 'string'));
  } catch {
    return new Set();
  }
}

export function requestNameOf(request: RequestSummary): string | null {
  const name = request.name?.trim();
  return name && name.length > 0 ? name : null;
}

export function requestRowText(request: RequestSummary): string {
  return requestNameOf(request) ?? request.url;
}

export function requestFullTitle(request: RequestSummary): string {
  return requestNameOf(request) ?? `${request.method} ${request.url}`;
}

export function findFolderInNodes(nodes: CollectionNode[], folderId: string): FolderNode | null {
  for (const node of nodes) {
    if (node.kind === 'folder') {
      if (node.id === folderId) return node;
      const nested = findFolderInNodes(node.children, folderId);
      if (nested !== null) return nested;
    }
  }
  return null;
}

export function findFolderAncestorIds(
  nodes: CollectionNode[],
  folderId: string,
  trail: string[] = [],
): string[] | null {
  for (const node of nodes) {
    if (node.kind !== 'folder') continue;
    const nextTrail = [...trail, node.id];
    if (node.id === folderId) return nextTrail;
    const nested = findFolderAncestorIds(node.children, folderId, nextTrail);
    if (nested !== null) return nested;
  }
  return null;
}

export function findRequestFolderAncestorIds(
  nodes: CollectionNode[],
  requestId: string,
  trail: string[] = [],
): string[] | null {
  for (const node of nodes) {
    if (node.kind === 'folder') {
      const nested = findRequestFolderAncestorIds(node.children, requestId, [...trail, node.id]);
      if (nested !== null) return nested;
    } else if (node.requestId === requestId) {
      return trail;
    }
  }
  return null;
}

export function collectDescendantFolderIds(folder: FolderNode, output: Set<string>): void {
  for (const child of folder.children) {
    if (child.kind === 'folder') {
      output.add(child.id);
      collectDescendantFolderIds(child, output);
    }
  }
}

export function collectFolderPaths(
  nodes: CollectionNode[],
  prefix: string,
  output: { id: string; label: string }[],
): void {
  for (const node of nodes) {
    if (node.kind === 'folder') {
      const label = prefix === '' ? node.name : `${prefix} / ${node.name}`;
      output.push({ id: node.id, label });
      collectFolderPaths(node.children, label, output);
    }
  }
}

export interface NodeLocation {
  parentFolderId: string | null;
  index: number;
  siblingCount: number;
}

export function locateNode(
  collection: CollectionSummary,
  nodeKind: 'folder' | 'request',
  nodeId: string,
): NodeLocation | null {
  const search = (nodes: CollectionNode[], parentFolderId: string | null): NodeLocation | null => {
    for (let index = 0; index < nodes.length; index += 1) {
      const node = nodes[index];
      if (node.kind === nodeKind) {
        const matches = node.kind === 'folder' ? node.id === nodeId : node.requestId === nodeId;
        if (matches) return { parentFolderId, index, siblingCount: nodes.length };
      }
      if (node.kind === 'folder') {
        const nested = search(node.children, node.id);
        if (nested !== null) return nested;
      }
    }
    return null;
  };
  return search(collection.nodes, null);
}

export interface RequestSearchEntry {
  request: RequestSummary;
  requestId: string;
  collectionId: string;
  collectionName: string;
  folderId: string | null;
  folderPath: string[];
  pathLabel: string;
}

/** Collects every request in tree DFS order with its collection/folder ancestor path, ignoring
 * collapsed state and without mutating the workspace tree data. */
export function collectRequestSearchEntries(
  collections: CollectionSummary[],
  requests: RequestSummary[],
): RequestSearchEntry[] {
  const requestMap = new Map<string, RequestSummary>();
  for (const request of requests) requestMap.set(request.id, request);
  const output: RequestSearchEntry[] = [];
  const walk = (
    nodes: CollectionNode[],
    collection: CollectionSummary,
    folderPath: string[],
    parentFolderId: string | null,
  ) => {
    for (const node of nodes) {
      if (node.kind === 'folder') {
        walk(node.children, collection, [...folderPath, node.name], node.id);
        continue;
      }
      const request = requestMap.get(node.requestId);
      if (request === undefined) continue;
      output.push({
        request,
        requestId: node.requestId,
        collectionId: collection.id,
        collectionName: collection.name,
        folderId: parentFolderId,
        folderPath,
        pathLabel: [collection.name, ...folderPath].join(' / '),
      });
    }
  };
  for (const collection of collections) {
    walk(collection.nodes, collection, [], null);
  }
  return output;
}

export function flattenVisibleTree(
  collections: CollectionSummary[],
  requests: RequestSummary[],
  collapsed: Set<string>,
  endpointTrees: EndpointTreeSummary[] = [],
): VisibleTreeItem[] {
  const output: VisibleTreeItem[] = [];
  const requestMap = new Map<string, RequestSummary>();
  for (const request of requests) requestMap.set(request.id, request);
  const walk = (
    nodes: CollectionNode[],
    collectionId: string,
    parentKey: string,
    parentFolderId: string | null,
    level: number,
    requestIndex: Map<string, RequestSummary>,
  ) => {
    for (const node of nodes) {
      if (node.kind === 'folder') {
        const key = treeFolderKey(node.id);
        output.push({
          key,
          kind: 'folder',
          id: node.id,
          collectionId,
          parentKey,
          parentFolderId,
          level,
          name: node.name,
        });
        if (!collapsed.has(key)) {
          walk(node.children, collectionId, key, node.id, level + 1, requestIndex);
        }
      } else {
        const request = requestIndex.get(node.requestId);
        output.push({
          key: treeRequestKey(node.requestId),
          kind: 'request',
          id: node.requestId,
          collectionId,
          parentKey,
          parentFolderId,
          level,
          name: request !== undefined ? requestRowText(request) : node.requestId,
          request,
        });
      }
    }
  };
  for (const collection of collections) {
    const key = treeCollectionKey(collection.id);
    output.push({
      key,
      kind: 'collection',
      id: collection.id,
      collectionId: collection.id,
      parentKey: null,
      parentFolderId: null,
      level: 1,
      name: collection.name,
    });
    if (!collapsed.has(key)) {
      walk(collection.nodes, collection.id, key, null, 2, requestMap);
      const endpointTree = endpointTrees.find((tree) => tree.collectionId === collection.id);
      if (endpointTree !== undefined) {
        output.push(...flattenEndpointTree(endpointTree, collection.id, key, 2, collapsed));
      }
    }
  }
  return output;
}

export function collectRequestIdsFromTree(nodes: CollectionNode[]): string[] {
  const output: string[] = [];
  const walk = (items: CollectionNode[]) => {
    for (const node of items) {
      if (node.kind === 'request') output.push(node.requestId);
      else walk(node.children);
    }
  };
  walk(nodes);
  return output;
}

/** Move-dialog folder targets for a collection (root plus all folders except the moved subtree). */
export function moveDialogOptions(
  workspace: { collections: CollectionSummary[] } | null,
  dialog: { collectionId: string; nodeKind: 'folder' | 'request'; nodeId: string },
  rootLabel: string,
): { id: string; label: string }[] {
  const options: { id: string; label: string }[] = [{ id: '', label: rootLabel }];
  if (workspace === null) return options;
  const collection = workspace.collections.find((item) => item.id === dialog.collectionId);
  if (collection === undefined) return options;
  const excluded = new Set<string>();
  if (dialog.nodeKind === 'folder') {
    const folder = findFolderInNodes(collection.nodes, dialog.nodeId);
    if (folder !== null) {
      excluded.add(folder.id);
      collectDescendantFolderIds(folder, excluded);
    }
  }
  const all: { id: string; label: string }[] = [];
  collectFolderPaths(collection.nodes, '', all);
  for (const option of all) {
    if (!excluded.has(option.id)) options.push(option);
  }
  return options;
}
