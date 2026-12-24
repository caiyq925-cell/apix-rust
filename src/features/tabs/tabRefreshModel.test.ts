import { describe, expect, it } from 'vitest';
import { newExecutionState } from '../../workbench';
import { createBlankTab, createTabFromDefinition, setTabExecution } from './tabModel';
import {
  isWorkspaceIdChanged,
  needsRefreshConfirm,
  runningExecutionIdsForRefresh,
  summarizeTabsForRefresh,
} from './tabRefreshModel';
import type { RequestDefinition } from '../../contract/generated';
import type { TabState } from './types';

function definition(id: string): RequestDefinition {
  return {
    formatVersion: 1,
    id,
    revision: 'rev-1',
    method: 'GET',
    url: `http://api.test/${id}`,
    query: [],
    headers: [],
    bodyKind: 'none',
    body: '',
    formFields: [],
    preRequestScript: null,
    postResponseScript: null,
    timeoutMs: '30000',
    authRef: null,
    authMode: 'inherit',
    pathParams: [],
    multipartFields: [],
    bodyFileName: null,
    graphqlVariables: '',
    graphqlOperationName: null,
    variables: [],
  };
}

function runningTab(id: string, executionId: string | null): TabState {
  let tab = setTabExecution(createTabFromDefinition(id, definition(id)), newExecutionState(1));
  if (executionId !== null) {
    tab = {
      ...tab,
      execution: tab.execution === null ? null : { ...tab.execution, executionId },
    };
  }
  return tab;
}

describe('V0.1-012 S2b tab refresh model', () => {
  it('summarizes clear tabs as not needing confirmation', () => {
    const counts = summarizeTabsForRefresh([
      createTabFromDefinition('a', definition('a')),
      createBlankTab('b', null),
    ]);
    expect(counts).toEqual({ dirtyCount: 0, savingCount: 0, runningCount: 0 });
    expect(needsRefreshConfirm(counts)).toBe(false);
  });

  it('counts dirty, saving and running tabs independently', () => {
    const dirty = { ...createTabFromDefinition('a', definition('a')), dirty: true };
    const saving = { ...createTabFromDefinition('b', definition('b')), saving: true };
    const both = { ...createTabFromDefinition('c', definition('c')), dirty: true, saving: true };
    const running = runningTab('d', 'exec-d');
    const counts = summarizeTabsForRefresh([dirty, saving, both, running]);
    expect(counts).toEqual({ dirtyCount: 3, savingCount: 2, runningCount: 1 });
    expect(needsRefreshConfirm(counts)).toBe(true);
    expect(needsRefreshConfirm({ dirtyCount: 0, savingCount: 1, runningCount: 0 })).toBe(true);
    expect(needsRefreshConfirm({ dirtyCount: 0, savingCount: 0, runningCount: 1 })).toBe(true);
  });

  it('collects unique running execution ids and skips terminal or unbound tabs', () => {
    const unbound = runningTab('a', null);
    const bound = runningTab('b', 'exec-b');
    const duplicate = runningTab('c', 'exec-b');
    const terminal = {
      ...runningTab('d', 'exec-d'),
      execution: {
        ...(runningTab('d', 'exec-d').execution as NonNullable<TabState['execution']>),
        phase: 'completed' as const,
      },
    };
    expect(runningExecutionIdsForRefresh([unbound, bound, duplicate, terminal])).toEqual([
      'exec-b',
    ]);
    expect(runningExecutionIdsForRefresh([unbound])).toEqual([]);
  });

  it('detects workspace id changes', () => {
    expect(isWorkspaceIdChanged('ws-1', 'ws-1')).toBe(false);
    expect(isWorkspaceIdChanged('ws-1', 'ws-2')).toBe(true);
    expect(isWorkspaceIdChanged(null, 'ws-1')).toBe(true);
  });
});
