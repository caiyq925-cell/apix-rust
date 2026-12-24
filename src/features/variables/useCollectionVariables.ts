import { useCallback, useRef, useState } from 'react';
import { desktopClient } from '../../contract/client';
import type { KeyValue } from '../../contract/generated';
import type { ToastDraft, ToastKey } from '../../toast';
import { toApiError } from '../../workbench';
import {
  cloneVariableRows,
  collectionFailedState,
  collectionLoadedState,
  collectionLoadingState,
  collectionSaveApplied,
  collectionSaveFailed,
  discardedCollectionState,
  EMPTY_COLLECTION_VARIABLES_STATE,
  type CollectionVariablesState,
} from './collectionScope';
import { plainVariablesValidationError } from './validation';

interface Options {
  desktopReady: boolean;
  activeCollectionId: string | null;
  pushToast: (toast: ToastDraft) => void;
  dismissToastKey: (key: ToastKey) => void;
}

export function useCollectionVariables({
  desktopReady,
  activeCollectionId,
  pushToast,
  dismissToastKey,
}: Options) {
  const [state, setState] = useState<CollectionVariablesState>(EMPTY_COLLECTION_VARIABLES_STATE);
  const stateRef = useRef(state);
  const activeCollectionIdRef = useRef(activeCollectionId);
  activeCollectionIdRef.current = activeCollectionId;
  const loadSeqRef = useRef(0);
  const saveSeqRef = useRef(0);
  const contentVersionRef = useRef(0);
  const savingRef = useRef(false);

  const updateState = useCallback((next: CollectionVariablesState) => {
    stateRef.current = next;
    setState(next);
  }, []);

  /** Cancels stale loads/saves when the panel closes or navigates away. */
  const cancelPending = useCallback(() => {
    loadSeqRef.current += 1;
    saveSeqRef.current += 1;
    savingRef.current = false;
    updateState({
      ...stateRef.current,
      loading: false,
      saving: false,
    });
  }, [updateState]);

  const load = useCallback(
    async (collectionId: string | null, announce = false): Promise<boolean> => {
      const seq = ++loadSeqRef.current;
      saveSeqRef.current += 1;
      savingRef.current = false;
      if (collectionId === null) {
        updateState(EMPTY_COLLECTION_VARIABLES_STATE);
        return true;
      }
      updateState(collectionLoadingState(collectionId));
      try {
        const scope = await desktopClient.collectionVariablesLoad({ collectionId });
        if (seq !== loadSeqRef.current) return false;
        if (activeCollectionIdRef.current !== collectionId) return false;
        contentVersionRef.current += 1;
        updateState(collectionLoadedState(collectionId, scope));
        dismissToastKey('variables');
        if (announce) {
          pushToast({
            key: 'variables',
            tone: 'success',
            message: { kind: 'plain', key: 'variablesReloaded' },
          });
        }
        return true;
      } catch (error) {
        if (seq !== loadSeqRef.current) return false;
        // Keep the target collection id with zero rows; never fall back to the previous
        // collection's rows when a new collection load fails.
        updateState(collectionFailedState(collectionId));
        pushToast({
          key: 'variables',
          tone: 'error',
          message: { kind: 'api', key: 'variablesLoadFailed', error: toApiError(error) },
        });
        return false;
      }
    },
    [dismissToastKey, pushToast, updateState],
  );

  const change = useCallback(
    (rows: KeyValue[]) => {
      contentVersionRef.current += 1;
      updateState({
        ...stateRef.current,
        variables: cloneVariableRows(rows),
        dirty: true,
      });
      dismissToastKey('variables');
    },
    [dismissToastKey, updateState],
  );

  const save = useCallback(async () => {
    if (!desktopReady || savingRef.current) return;
    const current = stateRef.current;
    if (current.collectionId === null) return;
    const targetCollectionId: string = current.collectionId;
    const rows = cloneVariableRows(current.variables);
    const validation = plainVariablesValidationError(rows);
    if (validation !== null) {
      pushToast({
        key: 'variables',
        tone: 'error',
        message: { kind: 'fields', error: validation },
      });
      return;
    }
    const contentVersion = contentVersionRef.current;
    const baseRevision = current.revision;
    const saveSeq = ++saveSeqRef.current;
    savingRef.current = true;
    updateState({ ...current, saving: true });
    dismissToastKey('variables');
    try {
      const saved = await desktopClient.collectionVariablesUpdate({
        collectionId: targetCollectionId,
        variables: rows,
        baseRevision,
      });
      const next = collectionSaveApplied(
        stateRef.current,
        targetCollectionId,
        saveSeq,
        saveSeqRef.current,
        activeCollectionIdRef.current,
        saved.variables,
        saved.revision,
        contentVersion,
        contentVersionRef.current,
      );
      if (next === null) return;
      updateState(next);
      pushToast({
        key: 'variables',
        tone: 'success',
        message: { kind: 'plain', key: 'variablesSavedSuccess' },
      });
    } catch (error) {
      const apiError = toApiError(error);
      const next = collectionSaveFailed(
        stateRef.current,
        targetCollectionId,
        saveSeq,
        saveSeqRef.current,
        activeCollectionIdRef.current,
        apiError.code === 'SAVE_CONFLICT',
      );
      if (next === null) return;
      updateState(next);
      if (apiError.code === 'SAVE_CONFLICT') {
        pushToast({
          key: 'variables',
          tone: 'error',
          message: { kind: 'plain', key: 'variablesSaveConflict' },
        });
      } else if (apiError.fieldErrors.length > 0) {
        pushToast({
          key: 'variables',
          tone: 'error',
          message: { kind: 'fields', error: apiError },
        });
      } else {
        pushToast({
          key: 'variables',
          tone: 'error',
          message: { kind: 'api', key: 'variablesSaveFailed', error: apiError },
        });
      }
    } finally {
      if (saveSeqRef.current === saveSeq) {
        savingRef.current = false;
        const latest = stateRef.current;
        if (latest.saving && latest.collectionId === targetCollectionId) {
          updateState({ ...latest, saving: false });
        }
      }
    }
  }, [desktopReady, dismissToastKey, pushToast, updateState]);

  const revert = useCallback(() => {
    if (savingRef.current) return;
    contentVersionRef.current += 1;
    updateState(discardedCollectionState(stateRef.current));
    dismissToastKey('variables');
  }, [dismissToastKey, updateState]);

  const reload = useCallback(() => {
    if (savingRef.current) return;
    void load(stateRef.current.collectionId, true);
  }, [load]);

  /** Drops the Collection draft and invalidates any in-flight save/load generation. */
  const discard = useCallback(() => {
    contentVersionRef.current += 1;
    saveSeqRef.current += 1;
    savingRef.current = false;
    const current = stateRef.current;
    updateState({
      ...discardedCollectionState(current),
      saving: false,
      loading: false,
    });
  }, [updateState]);

  return { state, load, change, save, revert, reload, discard, cancelPending };
}
