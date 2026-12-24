import type {
  ApiError,
  BodySlice,
  EnvironmentVariable,
  HealthResponse,
  HistoryItem,
  RequestDraft,
  SavedExampleRequest,
  SavedExampleResponse,
  SavedExampleSummary,
} from './contract/generated';

export type HealthState =
  | { state: 'checking' }
  | { state: 'ready'; value: HealthResponse }
  | { state: 'unavailable' }
  | { state: 'failed' };

export type Theme = 'dark' | 'light' | 'system';
export type EditorTab = 'params' | 'headers' | 'body' | 'network';
export type ResponseTab = 'body' | 'headers' | 'tps' | 'cookies';
export type IndependentBodyKind = 'json' | 'raw' | 'xml' | 'graphql' | 'binary';
export interface CachedBodyDraft {
  body: string;
  fileName: string | null;
}

export function isIndependentBodyKind(kind: RequestDraft['bodyKind']): kind is IndependentBodyKind {
  return (
    kind === 'json' || kind === 'raw' || kind === 'xml' || kind === 'graphql' || kind === 'binary'
  );
}
export type ActiveModule = 'request' | 'history';
export type RequestLoadSource = 'selection' | 'initial' | 'reload';

export interface HistoryDetail {
  item: HistoryItem;
  loading: boolean;
  bodyText: string;
  slice: BodySlice | null;
  error: ApiError | null;
}

export interface EnvironmentDraftState {
  environmentId: string;
  name: string;
  variables: EnvironmentVariable[];
  baseRevision: string;
}

export const SPLIT_RATIO_STORAGE_KEY = 'apix.workbench.splitRatio';
export const EXAMPLE_DETAIL_FALLBACK_BATCH = 8;
export const DEFAULT_SPLIT_RATIO = 0.48;
export const MIN_SPLIT_RATIO = 0.22;
export const MAX_SPLIT_RATIO = 0.68;

export function clampSplitRatio(value: number): number {
  return Math.min(MAX_SPLIT_RATIO, Math.max(MIN_SPLIT_RATIO, value));
}

export function loadSplitRatio(): number {
  try {
    if (typeof window === 'undefined') return DEFAULT_SPLIT_RATIO;
    const raw = window.localStorage.getItem(SPLIT_RATIO_STORAGE_KEY);
    if (raw === null) return DEFAULT_SPLIT_RATIO;
    const parsed = Number(raw);
    return Number.isFinite(parsed) && parsed >= MIN_SPLIT_RATIO && parsed <= MAX_SPLIT_RATIO
      ? parsed
      : DEFAULT_SPLIT_RATIO;
  } catch {
    return DEFAULT_SPLIT_RATIO;
  }
}

export function persistSplitRatio(value: number): void {
  try {
    if (typeof window === 'undefined') return;
    window.localStorage.setItem(SPLIT_RATIO_STORAGE_KEY, value.toFixed(4));
  } catch {
    // Storage may be unavailable in restricted WebView contexts; dragging still works.
  }
}

export type TreeSelection = { collectionId: string; folderId: string | null };
export type TreeMenuState = {
  kind: 'collection' | 'folder' | 'request';
  id: string;
  collectionId: string;
  parentFolderId: string | null;
  name: string;
};
export type RenameTarget = {
  kind: 'collection' | 'folder' | 'request';
  id: string;
  collectionId: string;
  parentFolderId: string | null;
  name: string;
};
export type TreeDialogState =
  | { kind: 'new-collection' }
  | { kind: 'new-folder'; collectionId: string; parentFolderId: string | null }
  | {
      kind: 'move';
      collectionId: string;
      nodeKind: 'folder' | 'request';
      nodeId: string;
      label: string;
    };
export interface TreeConfirmTarget {
  collectionId: string;
  requestId: string;
  name: string;
  unsaved: boolean;
}

export type ExampleDialogState =
  | { kind: 'create' }
  | { kind: 'createWithResponse' }
  | { kind: 'rename'; example: SavedExampleSummary };

export interface ExampleConfirmState {
  kind: 'delete' | 'load' | 'overwriteResponse';
  example: SavedExampleSummary;
  requestId: string;
}

export interface ExampleResponseView {
  requestId: string;
  exampleId: string;
  name: string;
  response: SavedExampleResponse;
}

export interface ExampleDetail {
  revision: string;
  request: SavedExampleRequest;
}
