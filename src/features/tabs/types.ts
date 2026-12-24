import type {
  CachedBodyDraft,
  EditorTab,
  ExampleConfirmState,
  ExampleResponseView,
  HistoryDetail,
  IndependentBodyKind,
  ResponseTab,
} from '../../appModel';
import type { RequestDraft, RequestPlacement } from '../../contract/generated';
import type { ResponseView } from '../../responseFormat';
import type { ExecutionState } from '../../workbench';

export interface TabViewerState {
  showPreview: boolean;
  bodySearch: string;
  bodySearchIndex: number;
  bodyFilter: string;
  wrapBody: boolean;
}

/** Complete visible and async context owned by one request tab (session memory only). */
export interface TabState {
  id: string;
  requestId: string | null;
  placement: RequestPlacement | null;
  draft: RequestDraft;
  dirty: boolean;
  saving: boolean;
  pristine: boolean;
  loadSeq: number;
  saveSeq: number;
  contentVersion: number;
  contextEpoch: number;
  editorTab: EditorTab;
  bodyCache: Partial<Record<IndependentBodyKind, CachedBodyDraft>>;
  responseTab: ResponseTab;
  responseView: ResponseView;
  viewer: TabViewerState;
  execution: ExecutionState | null;
  closing: boolean;
  historyDetail: HistoryDetail | null;
  historyDetailSeq: number;
  exampleResponseView: ExampleResponseView | null;
  pendingExampleConfirm: ExampleConfirmState | null;
}

export interface TabsState {
  tabs: TabState[];
  activeTabId: string;
}

export interface FileWriteOrigin {
  tabId: string;
  contextEpoch: number;
  bodyKind: TabState['draft']['bodyKind'];
  multipartRow: TabState['draft']['multipartFields'][number] | null;
}

export interface RenameSnapshot {
  tabId: string;
  wasCleanAtStart: boolean;
  contentVersionAtStart: number;
  contextEpochAtStart: number;
}

export type TabConfirmTarget =
  | { kind: 'close-tab'; tabId: string; title: string; dirty: boolean; running: boolean }
  | { kind: 'refresh-workspace'; dirtyCount: number; runningCount: number };

export function blankViewer(): TabViewerState {
  return {
    showPreview: false,
    bodySearch: '',
    bodySearchIndex: 0,
    bodyFilter: '',
    wrapBody: false,
  };
}
