import { useCallback, useRef, useState } from 'react';
import { desktopClient } from '../../contract/client';
import type { KeyValue } from '../../contract/generated';
import type { ToastDraft, ToastKey } from '../../toast';
import { toApiError } from '../../workbench';
import { cloneVariableRows } from './collectionScope';
import { plainVariablesValidationError } from './validation';

export interface GlobalsVariablesState {
  variables: KeyValue[];
  savedVariables: KeyValue[];
  revision: string | null;
  dirty: boolean;
  loading: boolean;
  saving: boolean;
  conflict: boolean;
}

const EMPTY_GLOBALS: GlobalsVariablesState = {
  variables: [],
  savedVariables: [],
  revision: null,
  dirty: false,
  loading: false,
  saving: false,
  conflict: false,
};

interface Options {
  desktopReady: boolean;
  pushToast: (toast: ToastDraft) => void;
  dismissToastKey: (key: ToastKey) => void;
}

export function useGlobalsVariables({ desktopReady, pushToast, dismissToastKey }: Options) {
  const [state, setState] = useState<GlobalsVariablesState>(EMPTY_GLOBALS);
  const stateRef = useRef(state);
  const loadSeqRef = useRef(0);
  const saveSeqRef = useRef(0);
  const contentVersionRef = useRef(0);
  const savingRef = useRef(false);

  const updateState = useCallback((next: GlobalsVariablesState) => {
    stateRef.current = next;
    setState(next);
  }, []);

  const load = useCallback(
    async (announce = false): Promise<boolean> => {
      const seq = ++loadSeqRef.current;
      saveSeqRef.current += 1;
      savingRef.current = false;
      updateState({ ...stateRef.current, loading: true, saving: false });
      try {
        const scope = await desktopClient.globalsLoad();
        if (seq !== loadSeqRef.current) return false;
        contentVersionRef.current += 1;
        const rows = cloneVariableRows(scope.variables);
        updateState({
          variables: cloneVariableRows(rows),
          savedVariables: rows,
          revision: scope.revision,
          dirty: false,
          loading: false,
          saving: false,
          conflict: false,
        });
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
        updateState({ ...stateRef.current, loading: false });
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
      updateState({ ...stateRef.current, variables: cloneVariableRows(rows), dirty: true });
      dismissToastKey('variables');
    },
    [dismissToastKey, updateState],
  );

  const save = useCallback(async () => {
    if (!desktopReady || savingRef.current) return;
    const current = stateRef.current;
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
      const saved = await desktopClient.globalsUpdate({ variables: rows, baseRevision });
      if (saveSeqRef.current !== saveSeq) return;
      const savedRows = cloneVariableRows(saved.variables);
      const latest = stateRef.current;
      const sameContent = contentVersionRef.current === contentVersion;
      updateState({
        ...latest,
        variables: sameContent ? cloneVariableRows(savedRows) : latest.variables,
        savedVariables: savedRows,
        revision: saved.revision,
        dirty: !sameContent,
        saving: false,
        conflict: false,
      });
      pushToast({
        key: 'variables',
        tone: 'success',
        message: { kind: 'plain', key: 'variablesSavedSuccess' },
      });
    } catch (error) {
      if (saveSeqRef.current !== saveSeq) return;
      const apiError = toApiError(error);
      if (apiError.code === 'SAVE_CONFLICT') {
        updateState({ ...stateRef.current, saving: false, conflict: true });
        pushToast({
          key: 'variables',
          tone: 'error',
          message: { kind: 'plain', key: 'variablesSaveConflict' },
        });
      } else if (apiError.fieldErrors.length > 0) {
        updateState({ ...stateRef.current, saving: false });
        pushToast({
          key: 'variables',
          tone: 'error',
          message: { kind: 'fields', error: apiError },
        });
      } else {
        updateState({ ...stateRef.current, saving: false });
        pushToast({
          key: 'variables',
          tone: 'error',
          message: { kind: 'api', key: 'variablesSaveFailed', error: apiError },
        });
      }
    } finally {
      if (saveSeqRef.current === saveSeq) {
        savingRef.current = false;
        if (stateRef.current.saving) updateState({ ...stateRef.current, saving: false });
      }
    }
  }, [desktopReady, dismissToastKey, pushToast, updateState]);

  const revert = useCallback(() => {
    if (savingRef.current) return;
    contentVersionRef.current += 1;
    updateState({
      ...stateRef.current,
      variables: cloneVariableRows(stateRef.current.savedVariables),
      dirty: false,
      conflict: false,
    });
    dismissToastKey('variables');
  }, [dismissToastKey, updateState]);

  const reload = useCallback(() => {
    if (savingRef.current) return;
    void load(true);
  }, [load]);

  const discard = useCallback(() => {
    contentVersionRef.current += 1;
    saveSeqRef.current += 1;
    savingRef.current = false;
    updateState({
      ...stateRef.current,
      variables: cloneVariableRows(stateRef.current.savedVariables),
      dirty: false,
      saving: false,
      conflict: false,
    });
  }, [updateState]);

  const cancelPending = useCallback(() => {
    loadSeqRef.current += 1;
    saveSeqRef.current += 1;
    savingRef.current = false;
    updateState({ ...stateRef.current, loading: false, saving: false });
  }, [updateState]);

  return { state, load, change, save, revert, reload, discard, cancelPending };
}
