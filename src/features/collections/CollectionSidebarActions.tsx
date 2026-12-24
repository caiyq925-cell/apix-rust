import type { MessageKey } from '../../i18n';
import { FolderIcon, PlusIcon, RefreshIcon } from '../../icons';

interface Props {
  t: (key: MessageKey) => string;
  desktopReady: boolean;
  treeBusy: boolean;
  workspaceReady: boolean;
  requestCount: number;
  onNewCollection: () => void;
  onNewFolder: () => void;
  onRefresh: (trigger: HTMLButtonElement) => void;
  onNewRequest: () => void;
}

export function CollectionSidebarActions({
  t,
  desktopReady,
  treeBusy,
  workspaceReady,
  requestCount,
  onNewCollection,
  onNewFolder,
  onRefresh,
  onNewRequest,
}: Props) {
  return (
    <span className="heading-actions">
      <span className="heading-count">{requestCount}</span>
      <button
        type="button"
        className="icon-button tree-heading-button"
        aria-label={t('treeNewCollection')}
        title={t('treeNewCollection')}
        disabled={!desktopReady || treeBusy}
        onClick={onNewCollection}
      >
        <PlusIcon className="icon-sm" />
      </button>
      <button
        type="button"
        className="icon-button tree-heading-button"
        aria-label={t('treeNewFolder')}
        title={t('treeNewFolder')}
        disabled={!desktopReady || treeBusy || !workspaceReady}
        onClick={onNewFolder}
      >
        <FolderIcon className="icon-sm" />
      </button>
      <button
        type="button"
        className="icon-button tree-heading-button"
        aria-label={t('treeRefresh')}
        title={t('treeRefresh')}
        disabled={!desktopReady || treeBusy}
        onClick={(event) => onRefresh(event.currentTarget)}
      >
        <RefreshIcon className="icon-sm" />
      </button>
      <button
        type="button"
        className="outline-button small-button new-request-button"
        disabled={!desktopReady}
        onClick={onNewRequest}
      >
        {t('newRequest')}
      </button>
    </span>
  );
}
