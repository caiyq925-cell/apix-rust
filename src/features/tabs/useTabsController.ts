import { useCallback, useMemo, useRef, useState } from 'react';
import type { RequestLoadSource } from '../../appModel';
import { desktopClient } from '../../contract/client';
import type { RequestDefinition, RequestPlacement } from '../../contract/generated';
import { isActiveExecution } from '../../workbench';
import {
  activateTabState,
  applyLoadSuccess,
  applyRenameToTabsState,
  clearTabAuthRef,
  closeTabState,
  createBlankTab,
  findTab,
  findOpenTabByRequestId,
  isPristineBlankTab,
  needsCloseConfirm,
  removeTabsForRequestState,
  resetTabsState,
  snapshotRenameTabs,
  tabDisplayTitle,
  tabRunning,
} from './tabModel';
import type { RenameSnapshot, TabConfirmTarget, TabState, TabsState } from './types';
import { useTabFileOrigin } from './useTabFileOrigin';
import { useTabSetters } from './useTabSetters';

export interface TabsControllerOptions {
  fallbackTabTitle: () => string;
  onDefinitionLoaded?: (definition: RequestDefinition) => void;
  onLoadError: (error: unknown, source: RequestLoadSource) => void;
  onReloadSuccess: () => void;
  onReloadError: (error: unknown) => void;
  onTabClosed: (nextActiveId: string, info: { wasActive: boolean; closedTabId: string }) => void;
}

export type CloseRequestResult =
  | { status: 'none' }
  | { status: 'closed' }
  | { status: 'confirm'; target: TabConfirmTarget };

export function useTabsController(options: TabsControllerOptions) {
  const optionsRef = useRef(options);
  optionsRef.current = options;
  const idCounterRef = useRef(1);
  const intentRef = useRef(0);
  const stateRef = useRef<TabsState | null>(null);
  if (stateRef.current === null) {
    const first = createBlankTab(`tab-${idCounterRef.current}`, null);
    stateRef.current = resetTabsState(first);
  }
  const [state, setState] = useState<TabsState>(() => stateRef.current as TabsState);

  const nextTabId = useCallback((): string => {
    idCounterRef.current += 1;
    return `tab-${idCounterRef.current}`;
  }, []);

  const commit = useCallback((next: TabsState) => {
    stateRef.current = next;
    setState(next);
  }, []);

  const getState = useCallback((): TabsState => stateRef.current as TabsState, []);
  const getTab = useCallback(
    (tabId: string): TabState | null => findTab((stateRef.current as TabsState).tabs, tabId),
    [],
  );
  const getActive = useCallback((): TabState => {
    const current = stateRef.current as TabsState;
    return current.tabs.find((tab) => tab.id === current.activeTabId) ?? current.tabs[0];
  }, []);

  const updateTab = useCallback(
    (tabId: string, updater: (tab: TabState) => TabState) => {
      const current = stateRef.current as TabsState;
      const target = findTab(current.tabs, tabId);
      if (target === null) return;
      const nextTab = updater(target);
      if (nextTab === target) return;
      commit({
        ...current,
        tabs: current.tabs.map((tab) => (tab.id === tabId ? nextTab : tab)),
      });
    },
    [commit],
  );

  const updateActiveTab = useCallback(
    (updater: (tab: TabState) => TabState) => {
      const current = stateRef.current as TabsState;
      updateTab(current.activeTabId, updater);
    },
    [updateTab],
  );

  const invalidatePendingOpen = useCallback(() => {
    intentRef.current += 1;
  }, []);

  const activateTab = useCallback(
    (tabId: string) => {
      const current = stateRef.current as TabsState;
      if (!current.tabs.some((tab) => tab.id === tabId)) return;
      intentRef.current += 1;
      commit(activateTabState(current, tabId));
    },
    [commit],
  );

  const closeTabNow = useCallback(
    (tabId: string) => {
      const current = stateRef.current as TabsState;
      const tab = findTab(current.tabs, tabId);
      if (tab === null || tabRunning(tab)) return false;
      intentRef.current += 1;
      const result = closeTabState(current, tabId, () => createBlankTab(nextTabId(), null));
      if (!result.closed) return false;
      commit(result.state);
      optionsRef.current.onTabClosed(result.state.activeTabId, {
        wasActive: result.wasActive,
        closedTabId: tabId,
      });
      return true;
    },
    [commit, nextTabId],
  );

  const requestCloseTab = useCallback(
    (tabId: string): CloseRequestResult => {
      const current = stateRef.current as TabsState;
      const tab = findTab(current.tabs, tabId);
      if (tab === null || tab.closing) return { status: 'none' };
      intentRef.current += 1;
      if (needsCloseConfirm(tab)) {
        return {
          status: 'confirm',
          target: {
            kind: 'close-tab',
            tabId,
            title: tabDisplayTitle(tab, optionsRef.current.fallbackTabTitle()),
            dirty: tab.dirty || tab.saving,
            running: tabRunning(tab),
          },
        };
      }
      return closeTabNow(tabId) ? { status: 'closed' } : { status: 'none' };
    },
    [closeTabNow],
  );

  const newBlankTab = useCallback(
    (placement: RequestPlacement | null) => {
      invalidatePendingOpen();
      const current = stateRef.current as TabsState;
      const tab = createBlankTab(nextTabId(), placement);
      commit({ tabs: [...current.tabs, tab], activeTabId: tab.id });
      return tab.id;
    },
    [commit, invalidatePendingOpen, nextTabId],
  );

  const openRequest = useCallback(
    async (requestId: string, source: RequestLoadSource = 'selection'): Promise<void> => {
      const existing = findOpenTabByRequestId((stateRef.current as TabsState).tabs, requestId);
      if (existing !== null) {
        intentRef.current += 1;
        commit(activateTabState(stateRef.current as TabsState, existing.id));
        return;
      }
      const intent = ++intentRef.current;
      try {
        const definition = await desktopClient.requestLoad({ requestId });
        if (intent !== intentRef.current) return;
        const current = stateRef.current as TabsState;
        const again = findOpenTabByRequestId(current.tabs, requestId);
        if (again !== null) {
          commit(activateTabState(current, again.id));
          return;
        }
        const active = current.tabs.find((tab) => tab.id === current.activeTabId) ?? null;
        if (isPristineBlankTab(active) && active !== null) {
          commit({
            ...current,
            tabs: current.tabs.map((tab) =>
              tab.id === active.id ? applyLoadSuccess(tab, definition) : tab,
            ),
          });
        } else {
          const created = applyLoadSuccess(createBlankTab(nextTabId(), null), definition);
          commit({ tabs: [...current.tabs, created], activeTabId: created.id });
        }
        optionsRef.current.onDefinitionLoaded?.(definition);
      } catch (error) {
        if (intent !== intentRef.current) return;
        optionsRef.current.onLoadError(error, source);
      }
    },
    [commit, nextTabId],
  );

  const reloadTab = useCallback(
    async (tabId: string, requestIdOverride?: string | null): Promise<void> => {
      const tab = findTab((stateRef.current as TabsState).tabs, tabId);
      if (tab === null) return;
      const requestId = requestIdOverride ?? tab.requestId;
      if (requestId === null || requestId === undefined) return;
      const seq = tab.loadSeq + 1;
      updateTab(tabId, (current) => ({ ...current, loadSeq: seq }));
      try {
        const definition = await desktopClient.requestLoad({ requestId });
        const current = findTab((stateRef.current as TabsState).tabs, tabId);
        if (current === null || current.loadSeq !== seq) return;
        if (
          current.execution !== null &&
          isActiveExecution(current.execution) &&
          current.execution.executionId !== null
        ) {
          void desktopClient
            .requestCancel({ executionId: current.execution.executionId })
            .catch(() => undefined);
        }
        updateTab(tabId, (target) =>
          target.loadSeq === seq ? applyLoadSuccess(target, definition) : target,
        );
        optionsRef.current.onDefinitionLoaded?.(definition);
        optionsRef.current.onReloadSuccess();
      } catch (error) {
        const current = findTab((stateRef.current as TabsState).tabs, tabId);
        if (current === null || current.loadSeq !== seq) return;
        optionsRef.current.onReloadError(error);
      }
    },
    [updateTab],
  );

  const resetForWorkspace = useCallback(
    async (firstRequestId: string | null): Promise<void> => {
      const intent = ++intentRef.current;
      const current = stateRef.current as TabsState;
      for (const tab of current.tabs) {
        const execution = tab.execution;
        if (execution !== null && isActiveExecution(execution) && execution.executionId !== null) {
          void desktopClient
            .requestCancel({ executionId: execution.executionId })
            .catch(() => undefined);
        }
      }
      const blank = createBlankTab(nextTabId(), null);
      commit(resetTabsState(blank));
      optionsRef.current.onTabClosed(blank.id, { wasActive: true, closedTabId: '' });
      if (firstRequestId === null) return;
      try {
        const definition = await desktopClient.requestLoad({ requestId: firstRequestId });
        if (intent !== intentRef.current) return;
        const latest = stateRef.current as TabsState;
        if (!latest.tabs.some((tab) => tab.id === blank.id)) return;
        commit({
          ...latest,
          tabs: latest.tabs.map((tab) =>
            tab.id === blank.id ? applyLoadSuccess(tab, definition) : tab,
          ),
        });
        optionsRef.current.onDefinitionLoaded?.(definition);
      } catch (error) {
        if (intent !== intentRef.current) return;
        optionsRef.current.onLoadError(error, 'initial');
      }
    },
    [commit, nextTabId],
  );

  const removeRequestTabs = useCallback(
    (requestId: string) => {
      const current = stateRef.current as TabsState;
      const result = removeTabsForRequestState(current, requestId, () =>
        createBlankTab(nextTabId(), null),
      );
      if (!result.closed) return false;
      intentRef.current += 1;
      commit(result.state);
      return true;
    },
    [commit, nextTabId],
  );

  const snapshotRequestTabs = useCallback(
    (requestId: string): RenameSnapshot[] =>
      snapshotRenameTabs((stateRef.current as TabsState).tabs, requestId),
    [],
  );

  const applyRenameToTabs = useCallback(
    (requestId: string, saved: RequestDefinition, snapshots: RenameSnapshot[]) => {
      const current = stateRef.current as TabsState;
      const result = applyRenameToTabsState(current.tabs, requestId, saved, snapshots);
      if (result.changed) commit({ ...current, tabs: result.tabs });
    },
    [commit],
  );

  const clearAuthRefForAll = useCallback(
    (authId: string): boolean => {
      const current = stateRef.current as TabsState;
      let changed = false;
      const tabs = current.tabs.map((tab) => {
        const next = clearTabAuthRef(tab, authId);
        if (next !== tab) changed = true;
        return next;
      });
      if (changed) commit({ ...current, tabs });
      return changed;
    },
    [commit],
  );

  const clearPlacementForCollection = useCallback(
    (collectionId: string) => {
      const current = stateRef.current as TabsState;
      let changed = false;
      const tabs = current.tabs.map((tab) => {
        if (tab.placement === null || tab.placement.collectionId !== collectionId) return tab;
        changed = true;
        return { ...tab, placement: null };
      });
      if (changed) commit({ ...current, tabs });
    },
    [commit],
  );

  const tabsForRequest = useCallback(
    (requestId: string): TabState[] =>
      (stateRef.current as TabsState).tabs.filter((tab) => tab.requestId === requestId),
    [],
  );

  const anyTabForRequestDirtyOrSaving = useCallback(
    (requestId: string): boolean =>
      tabsForRequest(requestId).some((tab) => tab.dirty || tab.saving),
    [tabsForRequest],
  );

  const runningTabForRequest = useCallback(
    (requestId: string): boolean => tabsForRequest(requestId).some((tab) => tabRunning(tab)),
    [tabsForRequest],
  );

  const markClosing = useCallback(
    (tabId: string, closing: boolean) => {
      updateTab(tabId, (tab) => (tab.closing === closing ? tab : { ...tab, closing }));
    },
    [updateTab],
  );

  const fileOrigin = useTabFileOrigin({ getActive, updateTab });

  const activeSetters = useTabSetters(updateActiveTab);

  const activeTab = useMemo(
    () => state.tabs.find((tab) => tab.id === state.activeTabId) ?? state.tabs[0],
    [state],
  );

  return {
    tabs: state.tabs,
    activeTabId: state.activeTabId,
    activeTab,
    stateRef,
    getState,
    getTab,
    getActive,
    updateTab,
    updateActiveTab,
    activateTab,
    invalidatePendingOpen,
    openRequest,
    reloadTab,
    resetForWorkspace,
    newBlankTab,
    requestCloseTab,
    closeTabNow,
    removeRequestTabs,
    snapshotRequestTabs,
    applyRenameToTabs,
    clearAuthRefForAll,
    clearPlacementForCollection,
    tabsForRequest,
    anyTabForRequestDirtyOrSaving,
    runningTabForRequest,
    markClosing,
    ...fileOrigin,
    editActiveDraft: activeSetters.editActiveDraft,
    switchActiveBodyKind: activeSetters.switchActiveBodyKind,
    setters: activeSetters.setters,
  };
}

export type TabsController = ReturnType<typeof useTabsController>;
