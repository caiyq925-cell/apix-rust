import { isActiveExecution } from '../../workbench';
import { tabRunning } from './tabModel';
import type { TabState } from './types';

export interface TabRefreshCounts {
  dirtyCount: number;
  savingCount: number;
  runningCount: number;
}

/** Summarizes which tabs require the refresh confirmation before rebuilding. */
export function summarizeTabsForRefresh(tabs: TabState[]): TabRefreshCounts {
  let dirtyCount = 0;
  let savingCount = 0;
  let runningCount = 0;
  for (const tab of tabs) {
    if (tab.saving) savingCount += 1;
    if (tab.dirty || tab.saving) dirtyCount += 1;
    if (tabRunning(tab)) runningCount += 1;
  }
  return { dirtyCount, savingCount, runningCount };
}

export function needsRefreshConfirm(counts: TabRefreshCounts): boolean {
  return counts.dirtyCount > 0 || counts.savingCount > 0 || counts.runningCount > 0;
}

export function runningExecutionIdsForRefresh(tabs: TabState[]): string[] {
  const ids: string[] = [];
  for (const tab of tabs) {
    const execution = tab.execution;
    if (
      execution !== null &&
      isActiveExecution(execution) &&
      execution.executionId !== null &&
      !ids.includes(execution.executionId)
    ) {
      ids.push(execution.executionId);
    }
  }
  return ids;
}

export function isWorkspaceIdChanged(
  currentWorkspaceId: string | null,
  nextWorkspaceId: string,
): boolean {
  return currentWorkspaceId !== nextWorkspaceId;
}
