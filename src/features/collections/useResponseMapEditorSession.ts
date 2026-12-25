import { useCallback, useEffect, useState } from 'react';
import { desktopClient } from '../../contract/client';
import type { ApiError } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { toApiError } from '../../workbench';
import {
  applyParsedDraft,
  defaultEntryDraft,
  defaultResponseMapDraft,
  parseEditorDraft,
  type ResponseMapEntryDraft,
  type ResponseMapJsonParseError,
} from './responseMapEditorModel';
import {
  createLoadingSession,
  getResponseMapSession,
  putResponseMapSession,
  sessionFromMap,
  sessionUnbound,
  subscribeResponseMapSessions,
  withDraft,
  type ResponseMapEditorSession,
} from './responseMapEditorSessions';
import { pushResponseMapToast } from './responseMapWorkspaceBus';

function ensureSession(
  tabId: string,
  collectionId: string,
  endpointId: string,
): ResponseMapEditorSession {
  const existing = getResponseMapSession(tabId);
  if (
    existing !== undefined &&
    existing.collectionId === collectionId &&
    existing.endpointId === endpointId
  ) {
    return existing;
  }
  const created = createLoadingSession(tabId, collectionId, endpointId);
  putResponseMapSession(created);
  return created;
}

function parseErrorKey(error: ResponseMapJsonParseError): MessageKey {
  if (error === 'status') return 'responseMapStatusInvalid';
  if (error === 'headers') return 'responseMapHeadersInvalid';
  if (error === 'body') return 'responseMapBodyInvalid';
  return 'responseMapExamplesInvalid';
}

export function useResponseMapEditorSession(
  tabId: string,
  collectionId: string,
  endpointId: string,
  desktopReady: boolean,
) {
  const [, setTick] = useState(0);
  useEffect(() => subscribeResponseMapSessions(() => setTick((value) => value + 1)), []);

  const session =
    getResponseMapSession(tabId) ?? createLoadingSession(tabId, collectionId, endpointId);

  const load = useCallback(
    (announce: boolean) => {
      const current = ensureSession(tabId, collectionId, endpointId);
      const loadSeq = current.loadSeq + 1;
      putResponseMapSession({
        ...current,
        loadStatus: 'loading',
        loadError: null,
        saving: false,
        loadSeq,
      });
      void desktopClient
        .responseMapLoad({ collectionId, endpointId })
        .then((map) => {
          const latest = getResponseMapSession(tabId);
          if (latest === undefined || latest.endpointId !== endpointId) return;
          if (latest.loadSeq !== loadSeq) return;
          putResponseMapSession(sessionFromMap(latest, map));
          if (announce) {
            pushResponseMapToast({
              key: 'reload',
              tone: 'success',
              message: { kind: 'plain', key: 'reloadedLatest' },
            });
          }
        })
        .catch((error: unknown) => {
          const latest = getResponseMapSession(tabId);
          if (latest === undefined || latest.endpointId !== endpointId) return;
          if (latest.loadSeq !== loadSeq) return;
          const apiError = toApiError(error);
          if (apiError.code === 'RESPONSE_MAP_NOT_FOUND') {
            putResponseMapSession(sessionUnbound(latest));
            return;
          }
          putResponseMapSession({
            ...latest,
            loadStatus: 'error',
            loadError: apiError,
            saving: false,
          });
        });
    },
    [collectionId, endpointId, tabId],
  );

  useEffect(() => {
    const current = getResponseMapSession(tabId);
    if (
      current !== undefined &&
      current.endpointId === endpointId &&
      current.collectionId === collectionId &&
      current.dirty
    ) {
      return;
    }
    load(false);
  }, [collectionId, endpointId, load, tabId]);

  const updateEntry = useCallback(
    (index: number, patch: Partial<ResponseMapEntryDraft>) => {
      const current = getResponseMapSession(tabId);
      if (current === undefined || current.draft === null) return;
      const entries = current.draft.entries.map((entry, entryIndex) =>
        entryIndex === index ? { ...entry, ...patch } : entry,
      );
      putResponseMapSession(withDraft(current, { entries }));
    },
    [tabId],
  );

  const addEntry = useCallback(() => {
    const current = getResponseMapSession(tabId);
    if (current === undefined || current.draft === null) return;
    putResponseMapSession(
      withDraft(current, { entries: [...current.draft.entries, defaultEntryDraft()] }),
    );
  }, [tabId]);

  const removeEntry = useCallback(
    (index: number) => {
      const current = getResponseMapSession(tabId);
      if (current === undefined || current.draft === null) return;
      if (current.draft.entries.length <= 1) return;
      putResponseMapSession(
        withDraft(current, {
          entries: current.draft.entries.filter((_, entryIndex) => entryIndex !== index),
        }),
      );
    },
    [tabId],
  );

  const create = useCallback(async () => {
    const current = getResponseMapSession(tabId);
    if (
      current === undefined ||
      current.loadStatus !== 'unbound' ||
      current.saving ||
      !desktopReady
    ) {
      return;
    }
    putResponseMapSession({ ...current, saving: true, saveError: null });
    try {
      const created = await desktopClient.responseMapCreate({
        collectionId,
        endpointId,
        draft: defaultResponseMapDraft(),
      });
      const latest = getResponseMapSession(tabId);
      if (latest === undefined) return;
      putResponseMapSession(sessionFromMap(latest, created));
      pushResponseMapToast({
        key: 'save',
        tone: 'success',
        message: { kind: 'plain', key: 'responseMapCreated' },
      });
    } catch (error: unknown) {
      const latest = getResponseMapSession(tabId);
      if (latest !== undefined) putResponseMapSession({ ...latest, saving: false });
      const apiError = toApiError(error);
      pushResponseMapToast({
        key: 'save',
        tone: 'error',
        message: { kind: 'api', key: 'responseMapCreateFailed', error: apiError },
      });
    }
  }, [collectionId, desktopReady, endpointId, tabId]);

  const save = useCallback(async () => {
    const current = getResponseMapSession(tabId);
    if (
      current === undefined ||
      current.draft === null ||
      current.baseline === null ||
      current.saving ||
      !desktopReady
    ) {
      return;
    }
    const parsed = parseEditorDraft(current.draft);
    if (!parsed.ok) {
      pushResponseMapToast({
        key: 'save',
        tone: 'error',
        message: { kind: 'plain', key: parseErrorKey(parsed.error) },
      });
      return;
    }
    const payload = applyParsedDraft(current.baseline, current.draft);
    if (payload === null) return;
    putResponseMapSession({ ...current, saving: true, saveError: null });
    try {
      const saved = await desktopClient.responseMapUpdate({
        collectionId,
        responseMap: payload,
        baseRevision: current.baseline.revision,
      });
      const latest = getResponseMapSession(tabId);
      if (latest === undefined) return;
      putResponseMapSession(sessionFromMap(latest, saved));
      pushResponseMapToast({
        key: 'save',
        tone: 'success',
        message: { kind: 'plain', key: 'responseMapSaved' },
      });
    } catch (error: unknown) {
      const latest = getResponseMapSession(tabId);
      if (latest === undefined) return;
      const apiError = toApiError(error);
      putResponseMapSession({
        ...latest,
        saving: false,
        saveError: apiError,
        conflict: apiError.code === 'SAVE_CONFLICT',
      });
      if (apiError.code !== 'SAVE_CONFLICT' && apiError.fieldErrors.length > 0) {
        pushResponseMapToast({
          key: 'field',
          tone: 'error',
          message: { kind: 'fields', error: apiError },
        });
      } else if (apiError.code !== 'SAVE_CONFLICT') {
        pushResponseMapToast({
          key: 'save',
          tone: 'error',
          message: { kind: 'api', key: 'responseMapSaveFailed', error: apiError },
        });
      }
    }
  }, [collectionId, desktopReady, tabId]);

  const reloadLatest = useCallback(() => {
    load(true);
  }, [load]);

  const remove = useCallback(async () => {
    const current = getResponseMapSession(tabId);
    if (current === undefined || current.baseline === null || current.saving || !desktopReady) {
      return;
    }
    putResponseMapSession({ ...current, saving: true });
    try {
      await desktopClient.responseMapDelete({
        collectionId,
        endpointId,
        baseRevision: current.baseline.revision,
      });
      const latest = getResponseMapSession(tabId) ?? current;
      putResponseMapSession(sessionUnbound(latest));
      pushResponseMapToast({
        key: 'tree',
        tone: 'success',
        message: { kind: 'plain', key: 'responseMapDeleted' },
      });
    } catch (error: unknown) {
      const latest = getResponseMapSession(tabId);
      if (latest !== undefined) putResponseMapSession({ ...latest, saving: false });
      const apiError: ApiError = toApiError(error);
      pushResponseMapToast({
        key: 'tree',
        tone: 'error',
        message: { kind: 'api', key: 'responseMapDeleteFailed', error: apiError },
      });
    }
  }, [collectionId, desktopReady, endpointId, tabId]);

  return {
    session,
    updateEntry,
    addEntry,
    removeEntry,
    create,
    save,
    reloadLatest,
    remove,
  };
}
