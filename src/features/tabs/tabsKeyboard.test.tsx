import { act, cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from '../../App';
import {
  installS2bDefaults,
  LONG_REQUESTS,
  longTitlesWorkspace,
  restoreS2bEnvironment,
  startedEvent,
} from './tabsS2bSupport';
import {
  closeButton,
  flushMicrotasks,
  mockExecutions,
  openViaTree,
  tabByTitle,
  tabElements,
  urlInput,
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

const LONG_KEYS = [
  ['items/one', LONG_REQUESTS['req-long-1'].url, 'req-long-1'],
  ['items/two', LONG_REQUESTS['req-long-2'].url, 'req-long-2'],
  ['items/three', LONG_REQUESTS['req-long-3'].url, 'req-long-3'],
  ['items/four', LONG_REQUESTS['req-long-4'].url, 'req-long-4'],
  ['items/five', LONG_REQUESTS['req-long-5'].url, 'req-long-5'],
  ['items/six', LONG_REQUESTS['req-long-6'].url, 'req-long-6'],
  ['items/seven', LONG_REQUESTS['req-long-7'].url, 'req-long-7'],
  ['items/eight', LONG_REQUESTS['req-long-8'].url, 'req-long-8'],
] as const;

const originalScrollIntoView = Object.getOwnPropertyDescriptor(
  HTMLElement.prototype,
  'scrollIntoView',
);
let scrolled: HTMLElement[] = [];
const scrollSpy = vi.fn(function scrollIntoView(this: HTMLElement) {
  scrolled.push(this);
});

async function renderLongApp(): Promise<void> {
  render(<App />);
  await waitFor(() => expect(urlInput().value).toBe(LONG_REQUESTS['req-long-1'].url));
}

async function openLongTabs(count: number): Promise<void> {
  for (let index = 1; index < count; index += 1) {
    const [, url] = LONG_KEYS[index];
    const pattern = new RegExp(LONG_KEYS[index][0]);
    await openViaTree(pattern, url);
  }
}

function activeTabElement(): HTMLElement {
  return tabElements().find((tab) => tab.getAttribute('aria-selected') === 'true') as HTMLElement;
}

beforeEach(() => {
  installS2bDefaults({}, longTitlesWorkspace());
  scrolled = [];
  scrollSpy.mockClear();
  Object.defineProperty(HTMLElement.prototype, 'scrollIntoView', {
    configurable: true,
    value: scrollSpy,
  });
});

afterEach(() => {
  cleanup();
  restoreS2bEnvironment();
  if (originalScrollIntoView === undefined) {
    Reflect.deleteProperty(HTMLElement.prototype, 'scrollIntoView');
  } else {
    Object.defineProperty(HTMLElement.prototype, 'scrollIntoView', originalScrollIntoView);
  }
});

describe('V0.1-012 S2b tab strip keyboard, ARIA and long titles', () => {
  it('renders 6+ long-title tabs with roving tabindex, full names/titles and independently focusable close/new controls', async () => {
    await renderLongApp();
    await openLongTabs(8);
    const tabs = tabElements();
    expect(tabs).toHaveLength(8);
    const active = activeTabElement();
    expect(active.getAttribute('aria-selected')).toBe('true');
    expect(active.tabIndex).toBe(0);
    expect(active.getAttribute('aria-label')).toContain(LONG_REQUESTS['req-long-8'].url);
    expect(active.getAttribute('title')).toBe(LONG_REQUESTS['req-long-8'].url);
    expect(active.querySelector('.tab-url')?.textContent).toBe(LONG_REQUESTS['req-long-8'].url);
    for (const tab of tabs) {
      if (tab === active) continue;
      expect(tab.getAttribute('aria-selected')).toBe('false');
      expect(tab.tabIndex).toBe(-1);
      const requestId = tab.getAttribute('data-request-id') ?? '';
      const definition = LONG_REQUESTS[requestId];
      expect(tab.getAttribute('aria-label')).toBe(`${definition.method} ${definition.url}`);
      expect(tab.getAttribute('title')).toBe(definition.url);
      const close = closeButton(tab);
      expect(close.tagName).toBe('BUTTON');
      expect(close.tabIndex).toBe(0);
      expect(close.getAttribute('aria-label')).toBe('关闭标签页');
      close.focus();
      expect(document.activeElement).toBe(close);
    }
    const newButton = screen.getByRole('button', { name: '新建标签页' }) as HTMLButtonElement;
    expect(newButton.tagName).toBe('BUTTON');
    expect(newButton.tabIndex).toBe(0);
    expect(newButton.disabled).toBe(false);
    newButton.focus();
    expect(document.activeElement).toBe(newButton);
    expect(screen.getByRole('tablist', { name: '请求标签' })).toBeTruthy();
    expect(document.querySelector('.tab-strip-actions .request-auth-controls')).toBeTruthy();
  });

  it('supports Arrow/Home/End wrap and moves focus, activation and scroll visibility', async () => {
    await renderLongApp();
    await openLongTabs(8);
    await waitFor(() =>
      expect(activeTabElement().getAttribute('data-request-id')).toBe('req-long-8'),
    );
    const last = activeTabElement();
    last.focus();
    scrolled = [];
    fireEvent.keyDown(last, { key: 'ArrowRight' });
    expect(activeTabElement().getAttribute('data-request-id')).toBe('req-long-1');
    expect(document.activeElement).toBe(activeTabElement());
    expect(scrolled).toContain(activeTabElement().parentElement);
    expect(scrollSpy).toHaveBeenCalledWith({ block: 'nearest', inline: 'nearest' });

    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'ArrowLeft' });
    expect(activeTabElement().getAttribute('data-request-id')).toBe('req-long-8');
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'Home' });
    expect(activeTabElement().getAttribute('data-request-id')).toBe('req-long-1');
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'End' });
    expect(activeTabElement().getAttribute('data-request-id')).toBe('req-long-8');
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: 'ArrowLeft' });
    expect(activeTabElement().getAttribute('data-request-id')).toBe('req-long-7');
    expect(urlInput().value).toBe(LONG_REQUESTS['req-long-7'].url);
  });

  it('activates the focused tab with Enter/Space and keeps all controls reachable after close fallback', async () => {
    await renderLongApp();
    await openLongTabs(3);
    const second = tabByTitle(/items\/two/);
    second.focus();
    fireEvent.keyDown(second, { key: 'Enter' });
    expect(activeTabElement().getAttribute('data-request-id')).toBe('req-long-2');
    expect(urlInput().value).toBe(LONG_REQUESTS['req-long-2'].url);
    const first = tabByTitle(/items\/one/);
    first.focus();
    fireEvent.keyDown(first, { key: ' ' });
    expect(activeTabElement().getAttribute('data-request-id')).toBe('req-long-1');
    expect(urlInput().value).toBe(LONG_REQUESTS['req-long-1'].url);

    // Close active clean tab via its close button: focus and scroll land on the fallback tab.
    fireEvent.click(closeButton(tabByTitle(/items\/one/)));
    await waitFor(() => expect(tabElements()).toHaveLength(2));
    await waitFor(() => expect(document.activeElement).toBe(activeTabElement()));
    expect(activeTabElement().getAttribute('data-request-id')).toBe('req-long-2');
    expect(scrolled).toContain(activeTabElement().parentElement);

    // Close down to the last tab, then close it -> pristine blank tab focused.
    fireEvent.click(closeButton(tabByTitle(/items\/three/)));
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    fireEvent.click(closeButton(tabByTitle(/items\/two/)));
    await waitFor(() => expect(urlInput().value).toBe(''));
    const blankTab = activeTabElement();
    expect(blankTab.getAttribute('aria-label')).toContain('请求');
    await waitFor(() => expect(document.activeElement).toBe(blankTab));
  });

  it('cancels dirty close back to the close button and focuses the new active tab after confirmation', async () => {
    await renderLongApp();
    await openLongTabs(2);
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/dirty-long' } });
    const dirtyClose = closeButton(tabByTitle(/dirty-long/));
    dirtyClose.focus();
    fireEvent.click(dirtyClose);
    const dialog = await screen.findByRole('alertdialog');
    expect(document.activeElement).toBe(within(dialog).getByRole('button', { name: '保留标签' }));
    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(document.activeElement).toBe(dirtyClose);
    expect(tabElements()).toHaveLength(2);

    fireEvent.keyDown(dirtyClose, { key: 'Enter' });
    const enterDialog = await screen.findByRole('alertdialog');
    expect(within(enterDialog).getByRole('button', { name: '确认关闭标签' })).toBeTruthy();
    fireEvent.keyDown(document, { key: 'Escape' });
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(tabElements()).toHaveLength(2);
    fireEvent.keyDown(dirtyClose, { key: ' ' });
    const confirm = await screen.findByRole('alertdialog');
    fireEvent.click(within(confirm).getByRole('button', { name: '确认关闭标签' }));
    await waitFor(() => expect(tabElements()).toHaveLength(1));
    await waitFor(() => expect(document.activeElement).toBe(activeTabElement()));
    expect(activeTabElement().getAttribute('data-request-id')).toBe('req-long-1');
  });

  it('keeps method/title/dirty/running accessible names and labels in zh and en', async () => {
    const calls = mockExecutions();
    await renderLongApp();
    await openLongTabs(2);
    fireEvent.change(urlInput(), { target: { value: 'http://api.test/dirty-long' } });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(calls).toHaveLength(1));
    await act(async () => {
      calls[0].resolve({ executionId: 'exec-long' });
      await Promise.resolve();
    });
    act(() => calls[0].onEvent(startedEvent('exec-long', 1)));
    await waitFor(() => expect(tabByTitle(/dirty-long/).getAttribute('data-running')).toBe('true'));
    let label = tabByTitle(/dirty-long/).getAttribute('aria-label') ?? '';
    expect(label).toContain('POST http://api.test/dirty-long');
    expect(label).toContain('未保存');
    expect(label).toContain('运行中');
    expect(tabByTitle(/dirty-long/).getAttribute('aria-selected')).toBe('true');
    expect(closeButton(tabByTitle(/dirty-long/)).getAttribute('aria-label')).toBe('关闭标签页');

    fireEvent.change(screen.getByLabelText('语言'), { target: { value: 'en' } });
    label = tabByTitle(/dirty-long/).getAttribute('aria-label') ?? '';
    expect(label).toContain('POST http://api.test/dirty-long');
    expect(label).toContain('Dirty');
    expect(label).toContain('Running');
    expect(closeButton(tabByTitle(/dirty-long/)).getAttribute('aria-label')).toBe('Close tab');
    expect(screen.getByRole('button', { name: 'New tab' })).toBeTruthy();
    expect(screen.getByRole('tablist', { name: 'Request tabs' })).toBeTruthy();
    expect(tabByTitle(/dirty-long/).getAttribute('aria-selected')).toBe('true');
    await flushMicrotasks(2);
    expect(tabElements()).toHaveLength(2);
  });
});
