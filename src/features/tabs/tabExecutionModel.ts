import type { ExecutionEvent } from '../../contract/generated';
import {
  applyCancelError,
  applyCancelIntent,
  applyCancelResult,
  applyExecuteRejection,
  applyExecuteResponse,
  applyExecutionEvent,
  beginCancelRequest,
  type ExecutionState,
  isTerminalPhase,
  newExecutionState,
} from '../../workbench';
import type { TabState } from './types';

export function setTabExecution(tab: TabState, execution: ExecutionState | null): TabState {
  if (tab.execution === execution) return tab;
  return { ...tab, execution };
}

export function withTabExecutionEvent(
  tab: TabState,
  runId: number,
  event: ExecutionEvent,
): TabState {
  const current = tab.execution;
  if (current === null || current.runId !== runId) return tab;
  const next = applyExecutionEvent(current, event);
  if (next === current) return tab;
  return { ...tab, execution: next };
}

export function withTabExecuteResponse(
  tab: TabState,
  runId: number,
  executionId: string,
): TabState {
  const current = tab.execution;
  if (current === null || current.runId !== runId) return tab;
  const next = applyExecuteResponse(current, executionId);
  return next === current ? tab : { ...tab, execution: next };
}

export function withTabExecuteRejection(
  tab: TabState,
  runId: number,
  error: Parameters<typeof applyExecuteRejection>[1],
): TabState {
  const current = tab.execution;
  if (current === null || current.runId !== runId) return tab;
  const next = applyExecuteRejection(current, error);
  return next === current ? tab : { ...tab, execution: next };
}

export function withTabCancelIntent(tab: TabState, runId: number): TabState {
  const current = tab.execution;
  if (current === null || current.runId !== runId) return tab;
  const next = applyCancelIntent(current);
  return next === current ? tab : { ...tab, execution: next };
}

export function withTabBeginCancel(tab: TabState, runId: number): TabState {
  const current = tab.execution;
  if (current === null || current.runId !== runId) return tab;
  const next = beginCancelRequest(current);
  return next === current ? tab : { ...tab, execution: next };
}

export function withTabCancelResult(
  tab: TabState,
  runId: number,
  executionId: string,
  outcome: Parameters<typeof applyCancelResult>[2],
): TabState {
  const current = tab.execution;
  if (current === null || current.runId !== runId) return tab;
  const next = applyCancelResult(current, executionId, outcome);
  return next === current ? tab : { ...tab, execution: next };
}

export function withTabCancelError(tab: TabState, runId: number, executionId: string): TabState {
  const current = tab.execution;
  if (current === null || current.runId !== runId) return tab;
  const next = applyCancelError(current, executionId);
  return next === current ? tab : { ...tab, execution: next };
}

export function newTabExecution(runId: number): ExecutionState {
  return newExecutionState(runId);
}

export function isTabTerminal(tab: TabState): boolean {
  return tab.execution !== null && isTerminalPhase(tab.execution.phase);
}
