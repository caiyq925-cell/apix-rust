import { useCallback, useRef } from 'react';
import { desktopClient } from '../../contract/client';
import type { MessageKey } from '../../i18n';
import type { ToastDraft } from '../../toast';
import { applyCancelIntent, isTerminalPhase, toApiError } from '../../workbench';
import {
  tabDisplayTitle,
  withTabBeginCancel,
  withTabCancelError,
  withTabCancelResult,
} from './tabModel';
import type { TabsController } from './useTabsController';

interface CancelOptions {
  pushToast: (toast: ToastDraft) => void;
  t: (key: MessageKey) => string;
}

/** Single cancel source for close, user cancel and workspace-refresh batch cancellation. */
export function useTabCancel(tabsController: TabsController, options: CancelOptions) {
  const optionsRef = useRef(options);
  optionsRef.current = options;

  const startCancel = useCallback(
    (tabId: string, runId: number, executionId: string, title?: string) => {
      const tab = tabsController.getTab(tabId);
      if (
        tab === null ||
        tab.execution === null ||
        tab.execution.runId !== runId ||
        tab.execution.executionId !== executionId
      ) {
        return;
      }
      const capturedTitle = title ?? tabDisplayTitle(tab, optionsRef.current.t('requestTab'));
      const started = withTabBeginCancel(tab, runId);
      if (started === tab) return;
      tabsController.updateTab(tabId, (current) => withTabBeginCancel(current, runId));
      void (async () => {
        try {
          const response = await desktopClient.requestCancel({ executionId });
          tabsController.updateTab(tabId, (current) =>
            withTabCancelResult(current, runId, executionId, response.outcome),
          );
        } catch (error) {
          tabsController.updateTab(tabId, (current) => {
            if (current.execution === null || current.execution.runId !== runId) return current;
            const next = withTabCancelError(current, runId, executionId);
            return next.closing ? { ...next, closing: false } : next;
          });
          optionsRef.current.pushToast({
            key: 'request',
            tone: 'error',
            message: { kind: 'tabError', title: capturedTitle, error: toApiError(error) },
          });
        }
      })();
    },
    [tabsController],
  );

  const queueCancelIntent = useCallback(
    (tabId: string, runId: number) => {
      tabsController.updateTab(tabId, (current) => {
        if (current.execution === null || current.execution.runId !== runId) return current;
        const next = applyCancelIntent(current.execution);
        return next === current.execution ? current : { ...current, execution: next };
      });
    },
    [tabsController],
  );

  const cancelTabExecution = useCallback(
    (tabId: string, title?: string) => {
      const tab = tabsController.getTab(tabId);
      if (tab === null) return;
      const current = tab.execution;
      if (current === null || isTerminalPhase(current.phase)) return;
      if (current.cancelInFlight || current.cancelOutcome !== null) return;
      const capturedTitle = title ?? tabDisplayTitle(tab, optionsRef.current.t('requestTab'));
      if (current.cancelRequested && current.executionId !== null) {
        startCancel(tabId, current.runId, current.executionId, capturedTitle);
        return;
      }
      queueCancelIntent(tabId, current.runId);
      if (current.executionId !== null) {
        startCancel(tabId, current.runId, current.executionId, capturedTitle);
      }
    },
    [queueCancelIntent, startCancel, tabsController],
  );

  const cancelRunningForRefresh = useCallback(() => {
    const seen = new Set<string>();
    for (const tab of tabsController.getState().tabs) {
      const execution = tab.execution;
      if (execution === null || isTerminalPhase(execution.phase)) continue;
      if (execution.executionId !== null) {
        if (seen.has(execution.executionId)) continue;
        seen.add(execution.executionId);
      }
      cancelTabExecution(tab.id, tabDisplayTitle(tab, optionsRef.current.t('requestTab')));
    }
  }, [cancelTabExecution, tabsController]);

  return { startCancel, cancelTabExecution, cancelRunningForRefresh };
}
