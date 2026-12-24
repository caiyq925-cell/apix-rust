import { useCallback } from 'react';
import { tabRunning } from './tabModel';
import type { TabsState } from './types';

/** Per-tab query helpers backed by the controller's synchronous state ref. */
export function useTabQueries(getState: () => TabsState) {
  const tabsForRequest = useCallback(
    (requestId: string) => getState().tabs.filter((tab) => tab.requestId === requestId),
    [getState],
  );

  const anyTabForRequestDirtyOrSaving = useCallback(
    (requestId: string) => tabsForRequest(requestId).some((tab) => tab.dirty || tab.saving),
    [tabsForRequest],
  );

  const runningTabForRequest = useCallback(
    (requestId: string) => tabsForRequest(requestId).some((tab) => tabRunning(tab)),
    [tabsForRequest],
  );

  return { tabsForRequest, anyTabForRequestDirtyOrSaving, runningTabForRequest };
}
