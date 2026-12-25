import { type FormEvent, type RefObject, useEffect, useRef, useState } from 'react';
import type { EndpointTreeSummary, WorkspaceOpenResponse } from '../../contract/generated';
import { desktopClient } from '../../contract/client';
import type { MessageKey } from '../../i18n';
import type { ToastDraft } from '../../toast';
import { toApiError } from '../../workbench';
import { EndpointConfirmToast } from './EndpointConfirmToast';
import { EndpointTreeMenu } from './EndpointTreeMenu';
import { EndpointTreeNodes } from './EndpointTreeNodes';
import {
  applyEndpointTreeToWorkspace,
  type EndpointTabRef,
  type EndpointTreeMenuTarget,
  type EndpointTreeRenameTarget,
  findEndpointTreeFolder,
} from './endpointTreeModel';
import { endpointToDraftDto, newEndpointDraft } from './endpointEditorModel';

interface Props {
  collectionId: string;
  workspace: WorkspaceOpenResponse | null;
  collapsed: Set<string>;
  focusedKey: string | null;
  firstVisibleKey: string | null;
  activeEndpointTab: EndpointTabRef | null;
  desktopReady: boolean;
  t: (key: MessageKey) => string;
  onToggle: (key: string) => void;
  onFocusKey: (key: string) => void;
  itemRefs: RefObject<Map<string, HTMLDivElement>>;
  onOpenEndpoint: (
    collectionId: string,
    endpoint: { endpointId: string; name: string; method: string },
  ) => void;
  onWorkspaceChange: (view: WorkspaceOpenResponse) => void;
  onEndpointDeleted: (collectionId: string, endpointId: string) => void;
  pushToast: (toast: ToastDraft) => void;
}

type DialogState =
  | { kind: 'new-endpoint'; parentFolderId: string | null }
  | { kind: 'new-folder'; parentFolderId: string | null };

interface ConfirmState {
  kind: 'endpoint' | 'folder';
  id: string;
  collectionId: string;
  name: string;
}

const METHODS = ['GET', 'POST', 'PUT', 'DELETE', 'PATCH', 'HEAD', 'OPTIONS'] as const;

/** Endpoint tree rendering plus endpoint/folder context-menu CRUD and dialogs. */
export function EndpointTreeSection({
  collectionId,
  workspace,
  collapsed,
  focusedKey,
  firstVisibleKey,
  activeEndpointTab,
  desktopReady,
  t,
  onToggle,
  onFocusKey,
  itemRefs,
  onOpenEndpoint,
  onWorkspaceChange,
  onEndpointDeleted,
  pushToast,
}: Props) {
  const [menu, setMenu] = useState<EndpointTreeMenuTarget | null>(null);
  const [rename, setRename] = useState<EndpointTreeRenameTarget | null>(null);
  const [renameValue, setRenameValue] = useState('');
  const [dialog, setDialog] = useState<DialogState | null>(null);
  const [dialogName, setDialogName] = useState('');
  const [dialogMethod, setDialogMethod] = useState('GET');
  const [confirm, setConfirm] = useState<ConfirmState | null>(null);
  const [busy, setBusy] = useState(false);
  const renameInputRef = useRef<HTMLInputElement | null>(null);
  const dialogInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    if (menu === null) return;
    const first = document.querySelector<HTMLButtonElement>(
      '.endpoint-tree-menu [role="menuitem"]:not(:disabled)',
    );
    first?.focus();
  }, [menu]);

  useEffect(() => {
    if (rename === null) return;
    renameInputRef.current?.focus();
    renameInputRef.current?.select();
  }, [rename]);

  useEffect(() => {
    if (dialog === null) return;
    dialogInputRef.current?.focus();
  }, [dialog]);

  const tree =
    workspace?.endpointTrees?.find((entry) => entry.collectionId === collectionId) ?? null;
  if (tree === null || tree.nodes.length === 0) return null;
  const activeEndpointId =
    activeEndpointTab?.collectionId === collectionId ? activeEndpointTab.endpointId : null;
  const registerRef = (key: string, element: HTMLDivElement | null) => {
    if (element !== null) itemRefs.current.set(key, element);
    else itemRefs.current.delete(key);
  };

  const showError = (error: unknown, fallbackKey: MessageKey) => {
    const apiError = toApiError(error);
    if (apiError.code === 'SAVE_CONFLICT') {
      pushToast({
        key: 'tree',
        tone: 'error',
        message: { kind: 'plain', key: 'treeConflict' },
      });
      return;
    }
    if (apiError.code === 'STORAGE_ERROR') {
      pushToast({
        key: 'tree',
        tone: 'error',
        message: { kind: 'plain', key: 'treeStorageError' },
      });
      return;
    }
    if (apiError.fieldErrors.length > 0) {
      pushToast({
        key: 'field',
        tone: 'error',
        message: { kind: 'fields', error: apiError },
      });
      return;
    }
    if (apiError.code === 'INVALID_INPUT' && apiError.message === 'Folder is not empty') {
      pushToast({
        key: 'tree',
        tone: 'error',
        message: { kind: 'plain', key: 'folderDeleteNotEmpty' },
      });
      return;
    }
    pushToast({
      key: 'tree',
      tone: 'error',
      message: { kind: 'api', key: fallbackKey, error: apiError },
    });
  };

  const applyTree = (nextTree: EndpointTreeSummary) => {
    if (workspace === null) return;
    onWorkspaceChange(applyEndpointTreeToWorkspace(workspace, nextTree));
  };

  const refreshWorkspace = async () => {
    try {
      onWorkspaceChange(await desktopClient.workspaceOpen());
    } catch {
      // The write already succeeded; tree summary catches up on the next workspace refresh.
    }
  };

  const beginRename = (target: EndpointTreeRenameTarget) => {
    setMenu(null);
    setRename(target);
    setRenameValue(target.name);
  };

  const cancelRename = () => {
    setRename(null);
  };

  const submitRename = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (rename === null || busy) return;
    const trimmed = renameValue.trim();
    if (trimmed === '') {
      pushToast({
        key: 'tree',
        tone: 'error',
        message: { kind: 'plain', key: 'treeInvalidName' },
      });
      return;
    }
    if (trimmed === rename.name) {
      setRename(null);
      return;
    }
    const treeRevision = tree.revision;
    setBusy(true);
    try {
      if (rename.kind === 'endpoint') {
        const loaded = await desktopClient.endpointLoad({
          collectionId: rename.collectionId,
          endpointId: rename.id,
        });
        await desktopClient.endpointUpdate({
          collectionId: rename.collectionId,
          endpoint: { ...loaded.endpoint, name: trimmed },
          baseEndpointRevision: loaded.endpoint.revision,
          baseTreeRevision: treeRevision,
        });
        await refreshWorkspace();
        setRename(null);
        pushToast({
          key: 'tree',
          tone: 'success',
          message: { kind: 'plain', key: 'endpointRenamed' },
        });
      } else {
        const folder = await desktopClient.endpointFolderLoad({
          collectionId: rename.collectionId,
          folderId: rename.id,
        });
        const summary = await desktopClient.endpointFolderUpdate({
          collectionId: rename.collectionId,
          folder: { ...folder, name: trimmed },
          baseTreeRevision: treeRevision,
        });
        applyTree(summary);
        setRename(null);
        pushToast({
          key: 'tree',
          tone: 'success',
          message: { kind: 'plain', key: 'endpointFolderRenamed' },
        });
      }
    } catch (error) {
      showError(
        error,
        rename.kind === 'endpoint' ? 'endpointRenameFailed' : 'endpointFolderRenameFailed',
      );
    } finally {
      setBusy(false);
    }
  };

  const duplicateEndpoint = async (target: EndpointTreeMenuTarget) => {
    if (target.kind !== 'endpoint' || busy) return;
    setMenu(null);
    setBusy(true);
    try {
      const loaded = await desktopClient.endpointLoad({
        collectionId: target.collectionId,
        endpointId: target.id,
      });
      const copyName = `${loaded.endpoint.name}${t('endpointCopySuffix')}`;
      const created = await desktopClient.endpointCreate({
        collectionId: target.collectionId,
        ...(target.parentFolderId !== null ? { parentFolderId: target.parentFolderId } : {}),
        draft: endpointToDraftDto(loaded.endpoint, copyName),
        baseTreeRevision: tree.revision,
      });
      await refreshWorkspace();
      pushToast({
        key: 'tree',
        tone: 'success',
        message: { kind: 'plain', key: 'endpointCopied' },
      });
      onOpenEndpoint(target.collectionId, {
        endpointId: created.id,
        name: created.name,
        method: created.operation.extension.method.toUpperCase(),
      });
    } catch (error) {
      showError(error, 'endpointCopyFailed');
    } finally {
      setBusy(false);
    }
  };

  const openDialog = (kind: DialogState['kind'], parentFolderId: string | null) => {
    setMenu(null);
    setDialog({ kind, parentFolderId });
    setDialogName('');
    setDialogMethod('GET');
  };

  const closeDialog = () => {
    if (busy) return;
    setDialog(null);
  };

  const submitDialog = async (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (dialog === null || busy) return;
    const name = dialogName.trim();
    if (name === '') return;
    setBusy(true);
    try {
      if (dialog.kind === 'new-folder') {
        const summary = await desktopClient.endpointFolderCreate({
          collectionId,
          ...(dialog.parentFolderId !== null ? { parentFolderId: dialog.parentFolderId } : {}),
          name,
          ...(tree.revision !== '' ? { baseTreeRevision: tree.revision } : {}),
        });
        applyTree(summary);
        setDialog(null);
        pushToast({
          key: 'tree',
          tone: 'success',
          message: { kind: 'plain', key: 'endpointFolderCreated' },
        });
      } else {
        const created = await desktopClient.endpointCreate({
          collectionId,
          ...(dialog.parentFolderId !== null ? { parentFolderId: dialog.parentFolderId } : {}),
          draft: newEndpointDraft(name, dialogMethod),
          baseTreeRevision: tree.revision,
        });
        await refreshWorkspace();
        setDialog(null);
        pushToast({
          key: 'tree',
          tone: 'success',
          message: { kind: 'plain', key: 'endpointCreated' },
        });
        onOpenEndpoint(collectionId, {
          endpointId: created.id,
          name: created.name,
          method: created.operation.extension.method.toUpperCase(),
        });
      }
    } catch (error) {
      showError(
        error,
        dialog.kind === 'new-folder' ? 'endpointFolderCreateFailed' : 'endpointCreateFailed',
      );
    } finally {
      setBusy(false);
    }
  };

  const requestDelete = (target: EndpointTreeMenuTarget) => {
    setMenu(null);
    if (target.kind === 'folder') {
      const folder = findEndpointTreeFolder(tree, target.id);
      if (folder !== null && folder.children.length > 0) {
        pushToast({
          key: 'tree',
          tone: 'error',
          message: { kind: 'plain', key: 'folderDeleteNotEmpty' },
        });
        return;
      }
    }
    setConfirm({
      kind: target.kind,
      id: target.id,
      collectionId: target.collectionId,
      name: target.name,
    });
  };

  const confirmDelete = async () => {
    if (confirm === null || busy) return;
    const target = confirm;
    setBusy(true);
    try {
      if (target.kind === 'endpoint') {
        const summary = await desktopClient.endpointDelete({
          collectionId: target.collectionId,
          endpointId: target.id,
          baseTreeRevision: tree.revision,
        });
        applyTree(summary);
        setConfirm(null);
        onEndpointDeleted(target.collectionId, target.id);
        pushToast({
          key: 'tree',
          tone: 'success',
          message: { kind: 'plain', key: 'endpointDeleted' },
        });
      } else {
        const summary = await desktopClient.endpointFolderDelete({
          collectionId: target.collectionId,
          folderId: target.id,
          baseTreeRevision: tree.revision,
        });
        applyTree(summary);
        setConfirm(null);
        pushToast({
          key: 'tree',
          tone: 'success',
          message: { kind: 'plain', key: 'endpointFolderDeleted' },
        });
      }
    } catch (error) {
      setConfirm(null);
      showError(
        error,
        target.kind === 'endpoint' ? 'endpointDeleteFailed' : 'endpointFolderDeleteFailed',
      );
    } finally {
      setBusy(false);
    }
  };

  const renderRenameRow = (key: string) => (
    <form className="tree-rename-form endpoint-rename-form" onSubmit={submitRename}>
      <input
        ref={renameInputRef}
        type="text"
        className="tree-rename-input"
        aria-label={t('treeRenameInput')}
        value={renameValue}
        maxLength={128}
        disabled={busy}
        onChange={(event) => setRenameValue(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === 'Escape') {
            event.preventDefault();
            event.stopPropagation();
            cancelRename();
          }
        }}
      />
      <button
        type="submit"
        className="outline-button small-button tree-rename-save"
        disabled={busy}
      >
        {t('treeConfirmAction')}
      </button>
      <button
        type="button"
        className="outline-button small-button tree-rename-cancel"
        disabled={busy}
        onClick={cancelRename}
      >
        {t('treeCancel')}
      </button>
      <span className="tree-rename-anchor" data-tree-key={key} hidden />
    </form>
  );

  return (
    <div className="endpoint-tree-section" data-endpoint-tree-collection={collectionId}>
      <EndpointTreeNodes
        nodes={tree.nodes}
        collectionId={collectionId}
        level={2}
        collapsed={collapsed}
        focusedKey={focusedKey}
        firstVisibleKey={firstVisibleKey}
        activeEndpointId={activeEndpointId}
        t={t}
        onToggle={onToggle}
        onFocusKey={onFocusKey}
        registerRef={registerRef}
        onOpenEndpoint={onOpenEndpoint}
        parentFolderId={null}
        disabled={!desktopReady || busy}
        openMenu={menu}
        onOpenMenu={(target) => {
          setMenu((current) =>
            current !== null &&
            current.kind === target.kind &&
            current.id === target.id &&
            current.collectionId === target.collectionId
              ? null
              : target,
          );
        }}
        renderMenu={(target) => (
          <EndpointTreeMenu
            target={target}
            t={t}
            onRename={(item) => beginRename(item)}
            onCopy={(item) => void duplicateEndpoint(item)}
            onNewEndpoint={(item) => openDialog('new-endpoint', item.id)}
            onNewFolder={(item) => openDialog('new-folder', item.id)}
            onDelete={(item) => requestDelete(item)}
            onClose={() => setMenu(null)}
          />
        )}
        renameTarget={rename === null ? null : { kind: rename.kind, id: rename.id }}
        onBeginRename={beginRename}
        renderRenameRow={renderRenameRow}
      />
      {dialog !== null ? (
        <div className="tree-dialog-backdrop endpoint-tree-dialog-backdrop">
          <div
            className="tree-dialog endpoint-tree-dialog"
            role="dialog"
            aria-modal="true"
            aria-label={t(
              dialog.kind === 'new-folder' ? 'treeDialogNewFolder' : 'endpointDialogNewEndpoint',
            )}
            onKeyDown={(event) => {
              if (event.key === 'Escape') {
                event.preventDefault();
                closeDialog();
              }
            }}
          >
            <form className="tree-dialog-form" onSubmit={submitDialog}>
              <strong className="tree-dialog-title">
                {t(
                  dialog.kind === 'new-folder'
                    ? 'treeDialogNewFolder'
                    : 'endpointDialogNewEndpoint',
                )}
              </strong>
              {dialog.kind === 'new-endpoint' ? (
                <label className="tree-dialog-field">
                  <span>{t('method')}</span>
                  <select
                    aria-label={t('method')}
                    value={dialogMethod}
                    disabled={busy}
                    onChange={(event) => setDialogMethod(event.target.value)}
                  >
                    {METHODS.map((method) => (
                      <option key={method} value={method}>
                        {method}
                      </option>
                    ))}
                  </select>
                </label>
              ) : null}
              <label className="tree-dialog-field">
                <span>{t('treeNameInput')}</span>
                <input
                  ref={dialogInputRef}
                  type="text"
                  aria-label={t('treeNameInput')}
                  placeholder={t('treeNamePlaceholder')}
                  value={dialogName}
                  maxLength={128}
                  disabled={busy}
                  onChange={(event) => setDialogName(event.target.value)}
                />
              </label>
              <div className="tree-dialog-actions">
                <button
                  type="button"
                  className="outline-button small-button tree-dialog-cancel"
                  disabled={busy}
                  onClick={closeDialog}
                >
                  {t('treeCancel')}
                </button>
                <button
                  type="submit"
                  className="outline-button small-button tree-dialog-confirm"
                  disabled={busy || dialogName.trim() === ''}
                >
                  {t('treeCreateAction')}
                </button>
              </div>
            </form>
          </div>
        </div>
      ) : null}
      {confirm !== null ? (
        <EndpointConfirmToast
          dialogLabel={t(
            confirm.kind === 'endpoint' ? 'endpointDeletePrompt' : 'endpointFolderDeletePrompt',
          )}
          name={confirm.name}
          cancelLabel={t(
            confirm.kind === 'endpoint' ? 'endpointDeleteCancel' : 'endpointFolderDeleteCancel',
          )}
          confirmLabel={t(
            confirm.kind === 'endpoint' ? 'endpointDeleteConfirm' : 'endpointFolderDeleteConfirm',
          )}
          onCancel={() => setConfirm(null)}
          onConfirm={() => void confirmDelete()}
        />
      ) : null}
    </div>
  );
}
