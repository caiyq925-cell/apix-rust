import type { EndpointTreeNodeSummary } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { ChevronIcon, FolderIcon } from '../../icons';
import {
  type EndpointNodeSummary,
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
}: Props) {
  return (
    <>
      {nodes.map((node) => {
        if (node.kind === 'folder') {
          const key = treeEndpointFolderKey(node.id);
          const collapsed = collapsedTree.has(key);
          const tabIndex =
            focusedKey === key || (focusedKey === null && firstVisibleKey === key) ? 0 : -1;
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
            >
              <div className="tree-row folder-row">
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
              </div>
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
          >
            <div className="tree-row endpoint-row">
              <button
                type="button"
                className={active ? 'request-item selected tree-label' : 'request-item tree-label'}
                title={`${node.method} ${node.path} · ${node.name}`}
                onClick={() => onOpenEndpoint(collectionId, node)}
              >
                <span className={`method-tag method-${node.method.toLowerCase()}`}>
                  {node.method}
                </span>
                <span className="item-url">{node.name}</span>
                <span className="endpoint-path">{node.path}</span>
              </button>
            </div>
          </div>
        );
      })}
    </>
  );
}
