export { RequestTabs, type RequestTabsHandle } from './RequestTabs';
export { updateWorkspaceRequestSummary } from './tabWorkspaceSummary';
export {
  reportTabLoadError,
  reportTabReloadSuccess,
  TAB_RELOAD_DISMISS_KEYS,
} from './tabNotifications';
export {
  activateTabState,
  applyDraftEdit,
  applyLoadSuccess,
  applyRenameSuccess,
  applySaveSuccess,
  clearTabAuthRef,
  closeTabState,
  createBlankTab,
  createTabFromDefinition,
  findOpenTabByRequestId,
  findTab,
  isPristineBlankTab,
  isTabTerminal,
  needsCloseConfirm,
  nextTabLoadSeq,
  nextTabSaveSeq,
  removeTabsForRequestState,
  resetTabsState,
  setTabEditorTab,
  setTabExecution,
  setTabResponseTab,
  setTabResponseView,
  switchTabBodyKind,
  tabDisplayTitle,
  tabRunning,
  updateViewerPatch,
  withTabExecuteRejection,
  withTabExecuteResponse,
  withTabExecutionEvent,
} from './tabModel';
export type {
  FileWriteOrigin,
  RenameSnapshot,
  TabConfirmTarget,
  TabState,
  TabsState,
  TabViewerState,
} from './types';
export { useTabConfirm } from './useTabConfirm';
export { useTabExecution } from './useTabExecution';
export { type ReloadTarget, useTabSave } from './useTabSave';
export {
  type CloseRequestResult,
  type TabsController,
  type TabsControllerOptions,
  useTabsController,
} from './useTabsController';
