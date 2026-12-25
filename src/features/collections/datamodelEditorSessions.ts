import type { ApiError, DataModelDto } from '../../contract/generated';
import { type DataModelEditorDraft, draftFromModel, draftsEqual } from './datamodelEditorModel';

export type DataModelLoadStatus = 'loading' | 'ready' | 'error';

export interface DataModelEditorSession {
  tabId: string;
  collectionId: string;
  datamodelId: string;
  loadStatus: DataModelLoadStatus;
  loadError: ApiError | null;
  baseline: DataModelDto | null;
  draft: DataModelEditorDraft | null;
  dirty: boolean;
  saving: boolean;
  saveError: ApiError | null;
  conflict: boolean;
  loadSeq: number;
}

const sessions = new Map<string, DataModelEditorSession>();
const listeners = new Set<() => void>();

function emit(): void {
  for (const listener of listeners) listener();
}

export function subscribeDataModelSessions(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function getDataModelSession(tabId: string): DataModelEditorSession | undefined {
  return sessions.get(tabId);
}

export function putDataModelSession(session: DataModelEditorSession): void {
  sessions.set(session.tabId, session);
  emit();
}

export function dropDataModelSession(tabId: string): void {
  if (!sessions.delete(tabId)) return;
  emit();
}

export function dropDataModelSessionsExcept(alive: Set<string>): void {
  let changed = false;
  for (const tabId of sessions.keys()) {
    if (!alive.has(tabId)) {
      sessions.delete(tabId);
      changed = true;
    }
  }
  if (changed) emit();
}

export function createLoadingSession(
  tabId: string,
  collectionId: string,
  datamodelId: string,
): DataModelEditorSession {
  return {
    tabId,
    collectionId,
    datamodelId,
    loadStatus: 'loading',
    loadError: null,
    baseline: null,
    draft: null,
    dirty: false,
    saving: false,
    saveError: null,
    conflict: false,
    loadSeq: 0,
  };
}

export function sessionFromModel(
  current: DataModelEditorSession,
  model: DataModelDto,
): DataModelEditorSession {
  const draft = draftFromModel(model);
  return {
    ...current,
    loadStatus: 'ready',
    loadError: null,
    baseline: model,
    draft,
    dirty: false,
    saving: false,
    saveError: null,
    conflict: false,
  };
}

export function withDraft(
  current: DataModelEditorSession,
  draft: DataModelEditorDraft,
): DataModelEditorSession {
  const baselineDraft = current.baseline === null ? draft : draftFromModel(current.baseline);
  return {
    ...current,
    draft,
    dirty: !draftsEqual(draft, baselineDraft),
    saveError: current.conflict ? current.saveError : null,
  };
}

export function resetDataModelEditorSessionsForTests(): void {
  sessions.clear();
  emit();
}
