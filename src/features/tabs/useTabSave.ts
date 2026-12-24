import { useCallback, useRef, useState } from 'react';
import type { TreeSelection } from '../../appModel';
import { desktopClient } from '../../contract/client';
import type { KeyValue, WorkspaceOpenResponse } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import type { ToastDraft, ToastKey } from '../../toast';
import { toApiError, withTemporaryVariables } from '../../workbench';
import { applySaveSuccess, tabDisplayTitle } from './tabModel';
import type { TabsController } from './useTabsController';

interface SaveOptions {
  tabs: TabsController;
  desktopReady: boolean;
  temporaryVariables: KeyValue[];
  pushToast: (toast: ToastDraft) => void;
  dismissToastKey: (key: ToastKey) => void;
  dismissToastKeys: (keys: ToastKey[]) => void;
  focusUnresolvedVariableField: (error: ReturnType<typeof toApiError>) => void;
  expandContext: (collectionId: string, folderId: string | null) => void;
  setSelectedContext: (selection: TreeSelection) => void;
  setWorkspace: (view: WorkspaceOpenResponse) => void;
  workspaceSeqRef: { current: number };
  t: (key: MessageKey) => string;
}

export interface ReloadTarget {
  tabId: string;
  requestId: string;
}

export function useTabSave(options: SaveOptions) {
  const optionsRef = useRef(options);
  optionsRef.current = options;
  const [reloadTarget, setReloadTargetState] = useState<ReloadTarget | null>(null);
  const reloadTargetRef = useRef<ReloadTarget | null>(null);
  const pendingConfirmRef = useRef<ReloadTarget | null>(null);

  const setReloadTarget = useCallback((target: ReloadTarget | null) => {
    reloadTargetRef.current = target;
    setReloadTargetState(target);
  }, []);

  const handleSave = useCallback(async () => {
    const opts = optionsRef.current;
    const { tabs } = opts;
    const tab = tabs.getActive();
    if (!opts.desktopReady || tab === null || tab.saving) return;
    const tabId = tab.id;
    const draftToSave = tab.draft;
    const placementAtStart = draftToSave.id === null ? tab.placement : null;
    const contextAtStart = tab.contextEpoch;
    const contentVersionAtStart = tab.contentVersion;
    const saveSeq = tab.saveSeq + 1;
    tabs.updateTab(tabId, (current) => ({ ...current, saveSeq, saving: true }));
    pendingConfirmRef.current = null;
    setReloadTarget(null);
    opts.dismissToastKeys(['save', 'field', 'confirm', 'reload']);
    try {
      const saved = await desktopClient.requestSave(
        withTemporaryVariables(
          opts.temporaryVariables,
          placementAtStart === null
            ? { draft: draftToSave }
            : { draft: draftToSave, placement: placementAtStart },
        ),
      );
      const current = tabs.getTab(tabId);
      if (
        current !== null &&
        current.saveSeq === saveSeq &&
        current.contextEpoch === contextAtStart
      ) {
        const newerEditsRemain = current.contentVersion !== contentVersionAtStart;
        tabs.updateTab(tabId, (target) =>
          target.saveSeq === saveSeq && target.contextEpoch === contextAtStart
            ? applySaveSuccess(target, saved, contentVersionAtStart, placementAtStart)
            : target,
        );
        if (placementAtStart !== null) {
          opts.expandContext(placementAtStart.collectionId, placementAtStart.parentFolderId);
          if (tabs.getActive().id === tabId) {
            opts.setSelectedContext({
              collectionId: placementAtStart.collectionId,
              folderId: placementAtStart.parentFolderId,
            });
          }
        }
        if (tabs.getTab(tabId) !== null) {
          opts.pushToast({
            key: 'save',
            tone: 'success',
            message: {
              kind: 'plain',
              key: newerEditsRemain ? 'saveSuccessDraftRemains' : 'saveSuccess',
            },
          });
        }
      }
      try {
        const refreshSeq = ++opts.workspaceSeqRef.current;
        const view = await desktopClient.workspaceOpen();
        if (refreshSeq === opts.workspaceSeqRef.current) {
          opts.setWorkspace(view);
        }
      } catch {
        // A post-save list refresh failure must not be reported as a save failure.
      }
    } catch (error) {
      const current = tabs.getTab(tabId);
      if (current === null || current.saveSeq !== saveSeq) return;
      if (current.contextEpoch !== contextAtStart) return;
      const apiError = toApiError(error);
      const active = tabs.getActive().id === tabId;
      const title = tabDisplayTitle(current, opts.t('requestTab'));
      if (active) {
        if (apiError.fieldErrors.length > 0) {
          opts.pushToast({
            key: 'field',
            tone: 'error',
            message: { kind: 'fields', error: apiError },
          });
          opts.focusUnresolvedVariableField(apiError);
        } else if (
          apiError.code === 'SAVE_CONFLICT' &&
          draftToSave.id === null &&
          placementAtStart !== null
        ) {
          opts.pushToast({
            key: 'tree',
            tone: 'error',
            message: { kind: 'plain', key: 'treeConflict' },
          });
        } else {
          if (apiError.code === 'SAVE_CONFLICT' && draftToSave.id !== null) {
            setReloadTarget({ tabId, requestId: draftToSave.id });
          }
          opts.pushToast({
            key: 'save',
            tone: 'error',
            message: { kind: 'api', key: 'saveFailed', error: apiError },
            action: apiError.code === 'SAVE_CONFLICT' ? 'reload' : undefined,
          });
        }
      } else if (
        apiError.code === 'SAVE_CONFLICT' &&
        draftToSave.id === null &&
        placementAtStart !== null
      ) {
        opts.pushToast({
          key: 'tree',
          tone: 'error',
          message: { kind: 'tabError', title, key: 'treeConflict', error: apiError },
        });
      } else if (apiError.code === 'SAVE_CONFLICT' && draftToSave.id !== null) {
        setReloadTarget({ tabId, requestId: draftToSave.id });
        opts.pushToast({
          key: 'save',
          tone: 'error',
          message: { kind: 'tabError', title, key: 'saveFailed', error: apiError },
          action: 'reload',
        });
      } else {
        opts.pushToast({
          key: 'save',
          tone: 'error',
          message: { kind: 'tabError', title, key: 'saveFailed', error: apiError },
        });
      }
    } finally {
      tabs.updateTab(tabId, (current) =>
        current.saveSeq === saveSeq ? { ...current, saving: false } : current,
      );
    }
  }, [setReloadTarget]);

  const handleConflictReloadClick = useCallback(() => {
    const opts = optionsRef.current;
    const target = reloadTargetRef.current;
    if (target === null) return;
    const tab = opts.tabs.getTab(target.tabId);
    if (tab === null || tab.requestId !== target.requestId) return;
    pendingConfirmRef.current = target;
    opts.pushToast({
      key: 'confirm',
      tone: 'warning',
      message: { kind: 'confirm' },
      interactive: true,
    });
  }, []);

  const handleConflictKeepDraft = useCallback(() => {
    const opts = optionsRef.current;
    pendingConfirmRef.current = null;
    opts.dismissToastKey('confirm');
  }, []);

  const handleConflictConfirmReload = useCallback(() => {
    const opts = optionsRef.current;
    const target = pendingConfirmRef.current;
    pendingConfirmRef.current = null;
    opts.dismissToastKey('confirm');
    if (target === null) return;
    const tab = opts.tabs.getTab(target.tabId);
    if (tab === null || tab.requestId !== target.requestId) return;
    opts.tabs.activateTab(target.tabId);
    void opts.tabs.reloadTab(target.tabId, target.requestId);
  }, []);

  return {
    handleSave,
    reloadTarget,
    handleConflictReloadClick,
    handleConflictKeepDraft,
    handleConflictConfirmReload,
  };
}
