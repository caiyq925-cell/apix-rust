import { describe, expect, it } from 'vitest';
import type { CollectionSummary, KeyValue } from '../../contract/generated';
import {
  collectionFailedState,
  collectionLoadedState,
  collectionSaveApplied,
  collectionSaveFailed,
  deriveActiveCollectionAfterCollectionDelete,
  deriveActiveCollectionAfterRequestDelete,
  deriveActiveCollectionId,
  discardedCollectionState,
  findRequestCollectionId,
  NEW_COLLECTION_SELECTION_ID,
} from './collectionScope';

const rows = (...items: KeyValue[]) => items;

describe('collection variable state guards', () => {
  it('loads rows, resets dirty on discard and keeps target id with empty rows on failure', () => {
    const loaded = collectionLoadedState('col-a', {
      variables: [{ key: 'a', value: '1', enabled: true }],
      revision: 'rev-a',
    });
    expect(loaded.collectionId).toBe('col-a');
    expect(loaded.dirty).toBe(false);
    const dirty = {
      ...loaded,
      variables: [{ key: 'a', value: 'edited', enabled: true }],
      dirty: true,
    };
    const discarded = discardedCollectionState(dirty);
    expect(discarded.variables).toEqual(loaded.savedVariables);
    expect(discarded.dirty).toBe(false);

    const failed = collectionFailedState('col-b');
    expect(failed.collectionId).toBe('col-b');
    expect(failed.variables).toEqual([]);
    expect(failed.savedVariables).toEqual([]);
    expect(failed.loading).toBe(false);
    expect(failed.dirty).toBe(false);
  });

  it('applies save results only for the same collection and save generation', () => {
    const state = {
      ...collectionLoadedState('col-a', {
        variables: rows({ key: 'a', value: '1', enabled: true }),
        revision: 'rev-a1',
      }),
      saving: true,
      dirty: true,
      variables: rows({ key: 'a', value: 'edited', enabled: true }),
    };
    const staleCollection = collectionSaveApplied(
      state,
      'col-a',
      1,
      2,
      'col-a',
      rows({ key: 'a', value: 'saved', enabled: true }),
      'rev-a2',
      1,
      1,
    );
    expect(staleCollection).toBeNull();

    const wrongTarget = collectionSaveApplied(
      state,
      'col-a',
      1,
      1,
      'col-b',
      rows({ key: 'a', value: 'saved', enabled: true }),
      'rev-a2',
      1,
      1,
    );
    expect(wrongTarget).toBeNull();

    const sameContent = collectionSaveApplied(
      state,
      'col-a',
      1,
      1,
      'col-a',
      rows({ key: 'a', value: 'saved', enabled: true }),
      'rev-a2',
      1,
      1,
    );
    expect(sameContent?.revision).toBe('rev-a2');
    expect(sameContent?.dirty).toBe(false);
    expect(sameContent?.saving).toBe(false);
    expect(sameContent?.variables[0].value).toBe('saved');

    const newerEdits = collectionSaveApplied(
      state,
      'col-a',
      1,
      1,
      'col-a',
      rows({ key: 'a', value: 'saved', enabled: true }),
      'rev-a2',
      1,
      2,
    );
    expect(newerEdits?.dirty).toBe(true);
    expect(newerEdits?.variables[0].value).toBe('edited');
    expect(newerEdits?.savedVariables[0].value).toBe('saved');

    const failed = collectionSaveFailed(state, 'col-a', 1, 1, 'col-a', true);
    expect(failed?.conflict).toBe(true);
    expect(failed?.saving).toBe(false);
    expect(collectionSaveFailed(state, 'col-a', 1, 2, 'col-a', true)).toBeNull();
  });

  it('resolves request ownership and active collection precedence', () => {
    const collections: CollectionSummary[] = [
      {
        id: 'col-a',
        name: 'A',
        revision: null,
        nodes: [
          {
            kind: 'folder',
            id: 'fld-1',
            name: 'F',
            children: [{ kind: 'request', requestId: 'req-a' }],
          },
        ],
        requestIds: ['req-a'],
      },
      {
        id: 'col-b',
        name: 'B',
        revision: null,
        nodes: [{ kind: 'request', requestId: 'req-b' }],
        requestIds: ['req-b'],
      },
    ];
    expect(findRequestCollectionId(collections, 'req-a')).toBe('col-a');
    expect(findRequestCollectionId(collections, 'req-b')).toBe('col-b');
    expect(findRequestCollectionId(collections, 'missing')).toBeNull();
    expect(deriveActiveCollectionId(collections, 'req-b', 'col-a', null)).toBe('col-b');
    expect(deriveActiveCollectionId(collections, null, 'col-b', 'col-a')).toBe('col-b');
    expect(deriveActiveCollectionId(collections, null, null, 'col-a')).toBe('col-a');
    expect(deriveActiveCollectionId(collections, null, null, null)).toBe('col-a');
    expect(
      deriveActiveCollectionId(collections, 'req-a', null, NEW_COLLECTION_SELECTION_ID, true),
    ).toBe('col-a');
    expect(
      deriveActiveCollectionId(collections, null, null, NEW_COLLECTION_SELECTION_ID, true),
    ).toBe(NEW_COLLECTION_SELECTION_ID);
    expect(
      deriveActiveCollectionAfterCollectionDelete(collections, 'col-a', null, null, 'col-a'),
    ).toBe('col-b');
    expect(
      deriveActiveCollectionAfterCollectionDelete(collections, 'col-b', 'req-a', null, 'col-b'),
    ).toBe('col-a');
    expect(
      deriveActiveCollectionAfterRequestDelete(
        collections,
        'req-a',
        'req-b',
        'req-a',
        null,
        'col-a',
      ),
    ).toBe('col-b');
    expect(
      deriveActiveCollectionAfterRequestDelete(collections, 'req-a', null, 'req-a', null, 'col-a'),
    ).toBe('col-a');
    expect(
      deriveActiveCollectionAfterRequestDelete(collections, 'req-b', null, 'req-b', null, null),
    ).toBe('col-b');
    expect(
      deriveActiveCollectionAfterRequestDelete(
        collections,
        'req-a',
        'req-b',
        'req-b',
        null,
        'col-b',
      ),
    ).toBe('col-b');
  });
});
