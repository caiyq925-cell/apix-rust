import type { MessageKey } from '../../i18n';
import type { EndpointTreeMenuTarget } from './endpointTreeModel';

interface Props {
  target: EndpointTreeMenuTarget;
  t: (key: MessageKey) => string;
  onRename: (target: EndpointTreeMenuTarget) => void;
  onCopy: (target: EndpointTreeMenuTarget) => void;
  onNewEndpoint: (target: EndpointTreeMenuTarget) => void;
  onNewFolder: (target: EndpointTreeMenuTarget) => void;
  onDelete: (target: EndpointTreeMenuTarget) => void;
  onClose: () => void;
}

/** Endpoint/folder context menu rendered inside the tree row (DOM menu, no native menu). */
export function EndpointTreeMenu({
  target,
  t,
  onRename,
  onCopy,
  onNewEndpoint,
  onNewFolder,
  onDelete,
  onClose,
}: Props) {
  const item = (key: MessageKey, action: () => void, danger = false) => (
    <button
      type="button"
      role="menuitem"
      className={danger ? 'tree-menu-item is-danger' : 'tree-menu-item'}
      onClick={(event) => {
        event.stopPropagation();
        action();
      }}
    >
      {t(key)}
    </button>
  );
  return (
    <div
      className="tree-menu endpoint-tree-menu"
      role="menu"
      aria-label={t('treeActions')}
      onClick={(event) => event.stopPropagation()}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.preventDefault();
          event.stopPropagation();
          onClose();
        }
      }}
    >
      {item('treeRename', () => onRename(target))}
      {target.kind === 'endpoint' ? item('endpointMenuCopy', () => onCopy(target)) : null}
      {target.kind === 'folder' ? (
        <>
          {item('endpointMenuNewEndpoint', () => onNewEndpoint(target))}
          {item('endpointMenuNewFolder', () => onNewFolder(target))}
        </>
      ) : null}
      {item('treeDelete', () => onDelete(target), true)}
    </div>
  );
}
