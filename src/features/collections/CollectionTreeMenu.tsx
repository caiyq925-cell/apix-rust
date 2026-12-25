import type { TreeMenuState } from '../../appModel';
import type { WorkspaceOpenResponse } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { locateNode, treeCollectionKey, treeFolderKey, treeRequestKey } from './treeModel';

export interface CollectionTreeMenuActions {
  onClose: (menuKey: string) => void;
  onRename: (menu: TreeMenuState) => void;
  onNewFolder: (collectionId: string, parentFolderId: string | null) => void;
  onNewRequest: (collectionId: string, folderId: string | null) => void;
  onOpenNodeAuth: (
    kind: 'collection' | 'folder',
    id: string,
    collectionId: string,
    name: string,
  ) => void;
  onMoveStep: (menu: TreeMenuState, direction: 'up' | 'down') => void;
  onMoveInto: (menu: TreeMenuState) => void;
  onDelete: (menu: TreeMenuState) => void;
}

interface Props {
  menu: TreeMenuState;
  workspace: WorkspaceOpenResponse | null;
  t: (key: MessageKey) => string;
  actions: CollectionTreeMenuActions;
}

function menuKeyOf(menu: TreeMenuState): string {
  if (menu.kind === 'collection') return treeCollectionKey(menu.id);
  if (menu.kind === 'folder') return treeFolderKey(menu.id);
  return treeRequestKey(menu.id);
}

/** Collection/folder/request context menu extracted from App without behavior change. */
export function CollectionTreeMenu({ menu, workspace, t, actions }: Props) {
  const collection = workspace?.collections.find((item) => item.id === menu.collectionId) ?? null;
  const nodeKind = menu.kind === 'folder' ? 'folder' : 'request';
  const location =
    menu.kind === 'collection' || collection === null
      ? null
      : locateNode(collection, nodeKind, menu.id);
  const canMoveUp = location !== null && location.index > 0;
  const canMoveDown = location !== null && location.index < location.siblingCount - 1;
  const closeMenu = () => actions.onClose(menuKeyOf(menu));
  const actionItem = (key: MessageKey, action: () => void, disabled = false, danger = false) => (
    <button
      type="button"
      role="menuitem"
      className={danger ? 'tree-menu-item is-danger' : 'tree-menu-item'}
      disabled={disabled}
      onClick={(event) => {
        event.stopPropagation();
        if (disabled) return;
        action();
      }}
    >
      {t(key)}
    </button>
  );
  return (
    <div
      className="tree-menu"
      role="menu"
      aria-label={t('treeActions')}
      onClick={(event) => event.stopPropagation()}
      onKeyDown={(event) => {
        if (event.key === 'Escape') {
          event.preventDefault();
          event.stopPropagation();
          closeMenu();
        }
      }}
    >
      {menu.kind === 'collection' ? (
        <>
          {actionItem('treeRename', () => actions.onRename(menu))}
          {actionItem('treeNewFolder', () => actions.onNewFolder(menu.collectionId, null))}
          {actionItem('treeNewRequest', () => actions.onNewRequest(menu.collectionId, null))}
          {actionItem('treeAuthMenu', () =>
            actions.onOpenNodeAuth(
              'collection',
              menu.collectionId,
              menu.collectionId,
              collection?.name ?? menu.name,
            ),
          )}
          {actionItem('treeDelete', () => actions.onDelete(menu), false, true)}
        </>
      ) : (
        <>
          {actionItem('treeRename', () => actions.onRename(menu))}
          {actionItem('treeMoveUp', () => actions.onMoveStep(menu, 'up'), !canMoveUp)}
          {actionItem('treeMoveDown', () => actions.onMoveStep(menu, 'down'), !canMoveDown)}
          {actionItem('treeMoveInto', () => actions.onMoveInto(menu))}
          {menu.kind === 'folder'
            ? actionItem('treeAuthMenu', () =>
                actions.onOpenNodeAuth('folder', menu.id, menu.collectionId, menu.name),
              )
            : null}
          {menu.kind === 'folder'
            ? actionItem('treeNewSubfolder', () => actions.onNewFolder(menu.collectionId, menu.id))
            : null}
          {menu.kind === 'folder'
            ? actionItem('treeNewRequest', () => actions.onNewRequest(menu.collectionId, menu.id))
            : null}
          {actionItem('treeDelete', () => actions.onDelete(menu), false, true)}
        </>
      )}
    </div>
  );
}
