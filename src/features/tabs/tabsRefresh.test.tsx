import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { desktopClient } from '../../contract/client';
import type { RequestDefinition, WorkspaceOpenResponse } from '../../contract/generated';
import {
  completedEvent,
  installS2bDefaults,
  restoreS2bEnvironment,
  startedEvent,
} from './tabsS2bSupport';
import {
  apiError,
  deferred,
  definition,
  flushMicrotasks,
  mockExecutions,
  openViaTree,
  renderApp,
  tabByTitle,
  tabElements,
  toastByKey,
  urlInput,
  workspaceFixture,
} from './tabsTestSupport';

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

vi.setConfig({ testTimeout: 30000 });

function refreshButton(): HTMLButtonElement {
  return screen.getByRole('button', { name: '刷新工作区' }) as HTMLButtonElement;
}

async function openB(): Promise<void> {
  await openViaTree(/api\.test\/b/, 'http://api.test/b');
}

function installCollectionVariables(): void {
  vi.mocked(desktopClient.collectionVariablesLoad).mockImplementation(async ({ collectionId }) =>
    collectionId === 'col-a'
      ? {
          variables: [{ key: 'a_key', value: 'a_value', enabled: true }],
          revision: 'rev-a-vars',
        }
      : { variables: [], revision: null },
  );
}

async function openDirtyVariablesPanel(): Promise<HTMLElement> {
  installCollectionVariables();
  fireEvent.click(screen.getByRole('button', { name: '变量' }));
  const panel = await screen.findByRole('dialog', { name: '变量作用域' });
  fireEvent.click(within(panel).getByRole('tab', { name: '集合' }));
  await waitFor(() =>
    expect((within(panel).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a_value'),
  );
  fireEvent.change(within(panel).getByLabelText('变量值 1'), { target: { value: 'a_dirty' } });
  await waitFor(() => expect(within(panel).getByText('变量未保存')).toBeTruthy());
  return panel;
}

beforeEach(() => {
  installS2bDefaults(
    Object.fromEntries(
      ['req-a', 'req-b', 'req-c', 'req-d', 'req-e'].map((id) => [
        id,
        definition(
          id,
          id === 'req-a' ? 'GET' : 'POST',
          `http://api.test/${id.replace('req-', '')}`,
          `rev-${id.replace('req-', '')}`,
        ),
      ]),
    ),
    workspaceFixture(),
  );
});

afterEach(() => {
  cleanup();
  restoreS2bEnvironment();
});

describe('V0.1-012 S2b workspace refresh confirmation and rebuild', () => {
  it('clean refresh keeps tabs, drafts and selection without confirmation', async () => {
    await renderApp();
    await openB();
    const loadsBefore = vi.mocked(desktopClient.requestLoad).mock.calls.length;
    fireEvent.click(refreshButton());
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(toastByKey('tree')?.textContent).toContain('工作区已刷新'));
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(tabElements()).toHaveLength(2);
    expect(tabByTitle(/api\.test\/b/).getAttribute('aria-selected')).toBe('true');
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(loadsBefore);
    expect(desktopClient.requestCancel).not.toHaveBeenCalled();
  });

  it('clean refresh with a new workspaceId rebuilds a single first tab with one load', async () => {
    await renderApp();
    const defX = definition('req-x', 'GET', 'http://api.test/x', 'rev-x');
    const switched: WorkspaceOpenResponse = {
      workspaceId: 'ws-refresh-2',
      workspaceName: 'Second',
      formatVersion: 1,
      collections: [
        {
          id: 'col-x',
          name: 'X',
          revision: null,
          nodes: [{ kind: 'request', requestId: 'req-x' }],
          requestIds: ['req-x'],
        },
      ],
      requests: [{ id: 'req-x', method: 'GET', url: 'http://api.test/x', revision: 'rev-x' }],
    };
    vi.mocked(desktopClient.requestLoad).mockImplementation(async ({ requestId }) => {
      if (requestId === 'req-x') return defX;
      return definition(
        requestId,
        'GET',
        `http://api.test/${requestId.replace('req-', '')}`,
        'rev',
      );
    });
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValueOnce(switched);
    const loadsBefore = vi.mocked(desktopClient.requestLoad).mock.calls.length;
    fireEvent.click(refreshButton());
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/x'));
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(tabElements()).toHaveLength(1);
    expect(tabByTitle(/api\.test\/x/).getAttribute('aria-selected')).toBe('true');
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(loadsBefore + 1);
  });

  it('dirty tab refresh prompts safely, cancels with focus/zero calls, and confirms into a rebuilt first tab', async () => {
    await renderApp();
    await openB();
    fireEvent.click(tabByTitle(/api\.test\/a/));
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-dirty' } });
    fireEvent.click(refreshButton());
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('刷新工作区会丢弃未保存的改动和运行中的请求');
    const keep = within(dialog).getByRole('button', { name: '取消刷新' });
    const accept = within(dialog).getByRole('button', { name: '确认刷新' });
    expect(document.activeElement).toBe(keep);
    fireEvent.keyDown(dialog, { key: 'Tab' });
    expect(document.activeElement).toBe(accept);
    fireEvent.keyDown(dialog, { key: 'Tab' });
    expect(document.activeElement).toBe(keep);
    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(document.activeElement).toBe(refreshButton());
    expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(1);
    expect(desktopClient.requestCancel).not.toHaveBeenCalled();
    expect(tabElements()).toHaveLength(2);
    expect(urlInput().value).toBe('http://api.test/a-dirty');

    // Lock released after cancel: another refresh prompts again and can confirm.
    const loadsBefore = vi.mocked(desktopClient.requestLoad).mock.calls.length;
    fireEvent.click(refreshButton());
    const dialog2 = await screen.findByRole('alertdialog');
    fireEvent.click(within(dialog2).getByRole('button', { name: '确认刷新' }));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/a'));
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    expect(tabByTitle(/api\.test\/a/).getAttribute('aria-selected')).toBe('true');
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-dirty')).toBe('false');
    expect(desktopClient.requestLoad).toHaveBeenCalledTimes(loadsBefore + 1);
    expect(desktopClient.requestCancel).not.toHaveBeenCalled();
    await waitFor(() => expect(document.activeElement).toBe(tabByTitle(/api\.test\/a/)));
    expect(document.querySelector('[data-tab-id] .tab-close')?.tabIndex).toBe(0);
  });

  it('running tabs refresh sends one cancel per execution, rebuilds once and keeps late terminal side effects', async () => {
    const calls = mockExecutions();
    await renderApp();
    await openB();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-b' });
      await Promise.resolve();
    });
    act(() => calls[0].onEvent(startedEvent('exec-b', 1)));
    await waitFor(() =>
      expect(tabByTitle(/api\.test\/b/).getAttribute('data-running')).toBe('true'),
    );
    fireEvent.click(tabByTitle(/api\.test\/a/));
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(2));
    await act(async () => {
      calls[1].resolve({ executionId: 'exec-a' });
      await Promise.resolve();
    });
    act(() => calls[1].onEvent(startedEvent('exec-a', 1)));
    await waitFor(() =>
      expect(tabByTitle(/api\.test\/a/).getAttribute('data-running')).toBe('true'),
    );

    fireEvent.click(refreshButton());
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('刷新工作区会丢弃未保存的改动和运行中的请求');
    fireEvent.click(within(dialog).getByRole('button', { name: '确认刷新' }));
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/a'));
    expect(desktopClient.requestCancel).toHaveBeenCalledTimes(2);
    const cancelIds = vi
      .mocked(desktopClient.requestCancel)
      .mock.calls.map((call) => call[0].executionId);
    expect(cancelIds.sort()).toEqual(['exec-a', 'exec-b']);
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-running')).toBe('false');

    const historyBefore = vi.mocked(desktopClient.historyList).mock.calls.length;
    const cookieBefore = vi.mocked(desktopClient.cookieJarList).mock.calls.length;
    act(() => {
      calls[0].onEvent(completedEvent('exec-b', 2));
      calls[1].onEvent(completedEvent('exec-a', 2));
    });
    await waitFor(() =>
      expect(vi.mocked(desktopClient.historyList).mock.calls.length).toBe(historyBefore + 2),
    );
    await waitFor(() =>
      expect(vi.mocked(desktopClient.cookieJarList).mock.calls.length).toBe(cookieBefore + 2),
    );
    expect(tabElements()).toHaveLength(1);
    expect(toastByKey('execute')).toBeNull();
    act(() => {
      calls[0].onEvent(completedEvent('exec-b', 3));
      calls[1].onEvent(completedEvent('exec-a', 3));
    });
    await flushMicrotasks();
    expect(vi.mocked(desktopClient.historyList).mock.calls.length).toBe(historyBefore + 2);
    expect(vi.mocked(desktopClient.cookieJarList).mock.calls.length).toBe(cookieBefore + 2);
  });

  it('cancel IPC failure reports the old tab title and still rebuilds without reviving old tabs', async () => {
    const calls = mockExecutions();
    await renderApp();
    await openB();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-fail' });
      await Promise.resolve();
    });
    act(() => calls[0].onEvent(startedEvent('exec-fail', 1)));
    await waitFor(() =>
      expect(tabByTitle(/api\.test\/b/).getAttribute('data-running')).toBe('true'),
    );
    fireEvent.click(tabByTitle(/api\.test\/a/));
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-dirty' } });
    vi.mocked(desktopClient.requestCancel).mockRejectedValueOnce(
      apiError('IPC_ERROR', 'cancel down'),
    );
    fireEvent.click(refreshButton());
    fireEvent.click(
      within(await screen.findByRole('alertdialog')).getByRole('button', { name: '确认刷新' }),
    );
    await waitFor(() => expect(toastByKey('request')?.textContent).toContain('cancel down'));
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/a'));
    const toast = toastByKey('request');
    expect(toast?.textContent).toContain('http://api.test/b');
    expect(document.activeElement).toBe(tabByTitle(/api\.test\/a/));
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-dirty')).toBe('false');

    const historyBefore = vi.mocked(desktopClient.historyList).mock.calls.length;
    const cookieBefore = vi.mocked(desktopClient.cookieJarList).mock.calls.length;
    act(() => calls[0].onEvent(completedEvent('exec-fail', 2)));
    await waitFor(() =>
      expect(vi.mocked(desktopClient.cookieJarList).mock.calls.length).toBe(cookieBefore + 1),
    );
    await waitFor(() =>
      expect(vi.mocked(desktopClient.historyList).mock.calls.length).toBe(historyBefore + 1),
    );
    expect(tabElements()).toHaveLength(1);
  });

  it('workspaceOpen failure keeps old tabs/drafts and releases the lock', async () => {
    await renderApp();
    await openB();
    fireEvent.click(tabByTitle(/api\.test\/a/));
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-draft' } });
    vi.mocked(desktopClient.workspaceOpen).mockRejectedValueOnce(
      apiError('STORAGE_ERROR', 'Failed to read collection'),
    );
    fireEvent.click(refreshButton());
    fireEvent.click(
      within(await screen.findByRole('alertdialog')).getByRole('button', { name: '确认刷新' }),
    );
    await waitFor(() => expect(toastByKey('tree')?.textContent).toContain('存储操作失败'));
    expect(tabElements()).toHaveLength(2);
    expect(urlInput().value).toBe('http://api.test/a-draft');
    expect(tabByTitle(/a-draft/).getAttribute('data-dirty')).toBe('true');
    expect(desktopClient.requestCancel).not.toHaveBeenCalled();
    await waitFor(() => expect(refreshButton().disabled).toBe(false));
    fireEvent.click(refreshButton());
    const dialog = await screen.findByRole('alertdialog');
    fireEvent.click(within(dialog).getByRole('button', { name: '取消刷新' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(2);
  });

  it('repeated refresh clicks are no-ops during confirmation and in-flight rebuild; late old results are dropped', async () => {
    await renderApp();
    await openB();
    fireEvent.click(tabByTitle(/api\.test\/a/));
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-dirty' } });
    fireEvent.click(refreshButton());
    await screen.findByRole('alertdialog');
    fireEvent.click(refreshButton());
    fireEvent.click(refreshButton());
    expect(screen.getAllByRole('alertdialog')).toHaveLength(1);
    expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(1);

    const pendingView = deferred<WorkspaceOpenResponse>();
    vi.mocked(desktopClient.workspaceOpen).mockReturnValueOnce(pendingView.promise);
    fireEvent.click(
      within(await screen.findByRole('alertdialog')).getByRole('button', { name: '确认刷新' }),
    );
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(2));
    expect(refreshButton().disabled).toBe(true);
    fireEvent.click(refreshButton());
    expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(2);
    expect(desktopClient.requestCancel).not.toHaveBeenCalled();
    await act(async () => {
      pendingView.resolve(workspaceFixture());
      await Promise.resolve();
    });
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/a'));
    expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(2);
  });

  it('late save and pending old request loads do not touch the rebuilt first tab', async () => {
    const saveDeferred = deferred<RequestDefinition>();
    await renderApp();
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-old' } });
    vi.mocked(desktopClient.requestSave).mockReturnValueOnce(saveDeferred.promise);
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalledTimes(1));
    await openB();
    const pendingC = deferred<RequestDefinition>();
    vi.mocked(desktopClient.requestLoad).mockReturnValueOnce(pendingC.promise);
    fireEvent.click(screen.getByRole('button', { name: /api\.test\/c/ }));
    await waitFor(() => expect(desktopClient.requestLoad).toHaveBeenCalledTimes(3));

    fireEvent.click(refreshButton());
    fireEvent.click(
      within(await screen.findByRole('alertdialog')).getByRole('button', { name: '确认刷新' }),
    );
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    await waitFor(() => expect(urlInput().value).toBe('http://api.test/a'));
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-dirty')).toBe('false');

    await act(async () => {
      saveDeferred.resolve({
        ...definition('req-a', 'GET', 'http://api.test/a-old', 'rev-old'),
      });
      pendingC.resolve(definition('req-c', 'POST', 'http://api.test/c', 'rev-c'));
      await flushMicrotasks(3);
    });
    expect(tabElements()).toHaveLength(1);
    expect(urlInput().value).toBe('http://api.test/a');
    expect(tabByTitle(/api\.test\/a/).getAttribute('data-dirty')).toBe('false');
    expect(tabElements().map((tab) => tab.getAttribute('aria-label'))).toEqual([
      expect.stringContaining('GET http://api.test/a'),
    ]);
    expect(
      tabElements().some((tab) => /a-old|api\.test\/c/.test(tab.getAttribute('aria-label') ?? '')),
    ).toBe(false);
  });

  it('panel guards run before refresh confirmation without bypass or stacked dialogs', async () => {
    await renderApp();
    await openB();
    fireEvent.click(tabByTitle(/api\.test\/a/));
    const panel = await openDirtyVariablesPanel();

    // Panel dirty + clean tabs: only the panel confirm, cancel keeps everything.
    fireEvent.click(refreshButton());
    let dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('变量草稿尚未保存');
    expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(1);
    expect(screen.getAllByRole('alertdialog')).toHaveLength(1);
    fireEvent.click(within(dialog).getByRole('button', { name: '保留草稿' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(1);
    expect((within(panel).getByLabelText('变量值 1') as HTMLInputElement).value).toBe('a_dirty');
    expect(tabElements()).toHaveLength(2);

    // Panel dirty + tab dirty: panel confirm first, then refresh confirm; cancelling step 2 keeps tabs.
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/a-dirty-tab' } });
    fireEvent.click(refreshButton());
    dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('变量草稿尚未保存');
    expect(screen.getAllByRole('alertdialog')).toHaveLength(1);
    fireEvent.click(within(dialog).getByRole('button', { name: '放弃修改' }));
    const refreshDialog = await screen.findByRole('alertdialog');
    expect(refreshDialog.textContent).toContain('刷新工作区会丢弃未保存的改动和运行中的请求');
    expect(screen.getAllByRole('alertdialog')).toHaveLength(1);
    expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(1);
    fireEvent.click(within(refreshDialog).getByRole('button', { name: '取消刷新' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(1);
    expect(desktopClient.requestCancel).not.toHaveBeenCalled();
    expect(tabElements()).toHaveLength(2);
    expect(tabByTitle(/a-dirty-tab/).getAttribute('data-dirty')).toBe('true');
    expect(document.activeElement).toBe(refreshButton());

    // Panel draft was discarded by step 1, so the next click goes straight to the tab confirm.
    fireEvent.click(refreshButton());
    const second = await screen.findByRole('alertdialog');
    expect(second.textContent).toContain('刷新工作区会丢弃未保存的改动和运行中的请求');
    fireEvent.click(within(second).getByRole('button', { name: '取消刷新' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(1);
  });

  it('network panel guard runs before clean refresh without bypass', async () => {
    await renderApp();
    await openB();
    fireEvent.click(screen.getByRole('button', { name: '网络' }));
    const panel = await screen.findByRole('dialog', { name: '网络设置' });
    await waitFor(() => expect(within(panel).getByLabelText('跟随重定向')).toBeTruthy());
    fireEvent.click(within(panel).getByLabelText('跟随重定向'));
    await waitFor(() => expect(within(panel).getByText('网络设置未保存')).toBeTruthy());
    fireEvent.click(refreshButton());
    let dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('网络设置草稿尚未保存');
    expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(1);
    fireEvent.click(within(dialog).getByRole('button', { name: '保留草稿' }));
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(1);
    expect(document.getElementById('network-panel')).toBeTruthy();

    fireEvent.click(refreshButton());
    dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('网络设置草稿尚未保存');
    fireEvent.click(within(dialog).getByRole('button', { name: '放弃修改' }));
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(toastByKey('tree')?.textContent).toContain('工作区已刷新'));
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(tabElements()).toHaveLength(2);
    expect(tabByTitle(/api\.test\/b/).getAttribute('aria-selected')).toBe('true');
    expect(desktopClient.requestCancel).not.toHaveBeenCalled();
  });

  it('panel dirty with clean tabs accepted discards panel draft, refreshes list and keeps tabs', async () => {
    await renderApp();
    await openB();
    fireEvent.click(tabByTitle(/api\.test\/a/));
    await openDirtyVariablesPanel();
    fireEvent.click(refreshButton());
    const dialog = await screen.findByRole('alertdialog');
    expect(dialog.textContent).toContain('变量草稿尚未保存');
    fireEvent.click(within(dialog).getByRole('button', { name: '放弃修改' }));
    await waitFor(() => expect(desktopClient.workspaceOpen).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(toastByKey('tree')?.textContent).toContain('工作区已刷新'));
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(tabElements()).toHaveLength(2);
    expect(tabByTitle(/api\.test\/a/).getAttribute('aria-selected')).toBe('true');
    expect(desktopClient.requestCancel).not.toHaveBeenCalled();
  });
});
