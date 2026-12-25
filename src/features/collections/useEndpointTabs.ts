import { useCallback, useEffect, useRef, useState } from 'react';
import type { TabsController } from '../tabs';
import type { EndpointTabRef } from './endpointTreeModel';

/** Maps blank request tabs to endpoint targets and syncs removal when tabs close. */
export function useEndpointTabs(tabs: TabsController) {
  const [endpointTabs, setEndpointTabs] = useState<Record<string, EndpointTabRef>>({});
  const endpointTabsRef = useRef(endpointTabs);
  endpointTabsRef.current = endpointTabs;
  const tabsRef = useRef(tabs);
  tabsRef.current = tabs;

  useEffect(() => {
    const alive = new Set(tabs.tabs.filter((tab) => !tab.closing).map((tab) => tab.id));
    const current = endpointTabsRef.current;
    const keys = Object.keys(current);
    if (keys.every((key) => alive.has(key))) return;
    const next = { ...current };
    for (const key of keys) {
      if (!alive.has(key)) delete next[key];
    }
    endpointTabsRef.current = next;
    setEndpointTabs(next);
  }, [tabs.tabs]);

  const activeEndpointTab = endpointTabs[tabs.activeTabId] ?? null;

  const openEndpoint = useCallback(
    (collectionId: string, endpoint: { endpointId: string; name: string; method: string }) => {
      const controller = tabsRef.current;
      const existing = Object.entries(endpointTabsRef.current).find(
        ([, entry]) =>
          entry.collectionId === collectionId && entry.endpointId === endpoint.endpointId,
      );
      if (existing !== undefined) {
        controller.activateTab(existing[0]);
        return;
      }
      const tabId = controller.newBlankTab(null);
      controller.updateTab(tabId, (tab) => ({
        ...tab,
        draft: { ...tab.draft, method: endpoint.method, url: '', name: endpoint.name },
      }));
      const next = {
        ...endpointTabsRef.current,
        [tabId]: { collectionId, endpointId: endpoint.endpointId },
      };
      endpointTabsRef.current = next;
      setEndpointTabs(next);
    },
    [],
  );

  const closeEndpointTabs = useCallback((collectionId: string, endpointId: string) => {
    const controller = tabsRef.current;
    const matches = Object.entries(endpointTabsRef.current).filter(
      ([, entry]) => entry.collectionId === collectionId && entry.endpointId === endpointId,
    );
    if (matches.length === 0) return;
    for (const [tabId] of matches) controller.closeTabNow(tabId);
    const next = { ...endpointTabsRef.current };
    for (const [tabId] of matches) delete next[tabId];
    endpointTabsRef.current = next;
    setEndpointTabs(next);
  }, []);

  return { endpointTabs, activeEndpointTab, openEndpoint, closeEndpointTabs };
}
