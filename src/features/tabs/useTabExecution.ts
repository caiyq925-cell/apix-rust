import { useCallback, useRef } from 'react';
import type { MessageKey } from '../../i18n';
import type { ToastDraft, ToastKey } from '../../toast';
import {
  applyCancelIntent,
  buildRequestExecuteParams,
  canAcceptNewExecution,
  type ExecutionState,
  isTerminalPhase,
  newExecutionState,
  toApiError,
} from '../../workbench';
import { desktopClient } from '../../contract/client';
import type { KeyValue } from '../../contract/generated';
import { blankViewer } from './types';
import {
  tabDisplayTitle,
  withTabBeginCancel,
  withTabCancelError,
  withTabCancelIntent,
  withTabCancelResult,
  withTabExecuteRejection,
  withTabExecuteResponse,
  withTabExecutionEvent,
} from './tabModel';
import type { TabsController } from './useTabsController';

interface ExecutionOptions {
  desktopReady: boolean;
  activeCollectionId: string | null;
  temporaryVariables: KeyValue[];
  pushToast: (toast: ToastDraft) => void;
  dismissToastKeys: (keys: ToastKey[]) => void;
  focusUnresolvedVariableField: (error: ReturnType<typeof toApiError>) => void;
  loadHistory: () => void;
  networkRefreshCookies: (force: boolean) => void;
  t: (key: MessageKey) => string;
}

export function useTabExecution(tabsController: TabsController, options: ExecutionOptions) {
  const optionsRef = useRef(options);
  optionsRef.current = options;
  const runCounterRef = useRef(0);
  const terminalSideEffectsRef = useRef<Set<string>>(new Set());

  const triggerTerminalSideEffects = useCallback((executionId: string) => {
    if (!optionsRef.current.desktopReady) return;
    if (terminalSideEffectsRef.current.has(executionId)) return;
    terminalSideEffectsRef.current.add(executionId);
    optionsRef.current.loadHistory();
    void optionsRef.current.networkRefreshCookies(false);
  }, []);

  const announceExecutionTerminal = useCallback((state: ExecutionState) => {
    const { pushToast } = optionsRef.current;
    if (state.phase === 'failed' && state.error !== null) {
      pushToast({
        key: 'execute',
        tone: 'error',
        message: { kind: 'api', error: state.error, showCode: true },
      });
    } else if (state.phase === 'cancelled') {
      pushToast({
        key: 'response-cancelled',
        tone: 'info',
        message: { kind: 'plain', key: 'cancelledNote' },
      });
    }
    if (state.previewTruncated) {
      pushToast({
        key: 'response-truncated',
        tone: 'info',
        message: { kind: 'plain', key: 'truncationNotice' },
      });
    }
    if (state.previewInvalidUtf8) {
      pushToast({
        key: 'response-binary',
        tone: 'warning',
        message: { kind: 'plain', key: 'binaryNotice' },
      });
    }
  }, []);

  const pushBackgroundError = useCallback(
    (
      tabTitle: string,
      error: ReturnType<typeof toApiError>,
      key: MessageKey | undefined,
      showCode: boolean,
    ) => {
      optionsRef.current.pushToast({
        key: 'execute',
        tone: 'error',
        message: { kind: 'tabError', title: tabTitle, key, error, showCode },
      });
    },
    [],
  );

  const startCancel = useCallback(
    (tabId: string, runId: number, executionId: string) => {
      const tab = tabsController.getTab(tabId);
      if (
        tab === null ||
        tab.execution === null ||
        tab.execution.runId !== runId ||
        tab.execution.executionId !== executionId
      ) {
        return;
      }
      tabsController.updateTab(tabId, (current) => withTabBeginCancel(current, runId));
      void (async () => {
        try {
          const response = await desktopClientRequestCancel(executionId);
          tabsController.updateTab(tabId, (current) =>
            withTabCancelResult(current, runId, executionId, response.outcome),
          );
        } catch (error) {
          const latest = tabsController.getTab(tabId);
          if (latest === null || latest.execution?.runId !== runId) return;
          tabsController.updateTab(tabId, (current) => {
            const next = withTabCancelError(current, runId, executionId);
            return next.closing ? { ...next, closing: false } : next;
          });
          const apiError = toApiError(error);
          const active = tabsController.getActive().id === tabId;
          if (active) {
            optionsRef.current.pushToast({
              key: 'request',
              tone: 'error',
              message: { kind: 'api', error: apiError },
            });
          } else {
            optionsRef.current.pushToast({
              key: 'request',
              tone: 'error',
              message: {
                kind: 'tabError',
                title: tabDisplayTitle(latest, optionsRef.current.t('requestTab')),
                error: apiError,
              },
            });
          }
        }
      })();
    },
    [tabsController],
  );

  const handleExecute = useCallback(async () => {
    const controller = tabsController;
    const tab = controller.getActive();
    const tabId = tab.id;
    if (!optionsRef.current.desktopReady || tab.closing || !canAcceptNewExecution(tab.execution)) {
      return;
    }
    const contextAtStart = tab.contextEpoch;
    const executeParams = buildRequestExecuteParams(
      tab.draft,
      tab.draft.id === null ? tab.placement : null,
      optionsRef.current.activeCollectionId,
      optionsRef.current.temporaryVariables,
    );
    optionsRef.current.dismissToastKeys([
      'field',
      'request',
      'execute',
      'response-cancelled',
      'response-truncated',
      'response-binary',
      'response-format',
      'reload',
      'history-detail',
      'history-page',
      'history-binary',
      'history-truncated',
      'history-headers',
    ]);
    const runId = ++runCounterRef.current;
    controller.updateTab(tabId, (current) => ({
      ...current,
      exampleResponseView: null,
      pendingExampleConfirm: null,
      historyDetail: null,
      historyDetailSeq: current.historyDetailSeq + 1,
      responseTab: 'body',
      responseView: 'raw',
      viewer: blankViewer(),
      execution: newExecutionState(runId),
    }));
    let boundExecutionId: string | null = null;
    const acceptExecutionId = (executionId: string): boolean => {
      if (boundExecutionId === null) {
        boundExecutionId = executionId;
        return true;
      }
      return boundExecutionId === executionId;
    };
    const handleEvent = (event: Parameters<typeof withTabExecutionEvent>[2]) => {
      if (!acceptExecutionId(event.executionId)) return;
      const current = controller.getTab(tabId);
      const eventIsTerminal =
        event.type === 'completed' || event.type === 'failed' || event.type === 'cancelled';
      if (current === null || current.execution === null || current.execution.runId !== runId) {
        // A removed/reset tab still owns its execution's terminal side effects, but never UI.
        if (eventIsTerminal) triggerTerminalSideEffects(event.executionId);
        return;
      }
      const previous = current.execution;
      const next = withTabExecutionEvent(current, runId, event);
      if (next === current) return;
      const nextExecution = next.execution as ExecutionState;
      const enteringTerminal =
        !isTerminalPhase(previous.phase) && isTerminalPhase(nextExecution.phase);
      if (enteringTerminal && nextExecution.executionId !== null) {
        triggerTerminalSideEffects(nextExecution.executionId);
      }
      controller.updateTab(tabId, (target) =>
        target.execution !== null && target.execution.runId === runId
          ? { ...target, execution: nextExecution }
          : target,
      );
      if (enteringTerminal) {
        announceExecutionTerminal(nextExecution);
        if (current.closing) controller.closeTabNow(tabId);
      }
      if (
        nextExecution.executionId !== null &&
        nextExecution.cancelRequested &&
        !nextExecution.cancelInFlight &&
        !isTerminalPhase(nextExecution.phase)
      ) {
        startCancel(tabId, runId, nextExecution.executionId);
      }
    };
    try {
      const response = await desktopClientRequestExecute(executeParams, handleEvent);
      if (boundExecutionId === null) boundExecutionId = response.executionId;
      controller.updateTab(tabId, (current) =>
        withTabExecuteResponse(current, runId, response.executionId),
      );
      const latest = controller.getTab(tabId);
      if (
        latest !== null &&
        latest.execution !== null &&
        latest.execution.runId === runId &&
        latest.execution.executionId !== null &&
        latest.execution.cancelRequested &&
        !latest.execution.cancelInFlight &&
        !isTerminalPhase(latest.execution.phase)
      ) {
        startCancel(tabId, runId, latest.execution.executionId);
      }
    } catch (error) {
      const apiError = toApiError(error);
      const current = controller.getTab(tabId);
      if (current === null) return;
      let failedInPlace = false;
      if (current.execution !== null && current.execution.runId === runId) {
        const previous = current.execution;
        if (
          previous.eventCount === 0 &&
          previous.executionId === null &&
          !isTerminalPhase(previous.phase)
        ) {
          controller.updateTab(tabId, (target) =>
            target.execution?.runId === runId ? { ...target, execution: null } : target,
          );
        } else {
          failedInPlace = !isTerminalPhase(previous.phase);
          if (failedInPlace) {
            const failedExecutionId = previous.executionId ?? boundExecutionId;
            if (failedExecutionId !== null) triggerTerminalSideEffects(failedExecutionId);
          }
          controller.updateTab(tabId, (target) => withTabExecuteRejection(target, runId, apiError));
        }
      }
      const latest = controller.getTab(tabId);
      if (latest === null) return;
      if (latest.closing) {
        controller.closeTabNow(tabId);
        return;
      }
      if (latest.contextEpoch !== contextAtStart) return;
      const active = controller.getActive().id === tabId;
      if (!active) {
        if (apiError.fieldErrors.length > 0) {
          pushBackgroundError(
            tabDisplayTitle(latest, optionsRef.current.t('requestTab')),
            apiError,
            'requestInvalidFields',
            false,
          );
        } else if (failedInPlace) {
          pushBackgroundError(
            tabDisplayTitle(latest, optionsRef.current.t('requestTab')),
            apiError,
            undefined,
            true,
          );
        } else {
          optionsRef.current.pushToast({
            key: 'request',
            tone: 'error',
            message: {
              kind: 'tabError',
              title: tabDisplayTitle(latest, optionsRef.current.t('requestTab')),
              error: apiError,
            },
          });
        }
        return;
      }
      if (apiError.fieldErrors.length > 0) {
        optionsRef.current.pushToast({
          key: 'field',
          tone: 'error',
          message: { kind: 'fields', error: apiError },
        });
        optionsRef.current.focusUnresolvedVariableField(apiError);
      } else if (failedInPlace) {
        optionsRef.current.pushToast({
          key: 'execute',
          tone: 'error',
          message: { kind: 'api', error: apiError, showCode: true },
        });
      } else {
        optionsRef.current.pushToast({
          key: 'request',
          tone: 'error',
          message: { kind: 'api', error: apiError },
        });
      }
    }
  }, [
    announceExecutionTerminal,
    pushBackgroundError,
    startCancel,
    tabsController,
    triggerTerminalSideEffects,
  ]);

  const handleCancel = useCallback(() => {
    const controller = tabsController;
    const tab = controller.getActive();
    const current = tab.execution;
    if (current === null || isTerminalPhase(current.phase)) return;
    if (current.cancelRequested || current.cancelInFlight) return;
    const next = applyCancelIntent(current);
    if (next === current) return;
    controller.updateTab(tab.id, (target) => withTabCancelIntent(target, current.runId));
    if (next.executionId !== null) startCancel(tab.id, next.runId, next.executionId);
  }, [startCancel, tabsController]);

  const cancelForClose = useCallback(
    (tabId: string) => {
      const controller = tabsController;
      const tab = controller.getTab(tabId);
      if (tab === null) return;
      const current = tab.execution;
      if (current === null || isTerminalPhase(current.phase)) {
        controller.closeTabNow(tabId);
        return;
      }
      controller.markClosing(tabId, true);
      if (current.cancelRequested || current.cancelInFlight) {
        if (current.executionId !== null && !current.cancelInFlight) {
          startCancel(tabId, current.runId, current.executionId);
        }
        return;
      }
      controller.updateTab(tabId, (target) =>
        target.execution?.runId === current.runId
          ? { ...target, closing: true, execution: applyCancelIntent(target.execution) }
          : target,
      );
      if (current.executionId !== null) startCancel(tabId, current.runId, current.executionId);
    },
    [startCancel, tabsController],
  );

  return { handleExecute, handleCancel, cancelForClose };
}

function desktopClientRequestExecute(
  params: Parameters<typeof desktopClient.requestExecute>[0],
  onEvent: Parameters<typeof desktopClient.requestExecute>[1],
) {
  return desktopClient.requestExecute(params, onEvent);
}
function desktopClientRequestCancel(executionId: string) {
  return desktopClient.requestCancel({ executionId });
}
