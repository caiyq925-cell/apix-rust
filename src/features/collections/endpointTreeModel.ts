import type {
  EndpointTreeSummary,
  EndpointTreeNodeSummary,
  WorkspaceOpenResponse,
} from '../../contract/generated';
import type { VisibleTreeItem } from './treeModel';

export type EndpointNodeSummary = Extract<EndpointTreeNodeSummary, { kind: 'endpoint' }>;

export interface EndpointTreeMenuTarget {
  kind: 'endpoint' | 'folder';
  id: string;
  collectionId: string;
  parentFolderId: string | null;
  name: string;
  method?: string;
  path?: string;
}

export interface EndpointTreeRenameTarget {
  kind: 'endpoint' | 'folder';
  id: string;
  collectionId: string;
  parentFolderId: string | null;
  name: string;
}

export interface EndpointTabRef {
  collectionId: string;
  endpointId: string;
}
export type EndpointFolderSummary = Extract<EndpointTreeNodeSummary, { kind: 'folder' }>;

export class EndpointTreeStructureError extends Error {
  constructor(readonly duplicateId: string) {
    super(`Duplicate endpoint tree id: ${duplicateId}`);
    this.name = 'EndpointTreeStructureError';
  }
}

export function treeEndpointFolderKey(folderId: string): string {
  return `endpoint-folder:${folderId}`;
}

export function treeEndpointKey(endpointId: string): string {
  return `endpoint:${endpointId}`;
}

/** Rejects duplicate folder/endpoint ids inside one collection endpoint tree. */
export function validateEndpointTreeIds(tree: EndpointTreeSummary): void {
  const seen = new Set<string>();
  const visit = (nodes: EndpointTreeNodeSummary[]) => {
    for (const node of nodes) {
      const id = node.kind === 'folder' ? node.id : node.endpointId;
      if (seen.has(id)) throw new EndpointTreeStructureError(id);
      seen.add(id);
      if (node.kind === 'folder') visit(node.children);
    }
  };
  visit(tree.nodes);
}

/** Flattens one collection endpoint tree into visible tree rows in DFS order. */
export function flattenEndpointTree(
  tree: EndpointTreeSummary,
  collectionId: string,
  rootParentKey: string,
  baseLevel: number,
  collapsed: Set<string>,
): VisibleTreeItem[] {
  validateEndpointTreeIds(tree);
  const output: VisibleTreeItem[] = [];
  const walk = (nodes: EndpointTreeNodeSummary[], parentKey: string, level: number) => {
    for (const node of nodes) {
      if (node.kind === 'folder') {
        const key = treeEndpointFolderKey(node.id);
        output.push({
          key,
          kind: 'endpoint-folder',
          id: node.id,
          collectionId,
          parentKey,
          parentFolderId: null,
          level,
          name: node.name,
        });
        if (!collapsed.has(key)) walk(node.children, key, level + 1);
      } else {
        const key = treeEndpointKey(node.endpointId);
        output.push({
          key,
          kind: 'endpoint',
          id: node.endpointId,
          collectionId,
          parentKey,
          parentFolderId: null,
          level,
          name: node.name,
          endpoint: {
            endpointId: node.endpointId,
            name: node.name,
            method: node.method,
            path: node.path,
          },
        });
      }
    }
  };
  walk(tree.nodes, rootParentKey, baseLevel);
  return output;
}

export function findEndpointTreeFolder(
  tree: EndpointTreeSummary,
  folderId: string,
): EndpointFolderSummary | null {
  const visit = (nodes: EndpointTreeNodeSummary[]): EndpointFolderSummary | null => {
    for (const node of nodes) {
      if (node.kind !== 'folder') continue;
      if (node.id === folderId) return node;
      const nested = visit(node.children);
      if (nested !== null) return nested;
    }
    return null;
  };
  return visit(tree.nodes);
}

export function findEndpointInTrees(
  trees: EndpointTreeSummary[],
  endpointId: string,
): { collectionId: string; endpoint: EndpointNodeSummary } | null {
  const visit = (nodes: EndpointTreeNodeSummary[]): EndpointNodeSummary | null => {
    for (const node of nodes) {
      if (node.kind === 'folder') {
        const nested = visit(node.children);
        if (nested !== null) return nested;
      } else if (node.endpointId === endpointId) {
        return node;
      }
    }
    return null;
  };
  for (const tree of trees) {
    const endpoint = visit(tree.nodes);
    if (endpoint !== null) return { collectionId: tree.collectionId, endpoint };
  }
  return null;
}

export function firstEndpointChildKey(tree: EndpointTreeSummary, folderId: string): string | null {
  const folder = findEndpointTreeFolder(tree, folderId);
  const child = folder?.children[0];
  if (child === undefined) return null;
  return child.kind === 'folder'
    ? treeEndpointFolderKey(child.id)
    : treeEndpointKey(child.endpointId);
}

/** Returns the containing folder id for an endpoint node (null when at tree root). */
export function findEndpointParentFolderId(
  tree: EndpointTreeSummary,
  endpointId: string,
): { parentFolderId: string | null } | null {
  const visit = (
    nodes: EndpointTreeNodeSummary[],
    parentFolderId: string | null,
  ): { parentFolderId: string | null } | null => {
    for (const node of nodes) {
      if (node.kind === 'endpoint') {
        if (node.endpointId === endpointId) return { parentFolderId };
      } else {
        const nested = visit(node.children, node.id);
        if (nested !== null) return nested;
      }
    }
    return null;
  };
  return visit(tree.nodes, null);
}

/** Replaces or appends one collection's endpoint tree summary in a workspace view. */
export function applyEndpointTreeToWorkspace(
  view: WorkspaceOpenResponse,
  tree: EndpointTreeSummary,
): WorkspaceOpenResponse {
  const trees = view.endpointTrees ?? [];
  const exists = trees.some((entry) => entry.collectionId === tree.collectionId);
  return {
    ...view,
    endpointTrees: exists
      ? trees.map((entry) => (entry.collectionId === tree.collectionId ? tree : entry))
      : [...trees, tree],
  };
}
