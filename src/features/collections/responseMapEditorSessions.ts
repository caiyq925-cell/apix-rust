import type { ApiError, EndpointResponseMapDto } from '../../contract/generated';
import { draftFromMap, draftsEqual, type ResponseMapEditorDraft } from './responseMapEditorModel';

export type ResponseMapLoadStatus = 'loading' | 'unbound' | 'ready' | 'error';

export interface ResponseMapEditorSession {
  tabId: string;
  collectionId: string;
  endpointId: string;
  loadStatus: ResponseMapLoadStatus;
  loadError: ApiError | null;
  baseline: EndpointResponseMapDto | null;
  draft: ResponseMapEditorDraft | null;
  dirty: boolean;
  saving: boolean;
  saveError: ApiError | null;
  conflict: boolean;
  loadSeq: number;
}

const sessions = new Map<string, ResponseMapEditorSession>();
const listeners = new Set<() => void>();

function emit(): void {
  for (const listener of listeners) listener();
}

export function subscribeResponseMapSessions(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function getResponseMapSession(tabId: string): ResponseMapEditorSession | undefined {
  return sessions.get(tabId);
}

export function putResponseMapSession(session: ResponseMapEditorSession): void {
  sessions.set(session.tabId, session);
  emit();
}

export function dropResponseMapSession(tabId: string): void {
  if (!sessions.delete(tabId)) return;
  emit();
}

export function createLoadingSession(
  tabId: string,
  collectionId: string,
  endpointId: string,
): ResponseMapEditorSession {
  return {
    tabId,
    collectionId,
    endpointId,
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

export function sessionFromMap(
  current: ResponseMapEditorSession,
  map: EndpointResponseMapDto,
): ResponseMapEditorSession {
  const draft = draftFromMap(map);
  return {
    ...current,
    loadStatus: 'ready',
    loadError: null,
    baseline: map,
    draft,
    dirty: false,
    saving: false,
    saveError: null,
    conflict: false,
  };
}

export function sessionUnbound(current: ResponseMapEditorSession): ResponseMapEditorSession {
  return {
    ...current,
    loadStatus: 'unbound',
    loadError: null,
    baseline: null,
    draft: null,
    dirty: false,
    saving: false,
    saveError: null,
    conflict: false,
  };
}

export function withDraft(
  current: ResponseMapEditorSession,
  draft: ResponseMapEditorDraft,
): ResponseMapEditorSession {
  const baselineDraft = current.baseline === null ? draft : draftFromMap(current.baseline);
  return {
    ...current,
    draft,
    dirty: !draftsEqual(draft, baselineDraft),
    saveError: current.conflict ? current.saveError : null,
  };
}

export function resetResponseMapEditorSessionsForTests(): void {
  sessions.clear();
  emit();
}
