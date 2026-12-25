import { useCallback, useEffect, useState } from 'react';
import { desktopClient } from '../../contract/client';
import type { ApiError } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { toApiError } from '../../workbench';
import {
  applyParsedDraft,
  type DataModelEditorDraft,
  parseEditorDraft,
} from './datamodelEditorModel';
import {
  createLoadingSession,
  dropDataModelSession,
  getDataModelSession,
  putDataModelSession,
  sessionFromModel,
  subscribeDataModelSessions,
  withDraft,
  type DataModelEditorSession,
} from './datamodelEditorSessions';
import {
  closeDeletedDataModel,
  notifyDataModelListChanged,
  pushDataModelToast,
  syncDataModelTab,
} from './datamodelWorkspaceBus';

function ensureSession(
  tabId: string,
  collectionId: string,
  datamodelId: string,
): DataModelEditorSession {
  const existing = getDataModelSession(tabId);
  if (
    existing !== undefined &&
    existing.collectionId === collectionId &&
    existing.datamodelId === datamodelId
  ) {
    return existing;
  }
  const created = createLoadingSession(tabId, collectionId, datamodelId);
  putDataModelSession(created);
  return created;
}

export function useDataModelEditorSession(
  tabId: string,
  collectionId: string,
  datamodelId: string,
  desktopReady: boolean,
) {
  const [, setTick] = useState(0);
  useEffect(() => subscribeDataModelSessions(() => setTick((value) => value + 1)), []);

  const session =
    getDataModelSession(tabId) ?? createLoadingSession(tabId, collectionId, datamodelId);

  const load = useCallback(
    (announce: boolean) => {
      const current = ensureSession(tabId, collectionId, datamodelId);
      const loadSeq = current.loadSeq + 1;
      putDataModelSession({
        ...current,
        loadStatus: 'loading',
        loadError: null,
        saving: false,
        loadSeq,
      });
      void desktopClient
        .datamodelLoad({ datamodelId })
        .then((model) => {
          const latest = getDataModelSession(tabId);
          if (latest === undefined || latest.datamodelId !== datamodelId) return;
          if (latest.loadSeq !== loadSeq) return;
          const next = sessionFromModel(latest, model);
          putDataModelSession(next);
          syncDataModelTab(datamodelId, model.name, false);
          if (announce) {
            pushDataModelToast({
              key: 'reload',
              tone: 'success',
              message: { kind: 'plain', key: 'reloadedLatest' },
            });
          }
        })
        .catch((error: unknown) => {
          const latest = getDataModelSession(tabId);
          if (latest === undefined || latest.datamodelId !== datamodelId) return;
          if (latest.loadSeq !== loadSeq) return;
          putDataModelSession({
            ...latest,
            loadStatus: 'error',
            loadError: toApiError(error),
            saving: false,
          });
        });
    },
    [collectionId, datamodelId, tabId],
  );

  useEffect(() => {
    const current = getDataModelSession(tabId);
    if (
      current !== undefined &&
      current.datamodelId === datamodelId &&
      (current.loadStatus === 'ready' || current.loadStatus === 'loading')
    ) {
      return;
    }
    load(false);
  }, [datamodelId, load, tabId]);

  const updateDraft = useCallback(
    (patch: Partial<DataModelEditorDraft>) => {
      const current = getDataModelSession(tabId);
      if (current === undefined || current.draft === null) return;
      const next = withDraft(current, { ...current.draft, ...patch });
      putDataModelSession(next);
      syncDataModelTab(datamodelId, next.draft?.name ?? current.draft.name, next.dirty);
    },
    [datamodelId, tabId],
  );

  const save = useCallback(async () => {
    const current = getDataModelSession(tabId);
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
      const key: MessageKey =
        parsed.error === 'schema' ? 'datamodelSchemaInvalid' : 'datamodelExamplesInvalid';
      pushDataModelToast({
        key: 'save',
        tone: 'error',
        message: { kind: 'plain', key },
      });
      return;
    }
    const payload = applyParsedDraft(current.baseline, current.draft);
    if (payload === null) return;
    putDataModelSession({ ...current, saving: true, saveError: null });
    try {
      const saved = await desktopClient.datamodelUpdate({
        datamodel: payload,
        baseRevision: current.baseline.revision,
      });
      const latest = getDataModelSession(tabId);
      if (latest === undefined) return;
      const next = sessionFromModel(latest, saved);
      putDataModelSession(next);
      syncDataModelTab(datamodelId, saved.name, false);
      notifyDataModelListChanged(collectionId);
      pushDataModelToast({
        key: 'save',
        tone: 'success',
        message: { kind: 'plain', key: 'datamodelSaved' },
      });
    } catch (error: unknown) {
      const latest = getDataModelSession(tabId);
      if (latest === undefined) return;
      const apiError = toApiError(error);
      putDataModelSession({
        ...latest,
        saving: false,
        saveError: apiError,
        conflict: apiError.code === 'SAVE_CONFLICT',
      });
      if (apiError.code !== 'SAVE_CONFLICT' && apiError.fieldErrors.length > 0) {
        pushDataModelToast({
          key: 'field',
          tone: 'error',
          message: { kind: 'fields', error: apiError },
        });
      } else if (apiError.code !== 'SAVE_CONFLICT') {
        pushDataModelToast({
          key: 'save',
          tone: 'error',
          message: { kind: 'api', key: 'datamodelSaveFailed', error: apiError },
        });
      }
    }
  }, [collectionId, datamodelId, desktopReady, tabId]);

  const reloadLatest = useCallback(() => {
    load(true);
  }, [load]);

  const remove = useCallback(async () => {
    const current = getDataModelSession(tabId);
    if (current === undefined || current.baseline === null || current.saving || !desktopReady) {
      return;
    }
    putDataModelSession({ ...current, saving: true });
    try {
      await desktopClient.datamodelDelete({
        datamodelId,
        baseRevision: current.baseline.revision,
      });
      dropDataModelSession(tabId);
      notifyDataModelListChanged(collectionId);
      closeDeletedDataModel(collectionId, datamodelId);
      pushDataModelToast({
        key: 'tree',
        tone: 'success',
        message: { kind: 'plain', key: 'datamodelDeleted' },
      });
    } catch (error: unknown) {
      const latest = getDataModelSession(tabId);
      if (latest !== undefined) putDataModelSession({ ...latest, saving: false });
      const apiError: ApiError = toApiError(error);
      pushDataModelToast({
        key: 'tree',
        tone: 'error',
        message: { kind: 'api', key: 'datamodelDeleteFailed', error: apiError },
      });
    }
  }, [collectionId, datamodelId, desktopReady, tabId]);

  return { session, updateDraft, save, reloadLatest, remove };
}
