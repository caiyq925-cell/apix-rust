import type { KeyboardEvent as ReactKeyboardEvent } from 'react';
import { describe, expect, it, vi } from 'vitest';
import type { CollectionSummary, RequestSummary } from '../../contract/generated';
import {
  collectionSearchFields,
  filterCollectionRequests,
  isCollectionSearchActive,
  matchesCollectionSearch,
  normalizeCollectionSearchText,
} from './collectionSearch';
import {
  collectRequestSearchEntries,
  flattenVisibleTree,
  type RequestSearchEntry,
  type VisibleTreeItem,
} from './treeModel';
import { firstVisibleChildKey, handleCollectionTreeKeyDown } from './treeKeyboard';

const collections: CollectionSummary[] = [
  {
    id: 'col-a',
    name: 'Payments',
    revision: null,
    requestIds: ['req-1', 'req-2', 'req-3'],
    nodes: [
      {
        kind: 'folder',
        id: 'f-auth',
        name: 'Auth',
        children: [
          {
            kind: 'folder',
            id: 'f-login',
            name: 'Login',
            children: [{ kind: 'request', requestId: 'req-1' }],
          },
          { kind: 'request', requestId: 'req-2' },
        ],
      },
      { kind: 'request', requestId: 'req-3' },
    ],
  },
  {
    id: 'col-b',
    name: 'Users',
    revision: null,
    requestIds: ['req-4', 'req-5'],
    nodes: [
      {
        kind: 'folder',
        id: 'f-admin',
        name: 'Admin Tools',
        children: [{ kind: 'request', requestId: 'req-4' }],
      },
      { kind: 'request', requestId: 'req-5' },
    ],
  },
];

const requests: RequestSummary[] = [
  {
    id: 'req-1',
    name: 'Sign in',
    method: 'POST',
    url: 'https://api.test/auth/login',
    revision: 'r1',
  },
  {
    id: 'req-2',
    name: 'Refresh Session',
    method: 'POST',
    url: 'https://api.test/auth/refresh',
    revision: 'r2',
  },
  {
    id: 'req-3',
    method: 'GET',
    url: 'https://api.test/ping',
    revision: 'r3',
  },
  {
    id: 'req-4',
    name: '用户 列表',
    method: 'GET',
    url: 'https://api.test/users?q=[admin]+.*',
    revision: 'r4',
  },
  {
    id: 'req-5',
    name: 'Delete User',
    method: 'DELETE',
    url: 'https://api.test/users/1',
    revision: 'r5',
  },
];

function entry(id: string): RequestSearchEntry {
  const found = collectRequestSearchEntries(collections, requests).find(
    (item) => item.requestId === id,
  );
  if (found === undefined) throw new Error(`missing entry ${id}`);
  return found;
}

describe('collection search pure model', () => {
  it('collects requests in DFS order with collection/folder ancestor paths', () => {
    const entries = collectRequestSearchEntries(collections, requests);
    expect(entries.map((item) => item.requestId)).toEqual([
      'req-1',
      'req-2',
      'req-3',
      'req-4',
      'req-5',
    ]);
    expect(entries[0].pathLabel).toBe('Payments / Auth / Login');
    expect(entries[0].folderId).toBe('f-login');
    expect(entries[0].folderPath).toEqual(['Auth', 'Login']);
    expect(entries[1].pathLabel).toBe('Payments / Auth');
    expect(entries[1].folderId).toBe('f-auth');
    expect(entries[2].pathLabel).toBe('Payments');
    expect(entries[2].folderId).toBeNull();
    expect(entries[3].pathLabel).toBe('Users / Admin Tools');
    expect(entries[3].folderId).toBe('f-admin');
    expect(entries[4].pathLabel).toBe('Users');
    expect(entries[4].folderId).toBeNull();
  });

  it('exposes the five search fields with name-or-URL fallback', () => {
    const named = collectionSearchFields(entry('req-1'));
    expect(named).toContain('Sign in');
    expect(named).toContain('POST');
    expect(named).toContain('https://api.test/auth/login');
    expect(named).toContain('Payments');
    expect(named).toContain('Auth / Login');
    expect(named).toContain('Payments / Auth / Login');
    const unnamed = collectionSearchFields(entry('req-3'));
    expect(unnamed).toContain('https://api.test/ping');
    expect(unnamed).not.toContain('undefined');
  });

  it('treats empty and whitespace-only queries as inactive and returns all entries', () => {
    const entries = collectRequestSearchEntries(collections, requests);
    expect(isCollectionSearchActive('', 'all')).toBe(false);
    expect(isCollectionSearchActive('   ', 'all')).toBe(false);
    expect(isCollectionSearchActive('   ', 'GET')).toBe(true);
    expect(normalizeCollectionSearchText('  SiGn In ')).toBe('sign in');
    expect(filterCollectionRequests(entries, '', 'all')).toEqual(entries);
    expect(filterCollectionRequests(entries, '   ', 'all')).toEqual(entries);
    expect(filterCollectionRequests(entries, '   ', 'GET').map((item) => item.requestId)).toEqual([
      'req-3',
      'req-4',
    ]);
  });

  it('matches name, URL, method, collection and folder path case-insensitively', () => {
    const entries = collectRequestSearchEntries(collections, requests);
    const filter = (query: string, method = 'all' as const) =>
      filterCollectionRequests(entries, query, method).map((item) => item.requestId);
    expect(filter('SIGN')).toEqual(['req-1']);
    expect(filter('post')).toEqual(['req-1', 'req-2']);
    expect(filter('users/1')).toEqual(['req-5']);
    expect(filter('payments')).toEqual(['req-1', 'req-2', 'req-3']);
    expect(filter('auth / login')).toEqual(['req-1']);
    expect(filter('admin tools')).toEqual(['req-4']);
    expect(filter('用户')).toEqual(['req-4']);
    expect(matchesCollectionSearch(entry('req-4'), 'USER', 'all')).toBe(true);
    expect(filter('missing-request')).toEqual([]);
  });

  it('treats regex-like characters as literal substring text', () => {
    const entries = collectRequestSearchEntries(collections, requests);
    expect(
      filterCollectionRequests(entries, '?q=[admin]+.*', 'all').map((item) => item.requestId),
    ).toEqual(['req-4']);
    expect(filterCollectionRequests(entries, '.*', 'all').map((item) => item.requestId)).toEqual([
      'req-4',
    ]);
    expect(filterCollectionRequests(entries, '^Sign.*$', 'all')).toEqual([]);
  });

  it('combines method and text filters with AND and preserves DFS order', () => {
    const entries = collectRequestSearchEntries(collections, requests);
    expect(filterCollectionRequests(entries, 'auth', 'POST').map((item) => item.requestId)).toEqual(
      ['req-1', 'req-2'],
    );
    expect(filterCollectionRequests(entries, 'auth', 'GET')).toEqual([]);
    expect(
      filterCollectionRequests(entries, 'users', 'DELETE').map((item) => item.requestId),
    ).toEqual(['req-5']);
    expect(filterCollectionRequests(entries, '', 'OPTIONS')).toEqual([]);
    expect(filterCollectionRequests(entries, ' ', 'POST').map((item) => item.requestId)).toEqual([
      'req-1',
      'req-2',
    ]);
  });

  it('does not mutate workspace collection or request data while filtering', () => {
    const before = JSON.stringify({ collections, requests });
    const entries = collectRequestSearchEntries(collections, requests);
    filterCollectionRequests(entries, 'auth', 'POST');
    filterCollectionRequests(entries, '用户', 'all');
    expect(JSON.stringify({ collections, requests })).toBe(before);
    expect(entries.map((item) => item.requestId)).toEqual([
      'req-1',
      'req-2',
      'req-3',
      'req-4',
      'req-5',
    ]);
  });

  it('finds the first child key for collection, folder and request tree items', () => {
    const visible: VisibleTreeItem[] = flattenVisibleTree(collections, requests, new Set());
    const collectionItem = visible.find((item) => item.key === 'collection:col-a');
    const folderItem = visible.find((item) => item.key === 'folder:f-auth');
    const loginFolderItem = visible.find((item) => item.key === 'folder:f-login');
    const requestItem = visible.find((item) => item.key === 'request:req-1');
    if (!collectionItem || !folderItem || !loginFolderItem || !requestItem) {
      throw new Error('missing visible tree item');
    }
    expect(firstVisibleChildKey(collections, collectionItem)).toBe('folder:f-auth');
    expect(firstVisibleChildKey(collections, folderItem)).toBe('folder:f-login');
    expect(firstVisibleChildKey(collections, loginFolderItem)).toBe('request:req-1');
    expect(firstVisibleChildKey(collections, requestItem)).toBeNull();
  });

  it('keeps the extracted tree keyboard contract for arrows, Enter, F2 and Escape', () => {
    const visible = flattenVisibleTree(collections, requests, new Set());
    const context = {
      collections,
      requests,
      visibleItems: visible,
      collapsed: new Set<string>(),
      focusedKey: 'collection:col-a',
      menuOpen: true,
      renameActive: false,
      focusKey: vi.fn(),
      toggleKey: vi.fn(),
      openRequest: vi.fn(),
      selectContext: vi.fn(),
      beginRename: vi.fn(),
      closeMenu: vi.fn(),
    };
    const keyEvent = (key: string) =>
      ({
        key,
        target: null,
        preventDefault: vi.fn(),
      }) as unknown as ReactKeyboardEvent<HTMLDivElement>;
    handleCollectionTreeKeyDown(keyEvent('ArrowRight'), context);
    expect(context.focusKey).toHaveBeenCalledWith('folder:f-auth');
    context.focusedKey = 'request:req-1';
    handleCollectionTreeKeyDown(keyEvent('Enter'), context);
    expect(context.openRequest).toHaveBeenCalledWith('req-1', 'col-a', 'f-login', null);
    context.focusedKey = 'request:req-2';
    handleCollectionTreeKeyDown(keyEvent('F2'), context);
    expect(context.beginRename).toHaveBeenCalledWith({
      kind: 'request',
      id: 'req-2',
      collectionId: 'col-a',
      parentFolderId: 'f-auth',
      name: 'Refresh Session',
    });
    handleCollectionTreeKeyDown(keyEvent('Escape'), context);
    expect(context.closeMenu).toHaveBeenCalledTimes(1);
  });
});
