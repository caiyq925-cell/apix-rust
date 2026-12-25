import { useCallback, useEffect, useRef, useState } from 'react';
import type {
  ApiError,
  EndpointDto,
  EndpointLoadResponse,
  WorkspaceOpenResponse,
} from '../../contract/generated';
import type { ToastDraft } from '../../toast';
import { toApiError } from '../../workbench';
import { desktopClient } from '../../contract/client';
import type { TabsController } from '../tabs';
import { cloneEndpoint, endpointsEqual } from './endpointEditorModel';

export type EndpointEditorMode = 'readonly' | 'edit';
export type EndpointLoadStatus = 'idle' | 'loading' | 'ready' | 'error';

export interface EndpointEditorSession {
  collectionId: string;
  endpointId: string;
  mode: EndpointEditorMode;
  loadStatus: EndpointLoadStatus;
  loadError: ApiError | null;
  baseline: EndpointLoadResponse | null;
  draft: EndpointDto | null;
  dirty: boolean;
  saving: boolean;
  saveError: ApiError | null;
  editSeq: number;
  loadSeq: number;
}

export interface EndpointEditorSessionsController {
  sessions: Record<string, EndpointEditorSession>;
  getSession: (tabId: string) => EndpointEditorSession | undefined;
  setMode: (
    tabId: string,
    collectionId: string,
    endpointId: string,
    mode: EndpointEditorMode,
  ) => void;
  reload: (tabId: string) => void;
  updateDraft: (tabId: string, updater: (draft: EndpointDto) => EndpointDto) => void;
  save: (tabId: string) => Promise<void>;
}

interface Options {
  tabs: TabsController;
  desktopReady: boolean;
  workspace: WorkspaceOpenResponse | null;
  pushToast: (toast: ToastDraft) => void;
  onWorkspaceChange: (view: WorkspaceOpenResponse) => void;
}

function createSession(collectionId: string, endpointId: string): EndpointEditorSession {
  return {
    collectionId,
    endpointId,
    mode: 'readonly',
    loadStatus: 'idle',
    loadError: null,
    baseline: null,
    draft: null,
    dirty: false,
    saving: false,
    saveError: null,
    editSeq: 0,
    loadSeq: 0,
  };
}

/** Per-tab endpoint editor sessions: draft survives tab switches and syncs tab dirty dots. */
export function useEndpointEditorSessions(options: Options): EndpointEditorSessionsController {
  const optionsRef = useRef(options);
  optionsRef.current = options;
  const [sessions, setSessions] = useState<Record<string, EndpointEditorSession>>({});
  const sessionsRef = useRef<Record<string, EndpointEditorSession>>(sessions);

  const commitSession = useCallback((tabId: string, next: EndpointEditorSession) => {
    sessionsRef.current = { ...sessionsRef.current, [tabId]: next };
    setSessions(sessionsRef.current);
  }, []);

  const syncTab = useCallback((tabId: string, draft: EndpointDto | null, dirty: boolean) => {
    const tabs = optionsRef.current.tabs;
    tabs.updateTab(tabId, (tab) => {
      const method =
        draft === null ? tab.draft.method : draft.operation.extension.method.toUpperCase();
      const name = draft === null ? tab.draft.name : draft.name;
      if (tab.dirty === dirty && tab.draft.method === method && tab.draft.name === name) {
        return tab;
      }
      return { ...tab, dirty, draft: { ...tab.draft, method, name, url: '' } };
    });
  }, []);

  useEffect(() => {
    const alive = new Set(options.tabs.tabs.map((tab) => tab.id));
    const keys = Object.keys(sessionsRef.current);
    if (keys.every((key) => alive.has(key))) return;
    const next = { ...sessionsRef.current };
    for (const key of keys) {
      if (!alive.has(key)) delete next[key];
    }
    sessionsRef.current = next;
    setSessions(next);
  }, [options.tabs.tabs]);

  const performLoad = useCallback(
    (tabId: string, collectionId: string, endpointId: string, announce: boolean) => {
      const base = sessionsRef.current[tabId] ?? createSession(collectionId, endpointId);
      const loadSeq = base.loadSeq + 1;
      commitSession(tabId, {
        ...base,
        collectionId,
        endpointId,
        loadStatus: 'loading',
        loadError: null,
        saveError: null,
        saving: false,
        loadSeq,
      });
      void desktopClient
        .endpointLoad({ collectionId, endpointId })
        .then((data) => {
          const current = sessionsRef.current[tabId];
          if (current === undefined || current.loadSeq !== loadSeq) return;
          const draft = cloneEndpoint(data.endpoint);
          commitSession(tabId, {
            ...current,
            loadStatus: 'ready',
            loadError: null,
            baseline: data,
            draft,
            dirty: false,
            saving: false,
            saveError: null,
            editSeq: current.editSeq + 1,
          });
          syncTab(tabId, draft, false);
          if (announce) {
            optionsRef.current.pushToast({
              key: 'reload',
              tone: 'success',
              message: { kind: 'plain', key: 'reloadedLatest' },
            });
          }
        })
        .catch((error: unknown) => {
          const current = sessionsRef.current[tabId];
          if (current === undefined || current.loadSeq !== loadSeq) return;
          commitSession(tabId, {
            ...current,
            loadStatus: 'error',
            loadError: toApiError(error),
            saving: false,
          });
        });
    },
    [commitSession, syncTab],
  );

  const setMode = useCallback(
    (tabId: string, collectionId: string, endpointId: string, mode: EndpointEditorMode) => {
      const existing = sessionsRef.current[tabId];
      const sameEndpoint =
        existing !== undefined &&
        existing.collectionId === collectionId &&
        existing.endpointId === endpointId;
      const base = sameEndpoint ? existing : createSession(collectionId, endpointId);
      if (sameEndpoint && base.mode === mode) {
        if (mode === 'edit' && base.loadStatus === 'error') {
          performLoad(tabId, collectionId, endpointId, false);
        }
        return;
      }
      commitSession(tabId, { ...base, mode });
      if (mode === 'edit' && base.baseline === null && base.loadStatus !== 'loading') {
        performLoad(tabId, collectionId, endpointId, false);
      }
    },
    [commitSession, performLoad],
  );

  const reload = useCallback(
    (tabId: string) => {
      const current = sessionsRef.current[tabId];
      if (current === undefined) return;
      performLoad(tabId, current.collectionId, current.endpointId, true);
    },
    [performLoad],
  );

  const updateDraft = useCallback(
    (tabId: string, updater: (draft: EndpointDto) => EndpointDto) => {
      const current = sessionsRef.current[tabId];
      if (current === undefined || current.draft === null || current.baseline === null) return;
      const nextDraft = updater(current.draft);
      if (nextDraft === current.draft) return;
      const dirty = !endpointsEqual(nextDraft, current.baseline.endpoint);
      commitSession(tabId, {
        ...current,
        draft: nextDraft,
        dirty,
        editSeq: current.editSeq + 1,
      });
      syncTab(tabId, nextDraft, dirty);
    },
    [commitSession, syncTab],
  );

  const save = useCallback(
    async (tabId: string) => {
      const session = sessionsRef.current[tabId];
      const optionsNow = optionsRef.current;
      if (
        session === undefined ||
        session.draft === null ||
        session.baseline === null ||
        session.saving ||
        !optionsNow.desktopReady
      ) {
        return;
      }
      const tree = optionsNow.workspace?.endpointTrees?.find(
        (entry) => entry.collectionId === session.collectionId,
      );
      const baseTreeRevision = tree?.revision;
      if (baseTreeRevision === undefined) {
        optionsNow.pushToast({
          key: 'save',
          tone: 'error',
          message: { kind: 'plain', key: 'endpointTreeMissing' },
        });
        return;
      }
      const { collectionId, endpointId } = session;
      const baseEndpointRevision = session.baseline.endpoint.revision;
      const draftToSave = session.draft;
      const editSeqAtStart = session.editSeq;
      const loadSeqAtStart = session.loadSeq;
      commitSession(tabId, { ...session, saving: true, saveError: null });
      try {
        const saved = await desktopClient.endpointUpdate({
          collectionId,
          endpoint: { ...draftToSave, revision: baseEndpointRevision },
          baseEndpointRevision,
          baseTreeRevision,
        });
        let refreshed: EndpointLoadResponse | null = null;
        try {
          refreshed = await desktopClient.endpointLoad({ collectionId, endpointId });
        } catch {
          refreshed = null;
        }
        try {
          const view = await desktopClient.workspaceOpen();
          optionsRef.current.onWorkspaceChange(view);
        } catch {
          // Tree summary refresh is best-effort; the save itself is already committed.
        }
        const current = sessionsRef.current[tabId];
        if (current === undefined) return;
        const baselineEndpoint = refreshed?.endpoint ?? saved;
        const baseline: EndpointLoadResponse = refreshed ?? {
          endpoint: saved,
          effective: current.baseline?.effective ?? session.baseline.effective,
        };
        const newerEdits = current.editSeq !== editSeqAtStart || current.loadSeq !== loadSeqAtStart;
        const nextDraft = newerEdits ? current.draft : cloneEndpoint(baselineEndpoint);
        const nextDirty =
          newerEdits && nextDraft !== null ? !endpointsEqual(nextDraft, baselineEndpoint) : false;
        commitSession(tabId, {
          ...current,
          baseline,
          draft: nextDraft,
          dirty: nextDirty,
          saving: false,
          saveError: null,
        });
        syncTab(tabId, nextDraft, nextDirty);
        optionsRef.current.pushToast({
          key: 'save',
          tone: 'success',
          message: { kind: 'plain', key: 'endpointSaved' },
        });
      } catch (error: unknown) {
        const current = sessionsRef.current[tabId];
        if (current === undefined) return;
        const apiError = toApiError(error);
        commitSession(tabId, { ...current, saving: false, saveError: apiError });
        if (apiError.code === 'SAVE_CONFLICT') {
          optionsRef.current.pushToast({
            key: 'save',
            tone: 'error',
            message: { kind: 'plain', key: 'endpointSaveConflict' },
          });
        } else if (apiError.fieldErrors.length > 0) {
          optionsRef.current.pushToast({
            key: 'field',
            tone: 'error',
            message: { kind: 'fields', error: apiError },
          });
        } else {
          optionsRef.current.pushToast({
            key: 'save',
            tone: 'error',
            message: { kind: 'api', key: 'endpointSaveFailed', error: apiError },
          });
        }
      }
    },
    [commitSession, syncTab],
  );

  const getSession = useCallback(
    (tabId: string): EndpointEditorSession | undefined => sessions[tabId],
    [sessions],
  );

  return { sessions, getSession, setMode, reload, updateDraft, save };
}
