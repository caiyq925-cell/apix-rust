import { useCallback, useMemo, useState } from 'react';
import type { CollectionSummary, RequestSummary } from '../../contract/generated';
import {
  type CollectionSearchMethodFilter,
  filterCollectionRequests,
  isCollectionSearchActive,
} from './collectionSearch';
import { collectRequestSearchEntries } from './treeModel';

/** Session-only sidebar request search state. Resets on workspace change and stays untouched by
 * ordinary saves/refreshes within the same workspace; never writes YAML, SQLite or localStorage. */
export function useCollectionSearch(
  workspaceId: string | null,
  collections: CollectionSummary[],
  requests: RequestSummary[],
) {
  const [query, setQuery] = useState('');
  const [method, setMethod] = useState<CollectionSearchMethodFilter>('all');
  const [lastWorkspaceId, setLastWorkspaceId] = useState(workspaceId);

  if (lastWorkspaceId !== workspaceId) {
    setLastWorkspaceId(workspaceId);
    setQuery('');
    setMethod('all');
  }

  const entries = useMemo(
    () => collectRequestSearchEntries(collections, requests),
    [collections, requests],
  );
  const active = isCollectionSearchActive(query, method);
  const results = useMemo(
    () => filterCollectionRequests(entries, query, method),
    [entries, query, method],
  );
  const clear = useCallback(() => {
    setQuery('');
    setMethod('all');
  }, []);

  return { query, setQuery, method, setMethod, active, entries, results, clear };
}

export type CollectionSearchState = ReturnType<typeof useCollectionSearch>;
