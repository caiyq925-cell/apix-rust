import {
  type CachedBodyDraft,
  type EditorTab,
  type IndependentBodyKind,
  isIndependentBodyKind,
  type ResponseTab,
} from '../../appModel';
import type { RequestDefinition, RequestDraft, RequestPlacement } from '../../contract/generated';
import type { ResponseView } from '../../responseFormat';
import { blankDraft, draftFromDefinition, isActiveExecution } from '../../workbench';
import {
  blankViewer,
  type RenameSnapshot,
  type TabState,
  type TabsState,
  type TabViewerState,
} from './types';

export function createBlankTab(id: string, placement: RequestPlacement | null): TabState {
  return {
    id,
    requestId: null,
    placement,
    draft: blankDraft(),
    dirty: false,
    saving: false,
    pristine: true,
    loadSeq: 0,
    saveSeq: 0,
    contentVersion: 0,
    contextEpoch: 0,
    editorTab: 'headers',
    bodyCache: {},
    responseTab: 'body',
    responseView: 'raw',
    viewer: blankViewer(),
    execution: null,
    closing: false,
    historyDetail: null,
    historyDetailSeq: 0,
    exampleResponseView: null,
    pendingExampleConfirm: null,
  };
}

export function createTabFromDefinition(id: string, definition: RequestDefinition): TabState {
  return applyLoadSuccess(createBlankTab(id, null), definition);
}

export function isPristineBlankTab(tab: TabState | null | undefined): boolean {
  return (
    tab?.pristine === true &&
    tab.requestId === null &&
    !tab.dirty &&
    !tab.saving &&
    !tab.closing &&
    tab.execution === null &&
    tab.historyDetail === null &&
    tab.exampleResponseView === null &&
    tab.pendingExampleConfirm === null
  );
}

export function tabRunning(tab: TabState): boolean {
  return isActiveExecution(tab.execution);
}

export function needsCloseConfirm(tab: TabState): boolean {
  return tab.dirty || tab.saving || tabRunning(tab);
}

export function tabDisplayTitle(tab: TabState, fallback: string): string {
  const url = tab.draft.url.trim();
  if (url.length > 0) return url;
  const name = (tab.draft.name ?? '').trim();
  return name.length > 0 ? name : fallback;
}

export function findTab(tabs: TabState[], tabId: string): TabState | null {
  return tabs.find((tab) => tab.id === tabId) ?? null;
}

export function findOpenTabByRequestId(tabs: TabState[], requestId: string): TabState | null {
  return tabs.find((tab) => tab.requestId === requestId && !tab.closing) ?? null;
}

export function activateTabState(state: TabsState, tabId: string): TabsState {
  if (state.activeTabId === tabId || !state.tabs.some((tab) => tab.id === tabId)) return state;
  return { ...state, activeTabId: tabId };
}

export interface CloseTabResult {
  state: TabsState;
  closed: boolean;
  wasActive: boolean;
}

/**
 * Removes a tab and picks the fallback active tab: the nearest tab to the right, otherwise the
 * nearest to the left, otherwise the supplied pristine blank tab. Closing an inactive tab keeps
 * the current active tab.
 */
export function closeTabState(
  state: TabsState,
  tabId: string,
  makeBlankTab: () => TabState,
): CloseTabResult {
  const index = state.tabs.findIndex((tab) => tab.id === tabId);
  if (index < 0) return { state, closed: false, wasActive: false };
  const remaining = state.tabs.filter((tab) => tab.id !== tabId);
  if (remaining.length === 0) {
    const blank = makeBlankTab();
    return {
      state: { tabs: [blank], activeTabId: blank.id },
      closed: true,
      wasActive: true,
    };
  }
  const wasActive = state.activeTabId === tabId;
  if (!wasActive) {
    return { state: { tabs: remaining, activeTabId: state.activeTabId }, closed: true, wasActive };
  }
  const right = state.tabs[index + 1];
  const left = state.tabs[index - 1];
  const nextActive = right !== undefined ? right.id : (left?.id ?? remaining[0].id);
  return {
    state: { tabs: remaining, activeTabId: nextActive },
    closed: true,
    wasActive,
  };
}

/** Removes every tab bound to a deleted request; falls back like a close. */
export function removeTabsForRequestState(
  state: TabsState,
  requestId: string,
  makeBlankTab: () => TabState,
): CloseTabResult {
  const matches = state.tabs.filter((tab) => tab.requestId === requestId);
  if (matches.length === 0) return { state, closed: false, wasActive: false };
  const activeRemoved = matches.some((tab) => tab.id === state.activeTabId);
  const remaining = state.tabs.filter((tab) => tab.requestId !== requestId);
  if (remaining.length === 0) {
    const blank = makeBlankTab();
    return {
      state: { tabs: [blank], activeTabId: blank.id },
      closed: true,
      wasActive: activeRemoved,
    };
  }
  if (!activeRemoved) {
    return {
      state: { tabs: remaining, activeTabId: state.activeTabId },
      closed: true,
      wasActive: false,
    };
  }
  const activeIndex = state.tabs.findIndex((tab) => tab.id === state.activeTabId);
  const right = state.tabs.slice(activeIndex + 1).find((tab) => tab.requestId !== requestId);
  const left = [...state.tabs]
    .slice(0, activeIndex)
    .reverse()
    .find((tab) => tab.requestId !== requestId);
  const nextActive = right?.id ?? left?.id ?? remaining[0].id;
  return { state: { tabs: remaining, activeTabId: nextActive }, closed: true, wasActive: true };
}

export function resetTabsState(blankTab: TabState): TabsState {
  return { tabs: [blankTab], activeTabId: blankTab.id };
}

/** Applies a loaded request definition: bumps generations and clears per-tab response context. */
export function applyLoadSuccess(tab: TabState, definition: RequestDefinition): TabState {
  return {
    ...tab,
    requestId: definition.id,
    placement: null,
    draft: draftFromDefinition(definition),
    dirty: false,
    pristine: false,
    contentVersion: tab.contentVersion + 1,
    contextEpoch: tab.contextEpoch + 1,
    bodyCache: {},
    responseView: 'raw',
    viewer: blankViewer(),
    execution: null,
    closing: false,
    historyDetail: null,
    historyDetailSeq: tab.historyDetailSeq + 1,
    exampleResponseView: null,
    pendingExampleConfirm: null,
  };
}

export function nextTabLoadSeq(tab: TabState): TabState {
  return { ...tab, loadSeq: tab.loadSeq + 1 };
}

export function nextTabSaveSeq(tab: TabState): TabState {
  return { ...tab, saveSeq: tab.saveSeq + 1, saving: true };
}

export function applyDraftEdit(
  tab: TabState,
  update: (current: RequestDraft) => RequestDraft,
): TabState {
  return {
    ...tab,
    draft: update(tab.draft),
    dirty: true,
    pristine: false,
    contentVersion: tab.contentVersion + 1,
  };
}

export function switchTabBodyKind(tab: TabState, nextKind: RequestDraft['bodyKind']): TabState {
  if (tab.draft.bodyKind === nextKind) return tab;
  const nextCache: Partial<Record<IndependentBodyKind, CachedBodyDraft>> = { ...tab.bodyCache };
  if (isIndependentBodyKind(tab.draft.bodyKind)) {
    nextCache[tab.draft.bodyKind] = {
      body: tab.draft.body,
      fileName: tab.draft.bodyKind === 'binary' ? tab.draft.bodyFileName : null,
    };
  }
  let nextBody = '';
  let nextFileName: string | null = null;
  if (isIndependentBodyKind(nextKind)) {
    const cached = nextCache[nextKind];
    nextBody = cached?.body ?? '';
    nextFileName = nextKind === 'binary' ? (cached?.fileName ?? null) : null;
  }
  return {
    ...tab,
    bodyCache: nextCache,
    draft: {
      ...tab.draft,
      bodyKind: nextKind,
      body: nextBody,
      bodyFileName: nextFileName,
    },
    dirty: true,
    pristine: false,
    contentVersion: tab.contentVersion + 1,
  };
}

export function setTabEditorTab(tab: TabState, editorTab: EditorTab): TabState {
  return tab.editorTab === editorTab ? tab : { ...tab, editorTab };
}

export function setTabResponseTab(tab: TabState, responseTab: ResponseTab): TabState {
  return tab.responseTab === responseTab ? tab : { ...tab, responseTab };
}

export function setTabResponseView(tab: TabState, responseView: ResponseView): TabState {
  return tab.responseView === responseView ? tab : { ...tab, responseView };
}

export function updateViewerPatch(tab: TabState, patch: Partial<TabViewerState>): TabState {
  return { ...tab, viewer: { ...tab.viewer, ...patch } };
}

export function applySaveSuccess(
  tab: TabState,
  saved: RequestDefinition,
  contentVersionAtStart: number,
  placementAtStart: RequestPlacement | null,
): TabState {
  const next: TabState = {
    ...tab,
    requestId: saved.id,
    placement: placementAtStart !== null ? null : tab.placement,
  };
  if (tab.contentVersion === contentVersionAtStart) {
    return {
      ...next,
      draft: draftFromDefinition(saved),
      dirty: false,
      contentVersion: tab.contentVersion + 1,
    };
  }
  return {
    ...next,
    draft: {
      ...tab.draft,
      id: saved.id,
      baseRevision: saved.revision,
    },
  };
}

/** Rename sync: clean tabs replace their draft; dirty tabs only advance name/baseRevision. */
export function applyRenameSuccess(
  tab: TabState,
  saved: RequestDefinition,
  wasCleanAtStart: boolean,
  contentVersionAtStart: number,
): TabState {
  if (wasCleanAtStart && tab.contentVersion === contentVersionAtStart) {
    return {
      ...tab,
      draft: draftFromDefinition(saved),
      dirty: false,
      contentVersion: tab.contentVersion + 1,
    };
  }
  return {
    ...tab,
    draft: {
      ...tab.draft,
      name: saved.name ?? undefined,
      baseRevision: saved.revision,
    },
  };
}

export function clearTabAuthRef(tab: TabState, authId: string): TabState {
  if (tab.draft.authRef !== authId) return tab;
  return {
    ...tab,
    draft: { ...tab.draft, authRef: null, authMode: 'none' },
    dirty: true,
    pristine: false,
    contentVersion: tab.contentVersion + 1,
  };
}

export {
  isTabTerminal,
  newTabExecution,
  setTabExecution,
  withTabBeginCancel,
  withTabCancelError,
  withTabCancelIntent,
  withTabCancelResult,
  withTabExecuteRejection,
  withTabExecuteResponse,
  withTabExecutionEvent,
} from './tabExecutionModel';

export function snapshotRenameTabs(tabs: TabState[], requestId: string): RenameSnapshot[] {
  return tabs
    .filter((tab) => tab.requestId === requestId)
    .map((tab) => ({
      tabId: tab.id,
      wasCleanAtStart: !tab.dirty,
      contentVersionAtStart: tab.contentVersion,
      contextEpochAtStart: tab.contextEpoch,
    }));
}

export function applyRenameToTabsState(
  tabs: TabState[],
  requestId: string,
  saved: RequestDefinition,
  snapshots: RenameSnapshot[],
): { tabs: TabState[]; changed: boolean } {
  const byId = new Map(snapshots.map((snapshot) => [snapshot.tabId, snapshot]));
  let changed = false;
  const nextTabs = tabs.map((tab) => {
    if (tab.requestId !== requestId) return tab;
    const snapshot = byId.get(tab.id);
    if (snapshot === undefined || tab.contextEpoch !== snapshot.contextEpochAtStart) return tab;
    const next = applyRenameSuccess(
      tab,
      saved,
      snapshot.wasCleanAtStart,
      snapshot.contentVersionAtStart,
    );
    if (next !== tab) changed = true;
    return next;
  });
  return { tabs: nextTabs, changed };
}
