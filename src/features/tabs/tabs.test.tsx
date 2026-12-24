import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { desktopClient } from '../../contract/client';
import {
  apiError,
  cancelledEvent,
  closeButton,
  completedEvent,
  deferred,
  definition,
  definitions,
  findTreeRequest,
  flushMicrotasks,
  healthOk,
  mockExecutions,
  openViaTree,
  previewEvent,
  renderApp,
  startedEvent,
  tabByTitle,
  tabElements,
  toastByKey,
  urlInput,
  workspaceFixture,
} from './tabsTestSupport';
import type {
  HistoryItem,
  RequestDefinition,
  WorkspaceOpenResponse,
} from '../../contract/generated';

vi.mock('../../contract/client', () => ({
  desktopClient: {
    healthCheck: vi.fn(),
    workspaceOpen: vi.fn(),
    requestLoad: vi.fn(),
    requestSave: vi.fn(),
    requestExecute: vi.fn(),
    requestCancel: vi.fn(),
    historyList: vi.fn(),
    executionReadBody: vi.fn(),
    environmentList: vi.fn(),
    environmentCreate: vi.fn(),
    environmentUpdate: vi.fn(),
    environmentDelete: vi.fn(),
    environmentSetActive: vi.fn(),
    environmentSetSecret: vi.fn(),
    environmentClearSecret: vi.fn(),
    authList: vi.fn(),
    authCreate: vi.fn(),
    authUpdate: vi.fn(),
    authDelete: vi.fn(),
    authSetSecret: vi.fn(),
    authClearSecret: vi.fn(),
    treeAuthUpdate: vi.fn(),
    authOAuth2Begin: vi.fn(),
    authOAuth2Complete: vi.fn(),
    authOAuth2Acquire: vi.fn(),
    authOAuth2Refresh: vi.fn(),
    authOAuth2Clear: vi.fn(),
    collectionCreate: vi.fn(),
    collectionUpdate: vi.fn(),
    collectionDelete: vi.fn(),
    folderCreate: vi.fn(),
    folderUpdate: vi.fn(),
    folderDelete: vi.fn(),
    treeMove: vi.fn(),
    requestDelete: vi.fn(),
    exampleList: vi.fn(),
    exampleLoad: vi.fn(),
    exampleSave: vi.fn(),
    exampleDelete: vi.fn(),
    globalsLoad: vi.fn(),
    globalsUpdate: vi.fn(),
    collectionVariablesLoad: vi.fn(),
    collectionVariablesUpdate: vi.fn(),
    networkLoad: vi.fn(),
    networkUpdate: vi.fn(),
    networkCertificateSet: vi.fn(),
    networkCertificateClear: vi.fn(),
    cookieJarList: vi.fn(),
    cookieJarClear: vi.fn(),
    importPlanCreate: vi.fn(),
    importPlanDiscard: vi.fn(),
    importApply: vi.fn(),
    requestExportCurl: vi.fn(),
  },
  createEventChannel: vi.fn(),
}));

beforeEach(() => {
  vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue(healthOk);
  vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspaceFixture());
  vi.mocked(desktopClient.requestLoad)
    .mockReset()
    .mockImplementation(async ({ requestId }) => {
      const found = definitions[requestId];
      if (found === undefined) throw apiError('REQUEST_NOT_FOUND', 'missing request');
      return found;
    });
  vi.mocked(desktopClient.requestSave)
    .mockReset()
    .mockImplementation(async ({ draft }) => ({
      ...definitions['req-a'],
      ...draft,
      id: draft.id ?? 'req-new',
      name: draft.name,
      revision: 'rev-saved',
    }));
  vi.mocked(desktopClient.requestExecute).mockReset().mockResolvedValue({ executionId: 'exec-1' });
  vi.mocked(desktopClient.requestCancel).mockReset().mockResolvedValue({
    executionId: 'exec-1',
    outcome: 'requested',
  });
  vi.mocked(desktopClient.historyList)
    .mockReset()
    .mockResolvedValue({ items: [], nextCursor: null });
  vi.mocked(desktopClient.executionReadBody).mockReset();
  vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue({
    environments: [],
    activeEnvironmentId: null,
  });
  vi.mocked(desktopClient.authList).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.exampleList).mockReset().mockResolvedValue({
    requestId: 'req-a',
    examples: [],
  });
  vi.mocked(desktopClient.exampleDelete).mockReset();
  vi.mocked(desktopClient.globalsLoad)
    .mockReset()
    .mockResolvedValue({ variables: [], revision: null });
  vi.mocked(desktopClient.collectionVariablesLoad)
    .mockReset()
    .mockResolvedValue({ variables: [], revision: null });
  vi.mocked(desktopClient.collectionVariablesUpdate)
    .mockReset()
    .mockImplementation(async ({ variables }) => ({ variables, revision: 'rev-saved' }));
  vi.mocked(desktopClient.globalsUpdate)
    .mockReset()
    .mockImplementation(async ({ variables }) => ({ variables, revision: 'rev-saved' }));
  vi.mocked(desktopClient.networkLoad)
    .mockReset()
    .mockResolvedValue({
      revision: null,
      settings: {
        followRedirects: true,
        maxRedirects: 5,
        preserveMethodOnRedirect: false,
        preserveAuthorizationOnCrossHost: false,
        removeRefererOnRedirect: true,
        retry: {
          maxAttempts: 1,
          backoffMs: '100',
          maxBackoffMs: '1000',
          jitter: false,
          totalDeadlineMs: null,
          allowNonIdempotent: false,
        },
        tls: { insecureSkipVerify: false },
        proxy: { mode: 'none', url: null, noProxy: [] },
        cookieJar: { enabled: true, domainsAllowlist: [] },
      },
      certificates: { caConfigured: false, clientIdentityConfigured: false },
    });
  vi.mocked(desktopClient.cookieJarList).mockReset().mockResolvedValue({ cookies: [] });
  vi.mocked(desktopClient.requestDelete).mockReset();
  vi.mocked(desktopClient.treeMove).mockReset();
  vi.mocked(desktopClient.collectionCreate).mockReset();
  vi.mocked(desktopClient.collectionUpdate).mockReset();
  vi.mocked(desktopClient.collectionDelete).mockReset();
  vi.mocked(desktopClient.folderCreate).mockReset();
  vi.mocked(desktopClient.folderUpdate).mockReset();
  vi.mocked(desktopClient.folderDelete).mockReset();
  Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
  window.localStorage.removeItem('apix.workbench.splitRatio');
  window.localStorage.removeItem('apix.tree.collapsed');
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  window.localStorage.removeItem('apix.workbench.splitRatio');
  window.localStorage.removeItem('apix.tree.collapsed');
});

vi.setConfig({ testTimeout: 30000 });

describe('V0.1-012 S2a multi-tab drafts and execution context', () => {
  it('opens requests into independent tabs, reuses pristine blanks and switches with zero loads', async () => {
    await renderApp();
    expect(tabElements()).toHaveLength(1);
    expect(tabByTitle(/GET http:\/\/api\.test\/a/).getAttribute('aria-selected')).toBe('true');

    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    await openViaTree(/api\.test\/c/, 'http://api.test/c');
    expect(tabElements()).toHaveLength(3);
    const loadCalls = vi.mocked(desktopClient.requestLoad).mock.calls.length;
    expect(loadCalls).toBe(3);

    // S1 search opens another request in its own tab too.
    fireEvent.change(screen.getByLabelText('搜索请求'), { target: { value: '/d' } });
    fireEvent.click(await screen.findByRole('button', { name: /DELETE http:\/\/api\.test\/d/ }));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/d'));
    expect(tabElements()).toHaveLength(4);
    expect(vi.mocked(desktopClient.requestLoad).mock.calls.length).toBe(loadCalls + 1);
    fireEvent.click(screen.getByRole('button', { name: '清除过滤' }));

    // Draft, editor tab and response tab are independent per tab.
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/d-edited' } });
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'raw' } });
    fireEvent.change(screen.getByLabelText('正文内容'), { target: { value: 'body-d' } });
    fireEvent.click(screen.getByRole('tab', { name: '响应头' }));

    fireEvent.click(tabByTitle(/GET http:\/\/api\.test\/a/));
    expect(urlInput().value).toBe('http://api.test/a');
    expect(screen.getByRole('tab', { name: '请求头' }).getAttribute('aria-selected')).toBe('true');
    expect(screen.getByRole('tab', { name: '响应正文' }).getAttribute('aria-selected')).toBe(
      'true',
    );
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-edited' } });

    fireEvent.click(tabByTitle(/DELETE http:\/\/api\.test\/d-edited/));
    expect(urlInput().value).toBe('http://api.test/d-edited');
    expect(screen.getByRole('tab', { name: '请求正文' }).getAttribute('aria-selected')).toBe(
      'true',
    );
    expect((screen.getByLabelText('正文类型') as HTMLSelectElement).value).toBe('raw');
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).toBe('body-d');
    expect(screen.getByRole('tab', { name: '响应头' }).getAttribute('aria-selected')).toBe('true');
    expect(tabByTitle(/d-edited/).getAttribute('data-dirty')).toBe('true');

    fireEvent.click(tabByTitle(/GET http:\/\/api\.test\/a-edited/));
    expect(urlInput().value).toBe('http://api.test/a-edited');
    expect(screen.getByRole('tab', { name: '请求头' }).getAttribute('aria-selected')).toBe('true');
    expect(tabByTitle(/a-edited/).getAttribute('data-dirty')).toBe('true');
    expect(tabByTitle(/api\.test\/b/).getAttribute('data-dirty')).toBe('false');

    // Clicking an already-open tree request activates its tab without request_load.
    const loadsBeforeActivate = vi.mocked(desktopClient.requestLoad).mock.calls.length;
    fireEvent.click(findTreeRequest(/api\.test\/b/));
    await flushMicrotasks();
    expect(urlInput().value).toBe('http://api.test/b');
    expect(vi.mocked(desktopClient.requestLoad).mock.calls.length).toBe(loadsBeforeActivate);
    expect(screen.queryByRole('alertdialog')).toBeNull();

    // A pristine blank tab is reused when opening an unopened request.
    fireEvent.click(screen.getByRole('button', { name: '新建标签页' }));
    expect(urlInput().value).toBe('');
    const countWithBlank = tabElements().length;
    await openViaTree(/api\.test\/e/, 'http://api.test/e');
    expect(tabElements()).toHaveLength(countWithBlank);
    expect(tabByTitle(/PATCH http:\/\/api\.test\/e/)).toBeTruthy();
    expect(document.querySelectorAll('.tab-strip .tab-close')).toHaveLength(countWithBlank);
    expect(screen.getByLabelText('请求认证')).toBeTruthy();
  });

  it('confirms closing dirty or running tabs safely and falls back right then left to a blank tab', async () => {
    await renderApp();
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-dirty' } });
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    expect(tabByTitle(/a-dirty/).getAttribute('data-dirty')).toBe('true');

    // Closing a clean active tab falls back to the left neighbour and keeps A's draft.
    fireEvent.click(closeButton(tabByTitle(/api\.test\/b/)));
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    expect(urlInput().value).toBe('http://api.test/a-dirty');
    expect(screen.queryByRole('alertdialog')).toBeNull();

    await openViaTree(/api\.test\/c/, 'http://api.test/c');
    await openViaTree(/api\.test\/d/, 'http://api.test/d');
    // Closing inactive clean tab C keeps D active.
    fireEvent.click(closeButton(tabByTitle(/api\.test\/c/)));
    await waitFor(() => expect(tabElements()).toHaveLength(2));
    expect(tabByTitle(/api\.test\/d/).getAttribute('aria-selected')).toBe('true');
    // Closing active D falls back to A.
    fireEvent.click(closeButton(tabByTitle(/api\.test\/d/)));
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    expect(tabByTitle(/a-dirty/).getAttribute('aria-selected')).toBe('true');

    // Dirty close opens the unified confirm Toast with safe focus; Escape cancels and restores focus.
    const dirtyClose = closeButton(tabByTitle(/a-dirty/));
    dirtyClose.focus();
    fireEvent.click(dirtyClose);
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('关闭此标签会丢弃未保存的草稿');
    expect(dialog.textContent).toContain('http://api.test/a-dirty');
    const keep = within(dialog).getByRole('button', { name: '保留标签' });
    const accept = within(dialog).getByRole('button', { name: '确认关闭标签' });
    expect(document.activeElement).toBe(keep);
    fireEvent.keyDown(dialog, { key: 'Tab' });
    expect(document.activeElement).toBe(accept);
    fireEvent.keyDown(dialog, { key: 'Tab' });
    expect(document.activeElement).toBe(keep);
    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(tabElements()).toHaveLength(1);
    expect(urlInput().value).toBe('http://api.test/a-dirty');
    await waitFor(() => expect(document.activeElement).toBe(dirtyClose));

    // Language switch re-translates the confirm prompt but keeps the tab title data.
    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    fireEvent.click(dirtyClose);
    const englishDialog = await screen.findByRole('alertdialog');
    expect(englishDialog.textContent).toContain('Closing this tab discards its unsaved draft');
    expect(englishDialog.textContent).toContain('http://api.test/a-dirty');
    const keepEn = within(englishDialog).getByRole('button', { name: 'Keep tab' });
    expect(document.activeElement).toBe(keepEn);
    fireEvent.click(keepEn);
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    fireEvent.change(screen.getByLabelText('Language'), { target: { value: 'zh' } });

    // Accepting closes the last tab and creates a pristine blank tab.
    fireEvent.click(dirtyClose);
    const confirmDialog = await screen.findByRole('alertdialog');
    fireEvent.click(within(confirmDialog).getByRole('button', { name: '确认关闭标签' }));
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    expect(urlInput().value).toBe('');
    expect(tabByTitle(/GET 请求/).getAttribute('data-dirty')).toBe('false');
    expect(
      within(document.querySelector('.tab-strip') as HTMLElement).getByRole('tab'),
    ).toBeTruthy();
  });

  it('confirms closing an inactive dirty tab without disturbing the active tab', async () => {
    await renderApp();
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-dirty' } });
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    const inactiveClose = closeButton(tabByTitle(/a-dirty/));
    fireEvent.click(inactiveClose);
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('http://api.test/a-dirty');
    fireEvent.click(within(dialog).getByRole('button', { name: '保留标签' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(await waitFor(() => document.activeElement)).toBe(inactiveClose);
    expect(urlInput().value).toBe('http://api.test/b');
    expect(tabElements()).toHaveLength(2);

    fireEvent.click(inactiveClose);
    fireEvent.click(
      within(await screen.findByRole('alertdialog')).getByRole('button', { name: '确认关闭标签' }),
    );
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    expect(urlInput().value).toBe('http://api.test/b');
    expect(tabByTitle(/api\.test\/b/).getAttribute('aria-selected')).toBe('true');
  });

  it('closes a running tab only after cancelling its execution and handles cancel failure safely', async () => {
    const calls = mockExecutions();
    await renderApp();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-close' });
      await Promise.resolve();
    });
    act(() => {
      calls[0].onEvent(startedEvent('exec-close', 1));
      calls[0].onEvent(previewEvent('exec-close', 2, 'running'));
    });
    await waitFor(() =>
      expect(tabByTitle(/api\.test\/a/).getAttribute('data-running')).toBe('true'),
    );

    const closeButtonEl = closeButton(tabByTitle(/api\.test\/a/));
    fireEvent.click(closeButtonEl);
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('关闭此标签会先取消正在运行的请求');
    fireEvent.click(within(dialog).getByRole('button', { name: '保留标签' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(desktopClient.requestCancel).not.toHaveBeenCalled();
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-running')).toBe('true');

    fireEvent.click(closeButtonEl);
    const confirmDialog = await screen.findByRole('alertdialog');
    fireEvent.click(within(confirmDialog).getByRole('button', { name: '确认关闭标签' }));
    await waitFor(() =>
      expect(desktopClient.requestCancel).toHaveBeenCalledWith({ executionId: 'exec-close' }),
    );
    // Still open while the terminal event has not arrived.
    expect(tabElements()).toHaveLength(1);
    act(() => calls[0].onEvent(cancelledEvent('exec-close', 3)));
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    expect(urlInput().value).toBe('');
    expect(document.querySelector('.tab-strip .request-tab')?.textContent).toContain('请求');
    expect(desktopClient.requestCancel).toHaveBeenCalledTimes(1);

    // Cancel failure keeps the tab open, clears closing, and allows another close attempt.
    vi.mocked(desktopClient.requestCancel).mockRejectedValueOnce(
      apiError('IPC_ERROR', 'cancel down'),
    );
    fireEvent.click(screen.getByRole('button', { name: '新建标签页' }));
    // Reload request B into this blank tab via tree.
    fireEvent.click(findTreeRequest(/api\.test\/b/));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/b'));
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(2));
    await act(async () => {
      calls[1].resolve({ executionId: 'exec-b' });
      await Promise.resolve();
    });
    act(() => calls[1].onEvent(startedEvent('exec-b', 1)));
    await waitFor(() =>
      expect(tabByTitle(/api\.test\/b/).getAttribute('data-running')).toBe('true'),
    );
    fireEvent.click(closeButton(tabByTitle(/api\.test\/b/)));
    const runningDialog = await screen.findByRole('alertdialog');
    fireEvent.click(within(runningDialog).getByRole('button', { name: '确认关闭标签' }));
    await waitFor(() => expect(toastByKey('request')?.textContent).toContain('cancel down'));
    expect(tabByTitle(/api\.test\/b/)).toBeTruthy();
    expect(tabByTitle(/api\.test\/b/).getAttribute('data-running')).toBe('true');
    expect(screen.getByRole('button', { name: '取消' })).toBeTruthy();
  });

  it('isolates A/B save results and keeps background conflicts attributed to their tab', async () => {
    const saveA = deferred<RequestDefinition>();
    const saveB = deferred<RequestDefinition>();
    await renderApp();
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-save' } });
    vi.mocked(desktopClient.requestSave).mockReturnValueOnce(saveA.promise);
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/b-save' } });
    vi.mocked(desktopClient.requestSave).mockReturnValueOnce(saveB.promise);
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(2));

    await act(async () => {
      saveB.resolve({ ...definitions['req-b'], url: 'http://api.test/b-save', revision: 'rev-b2' });
      await Promise.resolve();
    });
    await waitFor(() => expect(screen.getByText('已保存')).toBeTruthy());
    expect(tabByTitle(/b-save/).getAttribute('data-dirty')).toBe('false');
    expect(tabByTitle(/a-save/).getAttribute('data-dirty')).toBe('true');

    await act(async () => {
      saveA.resolve({ ...definitions['req-a'], url: 'http://api.test/a-save', revision: 'rev-a2' });
      await Promise.resolve();
    });
    await waitFor(() => expect(tabByTitle(/a-save/).getAttribute('data-dirty')).toBe('false'));
    expect(urlInput().value).toBe('http://api.test/b-save');
    expect(tabByTitle(/b-save/).getAttribute('data-dirty')).toBe('false');

    // Background conflict: toast names A, reload targets A and activates it without touching B.
    cleanup();
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspaceFixture());
    vi.mocked(desktopClient.requestSave)
      .mockReset()
      .mockImplementation(async ({ draft }) => ({
        ...definitions['req-a'],
        ...draft,
        id: draft.id ?? 'req-new',
        name: draft.name,
        revision: 'rev-saved',
      }));
    vi.mocked(desktopClient.requestLoad)
      .mockReset()
      .mockImplementation(async ({ requestId }) => {
        const found = definitions[requestId];
        if (found === undefined) throw apiError('REQUEST_NOT_FOUND', 'missing request');
        return found;
      });
    await renderApp();
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-conflict' } });
    const slow = deferred<RequestDefinition>();
    vi.mocked(desktopClient.requestSave).mockReturnValueOnce(slow.promise);
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/b-draft' } });
    await act(async () => {
      slow.reject(apiError('SAVE_CONFLICT', 'conflict'));
      await Promise.resolve();
    });
    const conflictToast = await waitFor(() => {
      const toast = toastByKey('save');
      if (toast === null) throw new Error('missing conflict toast');
      return toast;
    });
    expect(conflictToast.textContent).toContain('http://api.test/a-conflict');
    expect(conflictToast.textContent).toContain('保存冲突');
    expect(urlInput().value).toBe('http://api.test/b-draft');
    expect(tabByTitle(/a-conflict/).getAttribute('data-dirty')).toBe('true');
    expect(tabByTitle(/b-draft/).getAttribute('data-dirty')).toBe('true');

    const loadsBefore = vi.mocked(desktopClient.requestLoad).mock.calls.length;
    fireEvent.click(within(conflictToast).getByRole('button', { name: '重新加载最新版本' }));
    const confirm = await screen.findByRole('alertdialog');
    expect(confirm.textContent).toContain('重新加载会丢弃当前未保存草稿');
    fireEvent.click(within(confirm).getByRole('button', { name: '保留草稿（取消重新加载）' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(vi.mocked(desktopClient.requestLoad).mock.calls.length).toBe(loadsBefore);
    expect(urlInput().value).toBe('http://api.test/b-draft');

    fireEvent.click(within(conflictToast).getByRole('button', { name: '重新加载最新版本' }));
    fireEvent.click(
      within(await screen.findByRole('alertdialog')).getByRole('button', {
        name: '确认重新加载（丢弃草稿）',
      }),
    );
    await waitFor(() =>
      expect(vi.mocked(desktopClient.requestLoad).mock.calls.length).toBe(loadsBefore + 1),
    );
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/a'));
    expect(tabByTitle(/GET http:\/\/api\.test\/a/).getAttribute('data-dirty')).toBe('false');
    expect(tabByTitle(/b-draft/).getAttribute('data-dirty')).toBe('true');
    fireEvent.click(tabByTitle(/b-draft/));
    expect(urlInput().value).toBe('http://api.test/b-draft');
  });

  it('routes concurrent A/B executions per tab and cancels only the active tab execution', async () => {
    const calls = mockExecutions();
    await renderApp();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-a' });
      await Promise.resolve();
    });
    act(() => {
      calls[0].onEvent(startedEvent('exec-a', 1));
      calls[0].onEvent(previewEvent('exec-a', 2, 'preview-a'));
    });
    await waitFor(() =>
      expect(tabByTitle(/api\.test\/a/).getAttribute('data-running')).toBe('true'),
    );

    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-running')).toBe('true');
    expect(tabByTitle(/api\.test\/b/).getAttribute('data-running')).toBe('false');
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(2));
    await act(async () => {
      calls[1].resolve({ executionId: 'exec-b' });
      await Promise.resolve();
    });
    act(() => {
      calls[1].onEvent(startedEvent('exec-b', 1));
      calls[1].onEvent(previewEvent('exec-b', 2, 'preview-b'));
    });
    await waitFor(() =>
      expect(tabByTitle(/api\.test\/b/).getAttribute('data-running')).toBe('true'),
    );
    expect(calls[0].params.draft.url).toBe('http://api.test/a');
    expect(calls[1].params.draft.url).toBe('http://api.test/b');

    // Events for A arriving while B is active only update A.
    const historyCalls = vi.mocked(desktopClient.historyList).mock.calls.length;
    act(() => {
      calls[0].onEvent(previewEvent('exec-a', 3, ' -late-a'));
    });
    expect(screen.queryByText(/late-a/)).toBeNull();
    act(() => {
      calls[0].onEvent(completedEvent('exec-a', 4));
    });
    await waitFor(() =>
      expect(vi.mocked(desktopClient.historyList).mock.calls.length).toBe(historyCalls + 1),
    );
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-running')).toBe('false');
    expect(tabByTitle(/api\.test\/b/).getAttribute('data-running')).toBe('true');
    // Late duplicate event for terminal A does not refresh history again.
    act(() => calls[0].onEvent(previewEvent('exec-a', 5, 'after-terminal')));
    await flushMicrotasks();
    expect(vi.mocked(desktopClient.historyList).mock.calls.length).toBe(historyCalls + 1);

    fireEvent.click(tabByTitle(/api\.test\/a/));
    expect(screen.getByText(/preview-a -late-a/)).toBeTruthy();
    fireEvent.click(tabByTitle(/api\.test\/b/));
    expect(screen.getByText(/preview-b/)).toBeTruthy();
    expect(screen.queryByText(/late-a/)).toBeNull();

    // Cancel only targets the active tab's execution.
    fireEvent.click(screen.getByRole('button', { name: '取消' }));
    await waitFor(() =>
      expect(desktopClient.requestCancel).toHaveBeenCalledWith({ executionId: 'exec-b' }),
    );
    expect(desktopClient.requestCancel).toHaveBeenCalledTimes(1);
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-running')).toBe('false');
    act(() => calls[1].onEvent(cancelledEvent('exec-b', 3)));
    await waitFor(() =>
      expect(tabByTitle(/api\.test\/b/).getAttribute('data-running')).toBe('false'),
    );
    expect(screen.getByText('已取消')).toBeTruthy();
  });

  it('keeps history detail and example response per tab with late results isolated', async () => {
    const historyItem: HistoryItem = {
      executionId: 'exec-h1',
      requestId: 'req-a',
      method: 'GET',
      url: 'http://api.test/a-history',
      headers: [],
      status: 'success',
      httpStatus: 200,
      errorCode: null,
      errorMessage: null,
      startedAt: '2026-12-24T00:00:00Z',
      finishedAt: '2026-12-24T00:00:01Z',
      durationMs: '25',
      bodySizeBytes: '12',
      previewTruncated: false,
      hasBody: true,
    };
    vi.mocked(desktopClient.historyList).mockResolvedValue({
      items: [historyItem],
      nextCursor: null,
    });
    const bodySlice = deferred<{
      executionId: string;
      offset: string;
      returnedBytes: string;
      totalBytes: string;
      eof: boolean;
      utf8Valid: boolean;
      dataBase64: string;
    }>();
    vi.mocked(desktopClient.executionReadBody).mockReturnValueOnce(bodySlice.promise);
    await renderApp();
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    fireEvent.click(tabByTitle(/api\.test\/a/));
    fireEvent.click(screen.getByRole('button', { name: '历史' }));
    fireEvent.click(await screen.findByRole('button', { name: /HTTP 200/ }));
    await waitFor(() =>
      expect(desktopClient.executionReadBody).toHaveBeenCalledWith({
        executionId: 'exec-h1',
        offset: '0',
        length: '65536',
      }),
    );
    fireEvent.click(tabByTitle(/api\.test\/b/));
    await act(async () => {
      bodySlice.resolve({
        executionId: 'exec-h1',
        offset: '0',
        returnedBytes: '12',
        totalBytes: '12',
        eof: true,
        utf8Valid: true,
        dataBase64: btoa('history body'),
      });
      await Promise.resolve();
    });
    expect(screen.queryByText('history body')).toBeNull();
    fireEvent.click(tabByTitle(/api\.test\/a/));
    await waitFor(() => expect(screen.getByText('history body')).toBeTruthy());
    expect(urlInput().value).toBe('http://api.test/a');

    // A late body read for a tab closed in the meantime is discarded.
    cleanup();
    vi.mocked(desktopClient.historyList).mockResolvedValue({
      items: [historyItem],
      nextCursor: null,
    });
    const closedSlice = deferred<typeof bodySlice extends Deferred<infer T> ? T : never>();
    vi.mocked(desktopClient.executionReadBody).mockReset().mockReturnValueOnce(closedSlice.promise);
    await renderApp();
    fireEvent.click(screen.getByRole('button', { name: '历史' }));
    fireEvent.click(await screen.findByRole('button', { name: /HTTP 200/ }));
    await waitFor(() => expect(desktopClient.executionReadBody).toHaveBeenCalledTimes(1));
    fireEvent.click(closeButton(tabByTitle(/api\.test\/a/)));
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    await act(async () => {
      closedSlice.resolve({
        executionId: 'exec-h1',
        offset: '0',
        returnedBytes: '12',
        totalBytes: '12',
        eof: true,
        utf8Valid: true,
        dataBase64: btoa('closed history body'),
      });
      await Promise.resolve();
    });
    expect(document.body.textContent).not.toContain('closed history body');
    expect(urlInput().value).toBe('');
  });

  it('drops a late example load after the tab was switched away and keeps both drafts untouched', async () => {
    const exampleId = 'ex-11111111111111111111111111111111';
    vi.mocked(desktopClient.exampleList).mockResolvedValue({
      requestId: 'req-a',
      examples: [
        {
          id: exampleId,
          requestId: 'req-a',
          name: 'Example One',
          revision: 'ex-rev-1',
          order: 0,
          responseStatus: null,
        },
      ],
    });
    const pendingExample = deferred<{
      formatVersion: number;
      id: string;
      requestId: string;
      revision: string;
      order: number;
      name: string;
      request: {
        method: string;
        url: string;
        query: [];
        headers: [];
        bodyKind: 'none';
        body: string;
        formFields: [];
        preRequestScript: null;
        postResponseScript: null;
        timeoutMs: string;
        authRef: null;
        authMode: 'inherit';
        pathParams: [];
        multipartFields: [];
        bodyFileName: null;
        graphqlVariables: string;
        graphqlOperationName: null;
        variables: [];
      };
      response: null;
    }>();
    vi.mocked(desktopClient.exampleLoad).mockReturnValueOnce(pendingExample.promise);
    await renderApp();
    fireEvent.click(screen.getByRole('button', { name: /^用例/ }));
    const loadButton = await screen.findByRole('button', { name: '加载 Example One' });
    fireEvent.click(loadButton);
    await waitFor(() =>
      expect(desktopClient.exampleLoad).toHaveBeenCalledWith({
        requestId: 'req-a',
        exampleId,
      }),
    );
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    await act(async () => {
      pendingExample.resolve({
        formatVersion: 1,
        id: exampleId,
        requestId: 'req-a',
        revision: 'ex-rev-1',
        order: 0,
        name: 'Example One',
        request: {
          ...definitions['req-a'],
          method: 'GET',
          url: 'http://api.test/from-example',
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
        },
        response: null,
      });
      await Promise.resolve();
    });
    await flushMicrotasks();
    expect(urlInput().value).toBe('http://api.test/b');
    expect(screen.queryByRole('dialog', { name: '保存的用例' })).toBeNull();
    fireEvent.click(tabByTitle(/GET http:\/\/api\.test\/a/));
    expect(urlInput().value).toBe('http://api.test/a');
    expect(screen.getByText('已保存')).toBeTruthy();
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-dirty')).toBe('false');
  });

  it('removes a saving tab after dirty confirmation and a late save only refreshes the workspace list', async () => {
    const pendingSave = deferred<RequestDefinition>();
    await renderApp();
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-saving' } });
    vi.mocked(desktopClient.requestSave).mockReturnValueOnce(pendingSave.promise);
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    const workspaceCallsBefore = vi.mocked(desktopClient.workspaceOpen).mock.calls.length;
    fireEvent.click(closeButton(tabByTitle(/a-saving/)));
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('关闭此标签会丢弃未保存的草稿');
    fireEvent.click(within(dialog).getByRole('button', { name: '确认关闭标签' }));
    await waitFor(() =>
      expect(
        tabElements().some((tab) => /a-saving/.test(tab.getAttribute('aria-label') ?? '')),
      ).toBe(false),
    );
    expect(urlInput().value).toBe('http://api.test/b');
    await act(async () => {
      pendingSave.resolve({
        ...definitions['req-a'],
        url: 'http://api.test/a-saving',
        revision: 'rev-a-saved',
      });
      await Promise.resolve();
    });
    await waitFor(() =>
      expect(vi.mocked(desktopClient.workspaceOpen).mock.calls.length).toBe(
        workspaceCallsBefore + 1,
      ),
    );
    await flushMicrotasks();
    expect(tabElements()).toHaveLength(1);
    expect(tabByTitle(/api\.test\/b/).getAttribute('data-dirty')).toBe('false');
    expect(urlInput().value).toBe('http://api.test/b');
    expect(screen.queryByText(/a-saving/)).toBeNull();
    expect(toastByKey('save')).toBeNull();
  });

  it('closes the bulk headers editor on tab switch so it cannot write into the new tab', async () => {
    await renderApp();
    fireEvent.click(screen.getByRole('button', { name: '批量编辑' }));
    const textarea = await screen.findByRole('textbox', { name: '批量编辑' });
    fireEvent.change(textarea, { target: { value: 'X-A: 1' } });
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: '批量编辑请求头' })).toBeNull(),
    );
    fireEvent.click(screen.getByRole('tab', { name: '请求头' }));
    expect(screen.queryByLabelText('请求头名称 1')).toBeNull();
    fireEvent.click(tabByTitle(/api\.test\/a/));
    expect(screen.queryByLabelText('请求头名称 1')).toBeNull();
    expect(urlInput().value).toBe('http://api.test/a');
  });

  it('pins the open variables panel context across tab switches while keeping variable guards', async () => {
    vi.mocked(desktopClient.collectionVariablesLoad).mockImplementation(async ({ collectionId }) =>
      collectionId === 'col-a'
        ? {
            variables: [{ key: 'col_var', value: 'col-value', enabled: true }],
            revision: 'rev-ca',
          }
        : {
            variables: [{ key: 'other_var', value: 'other-value', enabled: true }],
            revision: 'rev-cb',
          },
    );
    await renderApp();
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    await openViaTree(/api\.test\/a/, 'http://api.test/a');
    fireEvent.click(screen.getByRole('button', { name: '变量' }));
    const panel = await screen.findByRole('dialog', { name: '变量作用域' });
    fireEvent.click(within(panel).getByRole('tab', { name: '集合' }));
    await waitFor(() =>
      expect(desktopClient.collectionVariablesLoad).toHaveBeenCalledWith({ collectionId: 'col-a' }),
    );
    await waitFor(() =>
      expect((within(panel).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('col_var'),
    );
    fireEvent.change(within(panel).getByLabelText('变量值 1'), {
      target: { value: 'col-edited' },
    });
    expect(within(panel).getByText('变量未保存')).toBeTruthy();
    const loadCalls = vi.mocked(desktopClient.collectionVariablesLoad).mock.calls.length;

    fireEvent.click(tabByTitle(/api\.test\/b/));
    await flushMicrotasks();
    expect(urlInput().value).toBe('http://api.test/b');
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(vi.mocked(desktopClient.collectionVariablesLoad).mock.calls.length).toBe(loadCalls);
    expect((within(panel).getByLabelText('变量名 1') as HTMLInputElement).value).toBe('col_var');
    expect((within(panel).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('col-edited');
    expect(within(panel).getByText('变量未保存')).toBeTruthy();

    // Tree navigation into another collection still runs the existing variables guard.
    fireEvent.click(findTreeRequest(/api\.test\/c/));
    const guard = await screen.findByRole('alertdialog');
    expect(guard.textContent).toContain('变量草稿尚未保存');
    fireEvent.click(within(guard).getByRole('button', { name: '保留草稿' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(urlInput().value).toBe('http://api.test/b');
    expect(vi.mocked(desktopClient.collectionVariablesLoad).mock.calls.length).toBe(loadCalls);
  });

  it('syncs rename to background dirty tabs, cleans up deleted request tabs, and blocks deleting a running request', async () => {
    await renderApp();
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-dirty' } });
    await openViaTree(/api\.test\/b/, 'http://api.test/b');

    // Rename request A while its dirty tab is in the background.
    const renamed: RequestDefinition = {
      ...definitions['req-a'],
      name: 'Renamed Alpha',
      revision: 'rev-a2',
    };
    vi.mocked(desktopClient.requestSave).mockResolvedValueOnce(renamed);
    const treeMoreA = document.querySelector<HTMLElement>(
      '[data-tree-key="request:req-a"] > .tree-row .tree-more',
    );
    if (treeMoreA === null) throw new Error('missing tree actions for req-a');
    fireEvent.click(treeMoreA);
    fireEvent.click(await screen.findByRole('menuitem', { name: '重命名' }));
    const renameInput = await screen.findByLabelText('重命名');
    fireEvent.change(renameInput, { target: { value: 'Renamed Alpha' } });
    fireEvent.submit(renameInput.closest('form') as HTMLFormElement);
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));
    await waitFor(() => expect(toastByKey('tree')?.textContent).toContain('请求已重命名'));
    expect(urlInput().value).toBe('http://api.test/b');

    fireEvent.click(tabByTitle(/a-dirty/));
    expect(urlInput().value).toBe('http://api.test/a-dirty');
    expect(screen.getByText('未保存')).toBeTruthy();
    vi.mocked(desktopClient.requestSave).mockResolvedValueOnce({
      ...definitions['req-a'],
      id: 'req-a',
      name: 'Renamed Alpha',
      revision: 'rev-a3',
      url: 'http://api.test/a-dirty',
    });
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(2));
    expect(vi.mocked(desktopClient.requestSave).mock.calls[1][0].draft).toMatchObject({
      id: 'req-a',
      name: 'Renamed Alpha',
      baseRevision: 'rev-a2',
      url: 'http://api.test/a-dirty',
    });

    // Delete the dirty active request A: removes its tab and falls back to the candidate B tab.
    const afterDelete: WorkspaceOpenResponse = {
      ...workspaceFixture(),
      collections: [
        { ...workspaceFixture().collections[0], nodes: [], requestIds: [] },
        workspaceFixture().collections[1],
      ],
      requests: workspaceFixture().requests.filter((request) => request.id !== 'req-a'),
    };
    vi.mocked(desktopClient.requestDelete).mockResolvedValueOnce(afterDelete);
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-dirty2' } });
    // A is clean after save; make it dirty again before deleting.
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-dirty3' } });
    const treeMoreAagain = document.querySelector<HTMLElement>(
      '[data-tree-key="request:req-a"] > .tree-row .tree-more',
    );
    if (treeMoreAagain === null) throw new Error('missing tree actions for req-a');
    fireEvent.click(treeMoreAagain);
    fireEvent.click(await screen.findByRole('menuitem', { name: '删除' }));
    const deleteDialog = await screen.findByRole('alertdialog');
    expect(deleteDialog.textContent).toContain('未保存');
    fireEvent.click(within(deleteDialog).getByRole('button', { name: '确认删除请求' }));
    await waitFor(() =>
      expect(desktopClient.requestDelete).toHaveBeenCalledWith({ requestId: 'req-a' }),
    );
    await waitFor(() =>
      expect(
        tabElements().some((tab) => /api\.test\/a/.test(tab.getAttribute('aria-label') ?? '')),
      ).toBe(false),
    );
    expect(tabByTitle(/api\.test\/b/).getAttribute('aria-selected')).toBe('true');
    expect(urlInput().value).toBe('http://api.test/b');

    // A running request cannot be deleted and shows a localized blocking toast.
    const calls = mockExecutions();
    fireEvent.click(findTreeRequest(/api\.test\/c/));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/c'));
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-c' });
      await Promise.resolve();
    });
    act(() => calls[0].onEvent(startedEvent('exec-c', 1)));
    await waitFor(() =>
      expect(tabByTitle(/api\.test\/c/).getAttribute('data-running')).toBe('true'),
    );
    const treeMoreC = document.querySelector<HTMLElement>(
      '[data-tree-key="request:req-c"] > .tree-row .tree-more',
    );
    if (treeMoreC === null) throw new Error('missing tree actions for req-c');
    fireEvent.click(treeMoreC);
    fireEvent.click(await screen.findByRole('menuitem', { name: '删除' }));
    await waitFor(() => expect(toastByKey('tree')?.textContent).toContain('正在运行中'));
    expect(desktopClient.requestDelete).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(tabByTitle(/api\.test\/c/)).toBeTruthy();
  });

  it('keeps tabs on same-workspace refresh, resets on workspace change with best-effort cancel, and restores only the first tab on restart', async () => {
    await renderApp();
    await openViaTree(/api\.test\/b/, 'http://api.test/b');

    // S2b: clean same-workspace refresh only refreshes the list and keeps tabs/selection.
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValueOnce(workspaceFixture());
    fireEvent.click(screen.getByRole('button', { name: '刷新工作区' }));
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(2));
    await flushMicrotasks();
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(tabElements()).toHaveLength(2);
    expect(urlInput().value).toBe('http://api.test/b');

    // Dirty + running workspaceId change: confirmed refresh cancels once, resets and loads the first tab.
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/b-dirty' } });
    fireEvent.click(tabByTitle(/api\.test\/a/));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/a'));
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-dirty' } });
    const calls = mockExecutions();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-reset' });
      await Promise.resolve();
    });
    act(() => calls[0].onEvent(startedEvent('exec-reset', 1)));
    await waitFor(() => expect(tabByTitle(/a-dirty/).getAttribute('data-running')).toBe('true'));

    const switched: WorkspaceOpenResponse = {
      workspaceId: 'ws-tabs-2',
      workspaceName: 'Other Workspace',
      formatVersion: 1,
      collections: [
        {
          id: 'col-z',
          name: 'Zed',
          revision: null,
          nodes: [{ kind: 'request', requestId: 'req-z' }],
          requestIds: ['req-z'],
        },
      ],
      requests: [{ id: 'req-z', method: 'GET', url: 'http://api.test/z', revision: 'rev-z' }],
    };
    definitions['req-z'] = definition('req-z', 'GET', 'http://api.test/z', 'rev-z');
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValueOnce(switched);
    fireEvent.click(screen.getByRole('button', { name: '刷新工作区' }));
    const refreshConfirm = await screen.findByRole('alertdialog');
    expect(refreshConfirm.textContent).toContain('刷新工作区会丢弃未保存的改动和运行中的请求');
    expect(document.activeElement).toBe(
      within(refreshConfirm).getByRole('button', { name: '取消刷新' }),
    );
    fireEvent.click(within(refreshConfirm).getByRole('button', { name: '确认刷新' }));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/z'));
    expect(desktopClient.requestCancel).toHaveBeenCalledTimes(1);
    expect(desktopClient.requestCancel).toHaveBeenCalledWith({ executionId: 'exec-reset' });
    expect(tabElements()).toHaveLength(1);
    expect(tabByTitle(/GET http:\/\/api\.test\/z/)).toBeTruthy();
    expect(screen.queryByText('未保存')).toBeNull();

    // Late events from the reset execution are dropped.
    act(() => calls[0].onEvent(completedEvent('exec-reset', 2)));
    await flushMicrotasks();
    expect(tabByTitle(/api\.test\/z/).getAttribute('data-running')).toBe('false');

    // Restart: only the first tab exists and no tab state is persisted.
    const setItem = vi.spyOn(Storage.prototype, 'setItem');
    cleanup();
    vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(workspaceFixture());
    await renderApp();
    expect(tabElements()).toHaveLength(1);
    expect(tabByTitle(/GET http:\/\/api\.test\/a/)).toBeTruthy();
    expect(setItem.mock.calls.some(([key]) => key.toLowerCase().includes('tab'))).toBe(false);
    expect(Object.keys(window.localStorage).some((key) => key.toLowerCase().includes('tab'))).toBe(
      false,
    );
    setItem.mockRestore();
  });

  it('supports basic tab keyboard navigation, accessible structure and language switches', async () => {
    await renderApp();
    await openViaTree(/api\.test\/b/, 'http://api.test/b');
    await openViaTree(/api\.test\/c/, 'http://api.test/c');
    const active = tabByTitle(/api\.test\/c/);
    active.focus();
    fireEvent.keyDown(active, { key: 'ArrowLeft' });
    expect(tabByTitle(/api\.test\/b/).getAttribute('aria-selected')).toBe('true');
    expect(document.activeElement).toBe(tabByTitle(/api\.test\/b/));
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'Home' });
    expect(tabByTitle(/api\.test\/a/).getAttribute('aria-selected')).toBe('true');
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'End' });
    expect(tabByTitle(/api\.test\/c/).getAttribute('aria-selected')).toBe('true');
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'ArrowRight' });
    expect(tabByTitle(/api\.test\/a/).getAttribute('aria-selected')).toBe('true');
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'Space' });
    expect(urlInput().value).toBe('http://api.test/a');

    const strip = document.querySelector('.tab-strip') as HTMLElement;
    expect(strip.querySelector('[role="tablist"]')).toBeTruthy();
    expect(strip.querySelector('.tab-strip-scroll')).toBeTruthy();
    expect(strip.querySelector('.request-auth-controls')).toBeTruthy();
    expect(within(strip).getByRole('button', { name: '新建标签页' })).toBeTruthy();
    for (const tab of tabElements()) {
      expect(tab.getAttribute('aria-label')).toMatch(/^(GET|POST|PUT|DELETE|PATCH) /);
      expect(tab.getAttribute('tabindex')).toBe(
        tab.getAttribute('aria-selected') === 'true' ? '0' : '-1',
      );
      const close = closeButton(tab);
      expect(close.getAttribute('aria-label')).toBe('关闭标签页');
      expect(close.tabIndex).toBe(0);
    }

    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    expect(screen.getByRole('button', { name: 'New tab' })).toBeTruthy();
    expect(screen.getAllByRole('button', { name: 'Close tab' })).toHaveLength(3);
    const activeEn = tabElements().find((tab) => tab.getAttribute('aria-selected') === 'true');
    expect(activeEn?.getAttribute('aria-label')).toContain('GET http://api.test/a');
    fireEvent.change(screen.getByLabelText('Request URL'), {
      target: { value: 'http://api.test/a-en' },
    });
    expect(
      tabElements()
        .find((tab) => tab.getAttribute('aria-selected') === 'true')
        ?.getAttribute('aria-label'),
    ).toContain('Dirty');
  });
});
