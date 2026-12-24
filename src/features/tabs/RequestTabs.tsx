import {
  forwardRef,
  type KeyboardEvent as ReactKeyboardEvent,
  type ReactNode,
  useEffect,
  useImperativeHandle,
  useRef,
} from 'react';
import type { MessageKey } from '../../i18n';
import { CloseIcon } from '../../icons';
import { tabDisplayTitle, tabRunning } from './tabModel';
import type { TabState } from './types';

export interface RequestTabsHandle {
  focusTab: (tabId: string) => void;
}

interface Props {
  tabs: TabState[];
  activeTabId: string;
  desktopReady: boolean;
  t: (key: MessageKey) => string;
  onActivate: (tabId: string) => void;
  onNewTab: (trigger: HTMLElement) => void;
  onCloseTab: (tabId: string, trigger: HTMLElement) => void;
  authControl: ReactNode;
  interactionLocked?: boolean;
}

function scrollNodeIntoView(node: HTMLElement | null | undefined): void {
  if (node === null || node === undefined) return;
  const group = node.parentElement;
  const target = group !== null && group.classList.contains('request-tab-group') ? group : node;
  if (typeof target.scrollIntoView === 'function') {
    target.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }
}

export const RequestTabs = forwardRef<RequestTabsHandle, Props>(function RequestTabs(
  {
    tabs,
    activeTabId,
    desktopReady,
    t,
    onActivate,
    onNewTab,
    onCloseTab,
    authControl,
    interactionLocked = false,
  },
  ref,
) {
  const tabRefs = useRef<Map<string, HTMLDivElement>>(new Map());

  useImperativeHandle(
    ref,
    () => ({
      focusTab: (tabId: string) => {
        const node = tabRefs.current.get(tabId);
        if (node !== undefined && typeof node.focus === 'function') node.focus();
        scrollNodeIntoView(node);
      },
    }),
    [],
  );

  useEffect(() => {
    scrollNodeIntoView(tabRefs.current.get(activeTabId));
  }, [activeTabId]);

  const focusAndActivate = (tabId: string) => {
    if (interactionLocked) return;
    onActivate(tabId);
    const node = tabRefs.current.get(tabId);
    if (node !== undefined && typeof node.focus === 'function') node.focus();
    scrollNodeIntoView(node);
  };

  const handleTabKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>, tabId: string) => {
    const index = tabs.findIndex((tab) => tab.id === tabId);
    if (index < 0) return;
    let targetIndex: number | null = null;
    if (event.key === 'ArrowRight') targetIndex = (index + 1) % tabs.length;
    else if (event.key === 'ArrowLeft') targetIndex = (index - 1 + tabs.length) % tabs.length;
    else if (event.key === 'Home') targetIndex = 0;
    else if (event.key === 'End') targetIndex = tabs.length - 1;
    else if (event.key === 'Enter' || event.key === ' ') {
      event.preventDefault();
      focusAndActivate(tabId);
      return;
    }
    if (targetIndex === null) return;
    event.preventDefault();
    const target = tabs[targetIndex];
    focusAndActivate(target.id);
  };

  return (
    <div className="tab-strip">
      <div className="tab-strip-scroll" role="tablist" aria-label={t('requestTabsLabel')}>
        {tabs.map((tab) => {
          const isActive = tab.id === activeTabId;
          const running = tabRunning(tab);
          const method = tab.draft.method;
          const title = tabDisplayTitle(tab, t('requestTab'));
          const nameParts = [`${method} ${title}`];
          if (tab.dirty) nameParts.push(t('dirty'));
          if (running) nameParts.push(t('tabRunning'));
          return (
            <div
              key={tab.id}
              className={isActive ? 'request-tab-group is-active' : 'request-tab-group'}
              data-tab-id={tab.id}
            >
              <div
                ref={(node) => {
                  if (node === null) tabRefs.current.delete(tab.id);
                  else tabRefs.current.set(tab.id, node);
                }}
                role="tab"
                aria-selected={isActive}
                aria-disabled={interactionLocked ? true : undefined}
                aria-label={nameParts.join(' · ')}
                tabIndex={isActive ? 0 : -1}
                className={isActive ? 'request-tab is-active' : 'request-tab'}
                title={title}
                data-request-id={tab.requestId ?? ''}
                data-dirty={tab.dirty ? 'true' : 'false'}
                data-running={running ? 'true' : 'false'}
                onClick={() => {
                  if (!interactionLocked) onActivate(tab.id);
                }}
                onKeyDown={(event) => handleTabKeyDown(event, tab.id)}
              >
                <span className={`method-tag method-${method.toLowerCase()}`}>{method}</span>
                <span className="tab-url">{title}</span>
                {tab.dirty ? <span className="tab-dot is-dirty" aria-hidden="true" /> : null}
                {running ? <span className="tab-running-dot" aria-hidden="true" /> : null}
              </div>
              <button
                type="button"
                className="tab-close"
                aria-label={t('closeTab')}
                title={t('closeTab')}
                disabled={interactionLocked}
                onClick={(event) => {
                  event.stopPropagation();
                  if (!interactionLocked) onCloseTab(tab.id, event.currentTarget);
                }}
                onKeyDown={(event) => {
                  if (event.key !== 'Enter' && event.key !== ' ') return;
                  event.preventDefault();
                  event.stopPropagation();
                  if (!interactionLocked) onCloseTab(tab.id, event.currentTarget);
                }}
              >
                <CloseIcon className="icon-sm" />
              </button>
            </div>
          );
        })}
        <button
          type="button"
          className="tab-new-button"
          aria-label={t('newTab')}
          title={t('newTab')}
          disabled={!desktopReady || interactionLocked}
          onClick={(event) => {
            if (!interactionLocked) onNewTab(event.currentTarget);
          }}
        >
          +
        </button>
      </div>
      <div className="tab-strip-actions">{authControl}</div>
    </div>
  );
});
