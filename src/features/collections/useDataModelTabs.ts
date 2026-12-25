import { useCallback, useEffect, useRef, useState } from 'react';
import type { TabsController } from '../tabs';
import { dropDataModelSessionsExcept } from './datamodelEditorSessions';
import { registerDataModelTabs } from './datamodelWorkspaceBus';

export interface DataModelTabRef {
  collectionId: string;
  datamodelId: string;
  name: string;
}

/** Maps blank request tabs to DataModel editor targets. */
export function useDataModelTabs(tabs: TabsController) {
  const [datamodelTabs, setDatamodelTabs] = useState<Record<string, DataModelTabRef>>({});
  const datamodelTabsRef = useRef(datamodelTabs);
  datamodelTabsRef.current = datamodelTabs;
  const tabsRef = useRef(tabs);
  tabsRef.current = tabs;

  useEffect(() => {
    const alive = new Set(tabs.tabs.filter((tab) => !tab.closing).map((tab) => tab.id));
    const current = datamodelTabsRef.current;
    const keys = Object.keys(current);
    dropDataModelSessionsExcept(alive);
    if (keys.every((key) => alive.has(key))) return;
    const next = { ...current };
    for (const key of keys) {
      if (!alive.has(key)) delete next[key];
    }
    datamodelTabsRef.current = next;
    setDatamodelTabs(next);
  }, [tabs.tabs]);

  const activeDataModelTab = datamodelTabs[tabs.activeTabId] ?? null;

  const openDataModel = useCallback(
    (collectionId: string, datamodel: { id: string; name: string }) => {
      const controller = tabsRef.current;
      const existing = Object.entries(datamodelTabsRef.current).find(
        ([, entry]) => entry.collectionId === collectionId && entry.datamodelId === datamodel.id,
      );
      if (existing !== undefined) {
        controller.activateTab(existing[0]);
        return;
      }
      const tabId = controller.newBlankTab(null);
      controller.updateTab(tabId, (tab) => ({
        ...tab,
        draft: { ...tab.draft, method: 'GET', url: '', name: datamodel.name },
      }));
      const next = {
        ...datamodelTabsRef.current,
        [tabId]: { collectionId, datamodelId: datamodel.id, name: datamodel.name },
      };
      datamodelTabsRef.current = next;
      setDatamodelTabs(next);
    },
    [],
  );

  const closeDataModelTabs = useCallback((collectionId: string, datamodelId: string) => {
    const controller = tabsRef.current;
    const matches = Object.entries(datamodelTabsRef.current).filter(
      ([, entry]) => entry.collectionId === collectionId && entry.datamodelId === datamodelId,
    );
    if (matches.length === 0) return;
    for (const [tabId] of matches) controller.closeTabNow(tabId);
    const next = { ...datamodelTabsRef.current };
    for (const [tabId] of matches) delete next[tabId];
    datamodelTabsRef.current = next;
    setDatamodelTabs(next);
  }, []);

  const renameDataModelTab = useCallback((datamodelId: string, name: string, dirty: boolean) => {
    const controller = tabsRef.current;
    const matches = Object.entries(datamodelTabsRef.current).filter(
      ([, entry]) => entry.datamodelId === datamodelId,
    );
    if (matches.length === 0) return;
    const next = { ...datamodelTabsRef.current };
    for (const [tabId, entry] of matches) {
      next[tabId] = { ...entry, name };
      controller.updateTab(tabId, (tab) => {
        if (tab.dirty === dirty && tab.draft.name === name) return tab;
        return { ...tab, dirty, draft: { ...tab.draft, name } };
      });
    }
    datamodelTabsRef.current = next;
    setDatamodelTabs(next);
  }, []);

  useEffect(() => {
    return registerDataModelTabs({
      closeDataModel: closeDataModelTabs,
      renameDataModelTab,
    });
  }, [closeDataModelTabs, renameDataModelTab]);

  return { datamodelTabs, activeDataModelTab, openDataModel, closeDataModelTabs };
}
