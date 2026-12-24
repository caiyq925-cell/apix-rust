import { useCallback } from 'react';
import type { EditorTab, ResponseTab } from '../../appModel';
import type { RequestPlacement } from '../../contract/generated';
import type { ResponseView } from '../../responseFormat';
import {
  applyDraftEdit,
  setTabEditorTab,
  setTabExecution,
  setTabResponseTab,
  setTabResponseView,
  switchTabBodyKind,
  updateViewerPatch,
} from './tabModel';
import type { TabState, TabViewerState } from './types';

type RequestDraftLike = TabState['draft'];

function resolveValue<T>(action: T | ((current: T) => T), current: T): T {
  return typeof action === 'function' ? (action as (value: T) => T)(current) : action;
}

/**
 * Synchronous UI setters bound to the active tab. Async callbacks must use tabId-targeted
 * controller APIs instead of these setters.
 */
export function useTabSetters(updateActiveTab: (updater: (tab: TabState) => TabState) => void) {
  const editActiveDraft = useCallback(
    (update: (current: RequestDraftLike) => RequestDraftLike) => {
      updateActiveTab((tab) => applyDraftEdit(tab, update));
    },
    [updateActiveTab],
  );

  const switchActiveBodyKind = useCallback(
    (nextKind: RequestDraftLike['bodyKind']) => {
      updateActiveTab((tab) => switchTabBodyKind(tab, nextKind));
    },
    [updateActiveTab],
  );

  const setDraft = useCallback(
    (action: RequestDraftLike | ((current: RequestDraftLike) => RequestDraftLike)) => {
      updateActiveTab((tab) => ({
        ...tab,
        draft: typeof action === 'function' ? action(tab.draft) : action,
        pristine: false,
      }));
    },
    [updateActiveTab],
  );
  const setDirty = useCallback(
    (value: boolean) => updateActiveTab((tab) => ({ ...tab, dirty: value })),
    [updateActiveTab],
  );
  const setPendingPlacement = useCallback(
    (
      action:
        | RequestPlacement
        | null
        | ((current: RequestPlacement | null) => RequestPlacement | null),
    ) => {
      updateActiveTab((tab) => ({
        ...tab,
        placement: typeof action === 'function' ? action(tab.placement) : action,
      }));
    },
    [updateActiveTab],
  );
  const setEditorTab = useCallback(
    (next: EditorTab) => updateActiveTab((tab) => setTabEditorTab(tab, next)),
    [updateActiveTab],
  );
  const setResponseTab = useCallback(
    (next: ResponseTab) => updateActiveTab((tab) => setTabResponseTab(tab, next)),
    [updateActiveTab],
  );
  const setResponseView = useCallback(
    (next: ResponseView) => updateActiveTab((tab) => setTabResponseView(tab, next)),
    [updateActiveTab],
  );
  const setExecution = useCallback(
    (next: TabState['execution']) => updateActiveTab((tab) => setTabExecution(tab, next)),
    [updateActiveTab],
  );
  const setHistoryDetail = useCallback(
    (
      action:
        | TabState['historyDetail']
        | ((current: TabState['historyDetail']) => TabState['historyDetail']),
    ) => {
      updateActiveTab((tab) => ({
        ...tab,
        historyDetail: typeof action === 'function' ? action(tab.historyDetail) : action,
      }));
    },
    [updateActiveTab],
  );
  const setExampleResponseView = useCallback(
    (
      action:
        | TabState['exampleResponseView']
        | ((current: TabState['exampleResponseView']) => TabState['exampleResponseView']),
    ) => {
      updateActiveTab((tab) => ({
        ...tab,
        exampleResponseView:
          typeof action === 'function' ? action(tab.exampleResponseView) : action,
      }));
    },
    [updateActiveTab],
  );
  const setPendingExampleConfirm = useCallback(
    (
      action:
        | TabState['pendingExampleConfirm']
        | ((current: TabState['pendingExampleConfirm']) => TabState['pendingExampleConfirm']),
    ) => {
      updateActiveTab((tab) => ({
        ...tab,
        pendingExampleConfirm:
          typeof action === 'function' ? action(tab.pendingExampleConfirm) : action,
      }));
    },
    [updateActiveTab],
  );
  const patchViewer = useCallback(
    (patch: Partial<TabViewerState>) => updateActiveTab((tab) => updateViewerPatch(tab, patch)),
    [updateActiveTab],
  );
  const setViewerField = useCallback(
    <K extends keyof TabViewerState>(key: K, value: TabViewerState[K]) =>
      updateActiveTab((tab) =>
        tab.viewer[key] === value ? tab : { ...tab, viewer: { ...tab.viewer, [key]: value } },
      ),
    [updateActiveTab],
  );
  const setShowPreview = useCallback(
    (action: boolean | ((current: boolean) => boolean)) =>
      updateActiveTab((tab) =>
        updateViewerPatch(tab, { showPreview: resolveValue(action, tab.viewer.showPreview) }),
      ),
    [updateActiveTab],
  );
  const setBodySearch = useCallback(
    (action: string | ((current: string) => string)) =>
      updateActiveTab((tab) =>
        updateViewerPatch(tab, { bodySearch: resolveValue(action, tab.viewer.bodySearch) }),
      ),
    [updateActiveTab],
  );
  const setBodySearchIndex = useCallback(
    (action: number | ((current: number) => number)) =>
      updateActiveTab((tab) =>
        updateViewerPatch(tab, {
          bodySearchIndex: resolveValue(action, tab.viewer.bodySearchIndex),
        }),
      ),
    [updateActiveTab],
  );
  const setBodyFilter = useCallback(
    (action: string | ((current: string) => string)) =>
      updateActiveTab((tab) =>
        updateViewerPatch(tab, { bodyFilter: resolveValue(action, tab.viewer.bodyFilter) }),
      ),
    [updateActiveTab],
  );
  const setWrapBody = useCallback(
    (action: boolean | ((current: boolean) => boolean)) =>
      updateActiveTab((tab) =>
        updateViewerPatch(tab, { wrapBody: resolveValue(action, tab.viewer.wrapBody) }),
      ),
    [updateActiveTab],
  );

  return {
    editActiveDraft,
    switchActiveBodyKind,
    setters: {
      setDraft,
      setDirty,
      setPendingPlacement,
      setEditorTab,
      setResponseTab,
      setResponseView,
      setExecution,
      setHistoryDetail,
      setExampleResponseView,
      setPendingExampleConfirm,
      patchViewer,
      setViewerField,
      setShowPreview,
      setBodySearch,
      setBodySearchIndex,
      setBodyFilter,
      setWrapBody,
    },
  };
}
