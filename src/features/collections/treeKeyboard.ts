import type { KeyboardEvent as ReactKeyboardEvent } from 'react';
import type {
  CollectionNode,
  CollectionSummary,
  EndpointTreeSummary,
  RequestSummary,
} from '../../contract/generated';
import { firstEndpointChildKey } from './endpointTreeModel';
import {
  findFolderInNodes,
  type VisibleTreeItem,
  treeFolderKey,
  treeRequestKey,
} from './treeModel';

export type TreeKeyboardRenameTarget = {
  kind: 'collection' | 'folder' | 'request';
  id: string;
  collectionId: string;
  parentFolderId: string | null;
  name: string;
};

export interface TreeKeyboardContext {
  collections: CollectionSummary[];
  requests: RequestSummary[];
  endpointTrees?: EndpointTreeSummary[];
  visibleItems: VisibleTreeItem[];
  collapsed: Set<string>;
  focusedKey: string | null;
  menuOpen: boolean;
  renameActive: boolean;
  focusKey: (key: string) => void;
  toggleKey: (key: string) => void;
  openRequest: (
    requestId: string,
    collectionId: string,
    folderId: string | null,
    trigger: HTMLElement | null,
  ) => void;
  openEndpoint?: (item: VisibleTreeItem, trigger: HTMLElement | null) => void;
  selectContext: (
    collectionId: string,
    folderId: string | null,
    trigger: HTMLElement | null,
    key: string,
  ) => void;
  beginRename: (target: TreeKeyboardRenameTarget) => void;
  closeMenu: () => void;
}

export function firstVisibleChildKey(
  collections: CollectionSummary[],
  item: VisibleTreeItem,
  endpointTrees: EndpointTreeSummary[] = [],
): string | null {
  const collection = collections.find((entry) => entry.id === item.collectionId);
  if (collection === undefined) return null;
  if (item.kind === 'request' || item.kind === 'endpoint') return null;
  if (item.kind === 'endpoint-folder') {
    const tree = endpointTrees.find((entry) => entry.collectionId === item.collectionId);
    return tree === undefined ? null : firstEndpointChildKey(tree, item.id);
  }
  let child: CollectionNode | undefined = collection.nodes[0];
  if (item.kind === 'folder') {
    const folder = findFolderInNodes(collection.nodes, item.id);
    child = folder?.children[0];
  }
  if (child === undefined) return null;
  return child.kind === 'folder' ? treeFolderKey(child.id) : treeRequestKey(child.requestId);
}

/** Keyboard contract for the normal collection tree, extracted from App without behavior change. */
export function handleCollectionTreeKeyDown(
  event: ReactKeyboardEvent<HTMLDivElement>,
  context: TreeKeyboardContext,
): void {
  const target = event.target as HTMLElement | null;
  if (
    target !== null &&
    (target instanceof HTMLInputElement ||
      target instanceof HTMLTextAreaElement ||
      target instanceof HTMLSelectElement ||
      target.closest('.tree-menu') !== null)
  ) {
    return;
  }
  if (context.visibleItems.length === 0) return;
  const itemElement = target?.closest<HTMLElement>('[data-tree-key]') ?? null;
  const currentKey = itemElement?.dataset.treeKey ?? context.focusedKey;
  let index = context.visibleItems.findIndex((item) => item.key === currentKey);
  if (index < 0) index = 0;
  const current = context.visibleItems[index];
  switch (event.key) {
    case 'ArrowDown':
      event.preventDefault();
      context.focusKey(
        context.visibleItems[Math.min(context.visibleItems.length - 1, index + 1)].key,
      );
      break;
    case 'ArrowUp':
      event.preventDefault();
      context.focusKey(context.visibleItems[Math.max(0, index - 1)].key);
      break;
    case 'Home':
      event.preventDefault();
      context.focusKey(context.visibleItems[0].key);
      break;
    case 'End':
      event.preventDefault();
      context.focusKey(context.visibleItems[context.visibleItems.length - 1].key);
      break;
    case 'ArrowRight': {
      if (current.kind === 'request' || current.kind === 'endpoint') break;
      event.preventDefault();
      if (context.collapsed.has(current.key)) context.toggleKey(current.key);
      const childKey = firstVisibleChildKey(
        context.collections,
        current,
        context.endpointTrees ?? [],
      );
      if (childKey !== null) context.focusKey(childKey);
      break;
    }
    case 'ArrowLeft': {
      if (
        current.kind !== 'request' &&
        current.kind !== 'endpoint' &&
        !context.collapsed.has(current.key)
      ) {
        event.preventDefault();
        context.toggleKey(current.key);
        break;
      }
      if (current.parentKey !== null) {
        event.preventDefault();
        context.focusKey(current.parentKey);
      }
      break;
    }
    case 'Enter': {
      event.preventDefault();
      if (current.kind === 'request') {
        context.openRequest(current.id, current.collectionId, current.parentFolderId, itemElement);
      } else if (current.kind === 'endpoint') {
        context.openEndpoint?.(current, itemElement);
      } else {
        context.selectContext(
          current.collectionId,
          current.kind === 'folder' ? current.id : null,
          itemElement,
          current.key,
        );
      }
      break;
    }
    case 'F2': {
      if (context.renameActive) break;
      if (current.kind === 'endpoint' || current.kind === 'endpoint-folder') break;
      event.preventDefault();
      const summary = context.requests.find((request) => request.id === current.id);
      context.beginRename({
        kind: current.kind,
        id: current.id,
        collectionId: current.collectionId,
        parentFolderId: current.parentFolderId,
        name: current.kind === 'request' ? (summary?.name ?? '') : current.name,
      });
      break;
    }
    case 'Escape':
      if (context.menuOpen) {
        event.preventDefault();
        context.closeMenu();
      }
      break;
    default:
      break;
  }
}
