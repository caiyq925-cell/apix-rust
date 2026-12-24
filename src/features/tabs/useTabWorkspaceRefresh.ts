import { useCallback, useRef, useState } from 'react';
import { desktopClient } from '../../contract/client';
import type { WorkspaceOpenResponse } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import type { ToastDraft, ToastKey } from '../../toast';
import {
  isWorkspaceIdChanged,
  needsRefreshConfirm,
  summarizeTabsForRefresh,
} from './tabRefreshModel';
import type { TabConfirmTarget } from './types';
import type { TabConfirmController } from './useTabConfirm';
import type { TabsController } from './useTabsController';

interface Options {
  tabs: TabsController;
  tabConfirm: TabConfirmController;
  workspaceSeqRef: { current: number };
  tabsWorkspaceIdRef: { current: string | null };
  historySeqRef: { current: number };
  setHistoryLoading: (loading: boolean) => void;
  setWorkspace: (view: WorkspaceOpenResponse) => void;
  clearTemporaryVariables: () => void;
  dismissToastKey: (key: ToastKey) => void;
  pushToast: (toast: ToastDraft) => void;
  showTreeError: (error: unknown, fallbackKey: MessageKey) => void;
  guardWorkspaceRefresh: (
    trigger: HTMLElement | null,
    proceed: () => void | Promise<void>,
  ) => Promise<void>;
  cancelRunningForRefresh: () => void;
  focusTab: (tabId: string) => void;
  treeBusyRef: { current: boolean };
  setTreeBusy: (busy: boolean) => void;
}

export function useTabWorkspaceRefresh(options: Options) {
  const optionsRef = useRef(options);
  optionsRef.current = options;
  const lockRef = useRef(false);
  const [busy, setBusy] = useState(false);

  const setBusyState = useCallback((next: boolean) => {
    const opts = optionsRef.current;
    opts.treeBusyRef.current = next;
    opts.setTreeBusy(next);
    setBusy(next);
  }, []);
  const acquireLock = useCallback(
    (busyNow: boolean) => {
      lockRef.current = true;
      if (busyNow) setBusyState(true);
    },
    [setBusyState],
  );
  const releaseLock = useCallback(() => {
    lockRef.current = false;
    if (optionsRef.current.treeBusyRef.current || busy) setBusyState(false);
  }, [busy, setBusyState]);

  const applyRefreshedView = useCallback(
    async (view: WorkspaceOpenResponse, rebuildTabs: boolean): Promise<void> => {
      const opts = optionsRef.current;
      const workspaceChanged = isWorkspaceIdChanged(
        opts.tabsWorkspaceIdRef.current,
        view.workspaceId,
      );
      if (workspaceChanged) {
        opts.tabsWorkspaceIdRef.current = view.workspaceId;
        opts.historySeqRef.current += 1;
        opts.setHistoryLoading(false);
        opts.tabs.invalidatePendingOpen();
      }
      opts.clearTemporaryVariables();
      opts.dismissToastKey('workspace');
      opts.setWorkspace(view);
      opts.pushToast({
        key: 'tree',
        tone: 'success',
        message: { kind: 'plain', key: 'workspaceRefreshed' },
      });
      if (rebuildTabs) {
        await opts.tabs.resetForWorkspace(view.requests.length > 0 ? view.requests[0].id : null, {
          cancelRunning: false,
        });
        opts.focusTab(opts.tabs.getActive().id);
      } else if (workspaceChanged) {
        await opts.tabs.resetForWorkspace(view.requests.length > 0 ? view.requests[0].id : null);
      }
    },
    [],
  );

  const runCleanRefresh = useCallback(async (): Promise<void> => {
    const opts = optionsRef.current;
    const seq = ++opts.workspaceSeqRef.current;
    try {
      const view = await desktopClient.workspaceOpen();
      if (seq !== opts.workspaceSeqRef.current) return;
      await applyRefreshedView(view, false);
    } catch (error) {
      if (seq === opts.workspaceSeqRef.current) opts.showTreeError(error, 'loadFailed');
    }
  }, [applyRefreshedView]);

  const requestRefresh = useCallback(
    async (trigger: HTMLElement | null = null): Promise<void> => {
      const opts = optionsRef.current;
      if (opts.treeBusyRef.current || lockRef.current) return;
      await opts.guardWorkspaceRefresh(trigger, async () => {
        if (opts.treeBusyRef.current || lockRef.current) return;
        const counts = summarizeTabsForRefresh(opts.tabs.getState().tabs);
        if (needsRefreshConfirm(counts)) {
          acquireLock(false);
          opts.tabConfirm.ask(
            {
              kind: 'refresh-workspace',
              dirtyCount: counts.dirtyCount,
              runningCount: counts.runningCount,
            },
            trigger,
          );
          return;
        }
        acquireLock(true);
        try {
          await runCleanRefresh();
        } finally {
          releaseLock();
        }
      });
    },
    [acquireLock, releaseLock, runCleanRefresh],
  );

  const cancelRefresh = useCallback(
    (target?: TabConfirmTarget) => {
      if (target !== undefined && target.kind !== 'refresh-workspace') return;
      if (!lockRef.current) return;
      lockRef.current = false;
      if (busy) setBusyState(false);
    },
    [busy, setBusyState],
  );

  const confirmRefresh = useCallback(
    async (target?: TabConfirmTarget) => {
      if (target !== undefined && target.kind !== 'refresh-workspace') return;
      const opts = optionsRef.current;
      if (!lockRef.current) return;
      setBusyState(true);
      const seq = ++opts.workspaceSeqRef.current;
      opts.cancelRunningForRefresh();
      try {
        const view = await desktopClient.workspaceOpen();
        if (seq !== opts.workspaceSeqRef.current) return;
        await applyRefreshedView(view, true);
      } catch (error) {
        if (seq === opts.workspaceSeqRef.current) opts.showTreeError(error, 'loadFailed');
      } finally {
        releaseLock();
      }
    },
    [applyRefreshedView, releaseLock, setBusyState],
  );

  const isLocked = useCallback(() => lockRef.current, []);

  return { requestRefresh, confirmRefresh, cancelRefresh, isLocked, busy };
}

export type TabWorkspaceRefreshController = ReturnType<typeof useTabWorkspaceRefresh>;
