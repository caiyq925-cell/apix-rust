import { describe, expect, it } from 'vitest';
import { PREVIEW_LIMIT_BYTES, type RequestDefinition } from '../../contract/generated';
import { draftFromDefinition, newExecutionState } from '../../workbench';
import {
  activateTabState,
  applyDraftEdit,
  applyLoadSuccess,
  applyRenameSuccess,
  applySaveSuccess,
  clearTabAuthRef,
  closeTabState,
  createBlankTab,
  createTabFromDefinition,
  findOpenTabByRequestId,
  isPristineBlankTab,
  needsCloseConfirm,
  removeTabsForRequestState,
  resetTabsState,
  setTabEditorTab,
  setTabExecution,
  setTabResponseTab,
  setTabResponseView,
  switchTabBodyKind,
  tabDisplayTitle,
  tabRunning,
  updateViewerPatch,
  withTabCancelError,
  withTabCancelIntent,
  withTabCancelResult,
  withTabBeginCancel,
  withTabExecuteRejection,
  withTabExecuteResponse,
  withTabExecutionEvent,
} from './tabModel';
import type { TabState, TabsState } from './types';

function definition(id: string, revision = 'rev-1'): RequestDefinition {
  return {
    formatVersion: 1,
    id,
    name: `Name ${id}`,
    revision,
    method: 'GET',
    url: `http://127.0.0.1:8787/${id}`,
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

function blank(id: string): TabState {
  return createBlankTab(id, null);
}

describe('V0.1-012 S2a tab state model', () => {
  it('creates a pristine blank tab and only reuses it while it stays pristine', () => {
    const tab = blank('tab-1');
    expect(tab.draft.method).toBe('GET');
    expect(tab.draft.id).toBeNull();
    expect(isPristineBlankTab(tab)).toBe(true);
    expect(needsCloseConfirm(tab)).toBe(false);
    expect(tabDisplayTitle(tab, 'Request')).toBe('Request');

    expect(isPristineBlankTab(applyDraftEdit(tab, (draft) => ({ ...draft, url: 'x' })))).toBe(
      false,
    );
    expect(isPristineBlankTab(setTabExecution(tab, newExecutionState(1)))).toBe(false);
    expect(
      isPristineBlankTab({
        ...tab,
        placement: { collectionId: 'c', parentFolderId: null, index: null, baseRevision: null },
      }),
    ).toBe(true);
  });

  it('builds a loaded tab from a definition with independent generations', () => {
    const tab = createTabFromDefinition('tab-2', definition('req-a'));
    expect(tab.requestId).toBe('req-a');
    expect(tab.pristine).toBe(false);
    expect(tab.dirty).toBe(false);
    expect(tab.draft.baseRevision).toBe('rev-1');
    expect(tab.contextEpoch).toBe(1);
    expect(tab.contentVersion).toBe(1);
    expect(isPristineBlankTab(tab)).toBe(false);
    expect(tabDisplayTitle(tab, 'Request')).toBe('http://127.0.0.1:8787/req-a');
  });

  it('activates existing tabs and ignores unknown ids', () => {
    const blankTab = blank('tab-1');
    const loaded = createTabFromDefinition('tab-2', definition('req-a'));
    const state: TabsState = { tabs: [blankTab, loaded], activeTabId: blankTab.id };
    const activated = activateTabState(state, loaded.id);
    expect(activated.activeTabId).toBe('tab-2');
    expect(activateTabState(activated, loaded.id)).toBe(activated);
    expect(activateTabState(activated, 'missing')).toBe(activated);
  });

  it('closes the active tab to the right, then left, and the last tab to a blank tab', () => {
    const a = createTabFromDefinition('a', definition('req-a'));
    const b = createTabFromDefinition('b', definition('req-b'));
    const c = createTabFromDefinition('c', definition('req-c'));
    let created = 0;
    const makeBlank = () => {
      created += 1;
      return blank(`blank-${created}`);
    };
    const state: TabsState = { tabs: [a, b, c], activeTabId: 'b' };
    const closeB = closeTabState(state, 'b', makeBlank);
    expect(closeB.closed).toBe(true);
    expect(closeB.wasActive).toBe(true);
    expect(closeB.state.tabs.map((tab) => tab.id)).toEqual(['a', 'c']);
    expect(closeB.state.activeTabId).toBe('c');

    const closeA = closeTabState({ tabs: [a, b, c], activeTabId: 'a' }, 'a', makeBlank);
    expect(closeA.state.activeTabId).toBe('b');

    const closeC = closeTabState({ tabs: [a, b, c], activeTabId: 'c' }, 'c', makeBlank);
    expect(closeC.state.activeTabId).toBe('b');

    const closeInactive = closeTabState({ tabs: [a, b, c], activeTabId: 'a' }, 'c', makeBlank);
    expect(closeInactive.wasActive).toBe(false);
    expect(closeInactive.state.activeTabId).toBe('a');

    const last = closeTabState({ tabs: [a], activeTabId: 'a' }, 'a', makeBlank);
    expect(last.state.tabs).toHaveLength(1);
    expect(last.state.tabs[0].id).toBe('blank-1');
    expect(isPristineBlankTab(last.state.tabs[0])).toBe(true);
    expect(last.state.activeTabId).toBe('blank-1');
    expect(created).toBe(1);

    expect(closeTabState(state, 'missing', makeBlank).closed).toBe(false);
  });

  it('removes every tab bound to a deleted request and falls back like a close', () => {
    const a = createTabFromDefinition('a', definition('req-a'));
    const b = createTabFromDefinition('b', definition('req-b'));
    const c = createTabFromDefinition('c', definition('req-a'));
    const removed = removeTabsForRequestState({ tabs: [a, b, c], activeTabId: 'c' }, 'req-a', () =>
      blank('blank-1'),
    );
    expect(removed.closed).toBe(true);
    expect(removed.wasActive).toBe(true);
    expect(removed.state.tabs.map((tab) => tab.id)).toEqual(['b']);
    expect(removed.state.activeTabId).toBe('b');

    const last = removeTabsForRequestState({ tabs: [a], activeTabId: 'a' }, 'req-a', () =>
      blank('blank-2'),
    );
    expect(last.state.tabs[0].id).toBe('blank-2');
    expect(isPristineBlankTab(last.state.tabs[0])).toBe(true);
  });

  it('marks dirty, saving and running tabs as needing close confirmation', () => {
    const clean = createTabFromDefinition('a', definition('req-a'));
    expect(needsCloseConfirm(clean)).toBe(false);
    expect(needsCloseConfirm({ ...clean, dirty: true })).toBe(true);
    expect(needsCloseConfirm({ ...clean, saving: true })).toBe(true);
    const running = setTabExecution(clean, newExecutionState(1));
    expect(tabRunning(running)).toBe(true);
    expect(needsCloseConfirm(running)).toBe(true);
  });

  it('applies load success with fresh generations and cleared response context', () => {
    let tab = createTabFromDefinition('a', definition('req-a'));
    tab = applyDraftEdit(tab, (draft) => ({ ...draft, url: 'http://edited' }));
    tab = setTabResponseTab(tab, 'headers');
    tab = setTabResponseView(tab, 'formatted');
    tab = updateViewerPatch(tab, { bodySearch: 'needle', showPreview: true });
    tab = switchTabBodyKind(tab, 'json');
    tab = applyDraftEdit(tab, (draft) => ({ ...draft, body: '{"a":1}' }));
    tab = {
      ...tab,
      historyDetail: null,
      historyDetailSeq: 3,
      exampleResponseView: {
        requestId: 'req-a',
        exampleId: 'ex-1',
        name: 'Example',
        response: {
          status: 200,
          headers: [],
          body: 'ok',
          bodyTruncated: false,
          bodyInvalidUtf8: false,
          bodyBytes: '2',
          durationMs: '1',
        },
      },
      execution: newExecutionState(1),
    };
    const epochBefore = tab.contextEpoch;
    const versionBefore = tab.contentVersion;
    const loaded = applyLoadSuccess(tab, definition('req-a', 'rev-2'));
    expect(loaded.draft.baseRevision).toBe('rev-2');
    expect(loaded.draft.bodyKind).toBe('none');
    expect(loaded.dirty).toBe(false);
    expect(loaded.contextEpoch).toBe(epochBefore + 1);
    expect(loaded.contentVersion).toBe(versionBefore + 1);
    expect(loaded.bodyCache).toEqual({});
    expect(loaded.viewer).toEqual({
      showPreview: false,
      bodySearch: '',
      bodySearchIndex: 0,
      bodyFilter: '',
      wrapBody: false,
    });
    expect(loaded.execution).toBeNull();
    expect(loaded.exampleResponseView).toBeNull();
    expect(loaded.historyDetail).toBeNull();
    expect(loaded.historyDetailSeq).toBe(4);
    expect(loaded.responseView).toBe('raw');
    expect(loaded.responseTab).toBe('headers');
  });

  it('keeps independent body caches per tab when switching body kinds', () => {
    const base = createTabFromDefinition('a', definition('req-a'));
    let a = switchTabBodyKind(base, 'json');
    a = applyDraftEdit(a, (draft) => ({ ...draft, body: '{"x":1}' }));
    a = switchTabBodyKind(a, 'raw');
    a = applyDraftEdit(a, (draft) => ({ ...draft, body: 'plain text' }));
    a = switchTabBodyKind(a, 'json');
    expect(a.draft.body).toBe('{"x":1}');
    a = switchTabBodyKind(a, 'raw');
    expect(a.draft.body).toBe('plain text');
    const b = switchTabBodyKind(createTabFromDefinition('b', definition('req-b')), 'json');
    expect(b.draft.body).toBe('');
    expect(b.bodyCache).toEqual({});
  });

  it('applies save success to the owning tab and preserves newer edits', () => {
    const saved = definition('req-a', 'rev-2');
    const clean = createTabFromDefinition('a', definition('req-a'));
    const savedClean = applySaveSuccess(clean, saved, clean.contentVersion, null);
    expect(savedClean.dirty).toBe(false);
    expect(savedClean.draft.baseRevision).toBe('rev-2');

    let edited = applyDraftEdit(clean, (draft) => ({ ...draft, url: 'http://newer' }));
    edited = {
      ...edited,
      placement: { collectionId: 'c', parentFolderId: null, index: null, baseRevision: null },
    };
    const newer = applySaveSuccess(edited, saved, clean.contentVersion, edited.placement);
    expect(newer.draft.url).toBe('http://newer');
    expect(newer.dirty).toBe(true);
    expect(newer.requestId).toBe('req-a');
    expect(newer.draft.baseRevision).toBe('rev-2');
    expect(newer.placement).toBeNull();
  });

  it('syncs rename to clean tabs fully and to dirty tabs without losing content', () => {
    const clean = createTabFromDefinition('a', definition('req-a'));
    const dirty = applyDraftEdit(createTabFromDefinition('b', definition('req-a')), (draft) => ({
      ...draft,
      url: 'http://unsaved',
    }));
    const renamed = { ...definition('req-a', 'rev-2'), name: 'Renamed' };
    const nextClean = applyRenameSuccess(clean, renamed, true, clean.contentVersion);
    expect(nextClean.draft.name).toBe('Renamed');
    expect(nextClean.draft.baseRevision).toBe('rev-2');
    expect(nextClean.dirty).toBe(false);
    const nextDirty = applyRenameSuccess(dirty, renamed, false, dirty.contentVersion);
    expect(nextDirty.draft.name).toBe('Renamed');
    expect(nextDirty.draft.baseRevision).toBe('rev-2');
    expect(nextDirty.draft.url).toBe('http://unsaved');
    expect(nextDirty.dirty).toBe(true);
  });

  it('clears authRef only on tabs bound to the deleted config', () => {
    const a = applyDraftEdit(createTabFromDefinition('a', definition('req-a')), (draft) => ({
      ...draft,
      authRef: 'auth-1',
      authMode: 'config',
    }));
    const b = applyDraftEdit(createTabFromDefinition('b', definition('req-b')), (draft) => ({
      ...draft,
      authRef: 'auth-2',
      authMode: 'config',
    }));
    const clearedA = clearTabAuthRef(a, 'auth-1');
    expect(clearedA.draft.authRef).toBeNull();
    expect(clearedA.draft.authMode).toBe('none');
    expect(clearedA.dirty).toBe(true);
    expect(clearedA.contentVersion).toBe(a.contentVersion + 1);
    expect(clearTabAuthRef(b, 'auth-1')).toBe(b);
  });

  it('routes execution events by runId and executionId with early/late isolation', () => {
    let tab = setTabExecution(
      createTabFromDefinition('a', definition('req-a')),
      newExecutionState(1),
    );
    // Mismatched runId is ignored.
    expect(withTabExecutionEvent(tab, 2, started('exec-1', 1))).toBe(tab);
    // First event binds executionId.
    tab = withTabExecutionEvent(tab, 1, started('exec-1', 1));
    expect(tab.execution?.phase).toBe('running');
    expect(tab.execution?.executionId).toBe('exec-1');
    // Another executionId is stale.
    expect(withTabExecutionEvent(tab, 1, started('exec-other', 2))).toBe(tab);

    // Terminal before execute resolves keeps terminal and settles handshake on resolve.
    tab = withTabExecutionEvent(tab, 1, {
      type: 'completed',
      executionId: 'exec-1',
      sequence: '2',
      timestamp: '2026-12-24T00:00:00Z',
      statusCode: 200,
      durationMs: '5',
      bodySizeBytes: '2',
      previewTruncated: false,
      previewInvalidUtf8: false,
    });
    expect(tab.execution?.phase).toBe('completed');
    tab = withTabExecuteResponse(tab, 1, 'exec-1');
    expect(tab.execution?.phase).toBe('completed');
    expect(tab.execution?.handshake).toBe('settled');
    // Late events after terminal are ignored.
    expect(withTabExecutionEvent(tab, 1, preview('exec-1', 3, 'late'))).toBe(tab);
    // Execute response for another run is ignored.
    expect(withTabExecuteResponse(tab, 2, 'exec-1')).toBe(tab);
  });

  it('applies execute rejection, cancel intent, cancel result and cancel error per tab', () => {
    const tab = setTabExecution(
      createTabFromDefinition('a', definition('req-a')),
      newExecutionState(4),
    );
    const error = {
      code: 'IPC_ERROR',
      message: 'boom',
      retryable: true,
      fieldErrors: [],
      details: null,
    };
    const rejected = withTabExecuteRejection(tab, 4, error);
    expect(rejected.execution?.phase).toBe('failed');
    expect(rejected.execution?.handshake).toBe('settled');
    expect(withTabExecuteRejection(tab, 5, error)).toBe(tab);

    let running = withTabExecutionEvent(tab, 4, started('exec-4', 1));
    running = withTabCancelIntent(running, 4);
    expect(running.execution?.cancelRequested).toBe(true);
    expect(running.execution?.phase).toBe('running');

    let cancelling = withTabBeginCancel(running, 4);
    expect(cancelling.execution?.cancelInFlight).toBe(true);
    cancelling = withTabCancelResult(cancelling, 4, 'exec-4', 'requested');
    expect(cancelling.execution?.phase).toBe('cancelling');
    expect(cancelling.execution?.cancelInFlight).toBe(false);

    let alreadyFinished = withTabBeginCancel(running, 4);
    alreadyFinished = withTabCancelResult(alreadyFinished, 4, 'exec-4', 'alreadyFinished');
    expect(alreadyFinished.execution?.phase).toBe('running');
    expect(alreadyFinished.execution?.cancelOutcome).toBe('alreadyFinished');

    const failedCancel = withTabCancelError(
      {
        ...cancelling,
        execution:
          cancelling.execution === null ? null : { ...cancelling.execution, cancelInFlight: true },
      },
      4,
      'exec-4',
    );
    expect(failedCancel.execution?.cancelRequested).toBe(false);
    expect(failedCancel.execution?.cancelInFlight).toBe(false);
    // Wrong executionId / runId never mutates the tab.
    expect(withTabCancelResult(cancelling, 4, 'exec-other', 'requested')).toBe(cancelling);
    expect(withTabCancelResult(cancelling, 9, 'exec-4', 'requested')).toBe(cancelling);
  });

  it('caps preview and tracks viewer/response UI state per tab', () => {
    let tab = setTabExecution(
      createTabFromDefinition('a', definition('req-a')),
      newExecutionState(1),
    );
    tab = withTabExecutionEvent(tab, 1, started('exec-1', 1));
    tab = withTabExecutionEvent(
      tab,
      1,
      preview('exec-1', 2, 'x'.repeat(PREVIEW_LIMIT_BYTES + 10), true),
    );
    expect(tab.execution?.preview.length).toBe(PREVIEW_LIMIT_BYTES);
    expect(tab.execution?.previewTruncated).toBe(true);
    const viewer = updateViewerPatch(tab, { bodyFilter: 'abc', wrapBody: true });
    expect(viewer.viewer.bodyFilter).toBe('abc');
    expect(viewer.viewer.wrapBody).toBe(true);
    expect(tab.viewer.bodyFilter).toBe('');
    const edited = setTabEditorTab(tab, 'body');
    expect(edited.editorTab).toBe('body');
    expect(setTabEditorTab(edited, 'body')).toBe(edited);
    expect(setTabResponseTab(edited, 'body')).toBe(edited);
  });

  it('finds only non-closing open tabs by request id and resets to a single blank tab', () => {
    const a = { ...createTabFromDefinition('a', definition('req-a')), closing: true };
    const b = createTabFromDefinition('b', definition('req-b'));
    expect(findOpenTabByRequestId([a, b], 'req-a')).toBeNull();
    expect(findOpenTabByRequestId([a, b], 'req-b')).toBe(b);
    const state = resetTabsState(blank('tab-9'));
    expect(state.tabs.map((tab) => tab.id)).toEqual(['tab-9']);
    expect(state.activeTabId).toBe('tab-9');
    expect(draftFromDefinition(definition('req-a')).baseRevision).toBe('rev-1');
  });
});

function started(executionId: string, sequence: number) {
  return {
    type: 'started' as const,
    executionId,
    sequence: String(sequence),
    timestamp: '2026-12-24T00:00:00Z',
  };
}

function preview(executionId: string, sequence: number, text: string, truncated = false) {
  return {
    type: 'preview' as const,
    executionId,
    sequence: String(sequence),
    timestamp: '2026-12-24T00:00:00Z',
    text,
    truncated,
    invalidUtf8: false,
  };
}
