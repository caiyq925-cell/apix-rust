import type { ReactNode } from 'react';
import type { EndpointTreeNodeSummary } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { ChevronIcon, FolderIcon, MoreIcon } from '../../icons';
import {
  type EndpointNodeSummary,
  type EndpointTreeMenuTarget,
  type EndpointTreeRenameTarget,
  treeEndpointFolderKey,
  treeEndpointKey,
} from './endpointTreeModel';

interface Props {
  nodes: EndpointTreeNodeSummary[];
  collectionId: string;
  level: number;
  collapsed: Set<string>;
  focusedKey: string | null;
  firstVisibleKey: string | null;
  activeEndpointId: string | null;
  t: (key: MessageKey) => string;
  onToggle: (key: string) => void;
  onFocusKey: (key: string) => void;
  registerRef: (key: string, element: HTMLDivElement | null) => void;
  onOpenEndpoint: (collectionId: string, endpoint: EndpointNodeSummary) => void;
  parentFolderId?: string | null;
  disabled?: boolean;
  openMenu?: EndpointTreeMenuTarget | null;
  onOpenMenu?: (target: EndpointTreeMenuTarget) => void;
  renderMenu?: (target: EndpointTreeMenuTarget) => ReactNode;
  renameTarget?: { kind: 'endpoint' | 'folder'; id: string } | null;
  onBeginRename?: (target: EndpointTreeRenameTarget) => void;
  renderRenameRow?: (key: string) => ReactNode;
}

/** Recursive Folder + Endpoint sidebar rows for one collection endpoint tree. */
export function EndpointTreeNodes({
  nodes,
  collectionId,
  level,
  collapsed: collapsedTree,
  focusedKey,
  firstVisibleKey,
  activeEndpointId,
  t,
  onToggle,
  onFocusKey,
  registerRef,
  onOpenEndpoint,
  parentFolderId = null,
  disabled = false,
  openMenu = null,
  onOpenMenu,
  renderMenu,
  renameTarget = null,
  onBeginRename,
  renderRenameRow,
}: Props) {
  return (
    <>
      {nodes.map((node) => {
        if (node.kind === 'folder') {
          const key = treeEndpointFolderKey(node.id);
          const collapsed = collapsedTree.has(key);
          const tabIndex =
            focusedKey === key || (focusedKey === null && firstVisibleKey === key) ? 0 : -1;
          const target: EndpointTreeMenuTarget = {
            kind: 'folder',
            id: node.id,
            collectionId,
            parentFolderId,
            name: node.name,
          };
          const renaming = renameTarget?.kind === 'folder' && renameTarget.id === node.id;
          const menuOpen = openMenu?.kind === 'folder' && openMenu.id === node.id;
          return (
            <div
              key={key}
              role="treeitem"
              aria-level={level}
              aria-expanded={!collapsed}
              data-tree-key={key}
              className="tree-node tree-node-endpoint-folder"
              tabIndex={tabIndex}
              ref={(element) => {
                registerRef(key, element);
              }}
              onFocus={() => onFocusKey(key)}
              onContextMenu={(event) => {
                if (onOpenMenu === undefined) return;
                event.preventDefault();
                onOpenMenu(target);
              }}
              onKeyDown={(event) => {
                if (event.key !== 'F2' || onBeginRename === undefined || renaming) return;
                event.preventDefault();
                event.stopPropagation();
                onBeginRename(target);
              }}
            >
              {renaming && renderRenameRow !== undefined ? (
                renderRenameRow(key)
              ) : (
                <div className="tree-row folder-row endpoint-folder-row">
                  <button
                    type="button"
                    className="tree-toggle"
                    aria-label={`${collapsed ? t('treeExpand') : t('treeCollapse')} ${node.name}`}
                    title={`${collapsed ? t('treeExpand') : t('treeCollapse')} ${node.name}`}
                    onClick={(event) => {
                      event.stopPropagation();
                      onToggle(key);
                    }}
                  >
                    <ChevronIcon className={collapsed ? 'tree-chevron' : 'tree-chevron is-open'} />
                  </button>
                  <span className="tree-label folder-label endpoint-folder-label" title={node.name}>
                    <FolderIcon className="tree-folder-icon" />
                    <span className="tree-name">{node.name}</span>
                  </span>
                  {onOpenMenu !== undefined ? (
                    <button
                      type="button"
                      className="icon-button tree-more endpoint-tree-more"
                      aria-label={t('treeActions')}
                      title={`${t('treeActions')} ${node.name}`}
                      disabled={disabled}
                      onClick={(event) => {
                        event.stopPropagation();
                        onOpenMenu(target);
                      }}
                    >
                      <MoreIcon className="icon-sm" />
                    </button>
                  ) : null}
                </div>
              )}
              {menuOpen && renderMenu !== undefined ? renderMenu(target) : null}
              {!collapsed ? (
                <div className="tree-group">
                  <EndpointTreeNodes
                    nodes={node.children}
                    collectionId={collectionId}
                    level={level + 1}
                    collapsed={collapsedTree}
                    focusedKey={focusedKey}
                    firstVisibleKey={firstVisibleKey}
                    activeEndpointId={activeEndpointId}
                    t={t}
                    onToggle={onToggle}
                    onFocusKey={onFocusKey}
                    registerRef={registerRef}
                    onOpenEndpoint={onOpenEndpoint}
                    parentFolderId={node.id}
                    disabled={disabled}
                    openMenu={openMenu}
                    onOpenMenu={onOpenMenu}
                    renderMenu={renderMenu}
                    renameTarget={renameTarget}
                    onBeginRename={onBeginRename}
                    renderRenameRow={renderRenameRow}
                  />
                </div>
              ) : null}
            </div>
          );
        }
        const key = treeEndpointKey(node.endpointId);
        const active = activeEndpointId === node.endpointId;
        const tabIndex =
          focusedKey === key || (focusedKey === null && firstVisibleKey === key) ? 0 : -1;
        const target: EndpointTreeMenuTarget = {
          kind: 'endpoint',
          id: node.endpointId,
          collectionId,
          parentFolderId,
          name: node.name,
          method: node.method,
          path: node.path,
        };
        const renaming = renameTarget?.kind === 'endpoint' && renameTarget.id === node.endpointId;
        const menuOpen = openMenu?.kind === 'endpoint' && openMenu.id === node.endpointId;
        return (
          <div
            key={key}
            role="treeitem"
            aria-level={level}
            aria-selected={active}
            data-tree-key={key}
            data-endpoint-id={node.endpointId}
            className={
              active ? 'tree-node tree-node-endpoint is-active' : 'tree-node tree-node-endpoint'
            }
            tabIndex={tabIndex}
            ref={(element) => {
              registerRef(key, element);
            }}
            onFocus={() => onFocusKey(key)}
            onContextMenu={(event) => {
              if (onOpenMenu === undefined) return;
              event.preventDefault();
              onOpenMenu(target);
            }}
            onKeyDown={(event) => {
              if (event.key !== 'F2' || onBeginRename === undefined || renaming) return;
              event.preventDefault();
              event.stopPropagation();
              onBeginRename(target);
            }}
          >
            {renaming && renderRenameRow !== undefined ? (
              renderRenameRow(key)
            ) : (
              <div className="tree-row endpoint-row">
                <button
                  type="button"
                  className={
                    active ? 'request-item selected tree-label' : 'request-item tree-label'
                  }
                  title={`${node.method} ${node.path} · ${node.name}`}
                  onClick={() => onOpenEndpoint(collectionId, node)}
                >
                  <span className={`method-tag method-${node.method.toLowerCase()}`}>
                    {node.method}
                  </span>
                  <span className="item-url">{node.name}</span>
                  <span className="endpoint-path">{node.path}</span>
                </button>
                {onOpenMenu !== undefined ? (
                  <button
                    type="button"
                    className="icon-button tree-more endpoint-tree-more"
                    aria-label={t('treeActions')}
                    title={`${t('treeActions')} ${node.name}`}
                    disabled={disabled}
                    onClick={(event) => {
                      event.stopPropagation();
                      onOpenMenu(target);
                    }}
                  >
                    <MoreIcon className="icon-sm" />
                  </button>
                ) : null}
              </div>
            )}
            {menuOpen && renderMenu !== undefined ? renderMenu(target) : null}
          </div>
        );
      })}
    </>
  );
}
