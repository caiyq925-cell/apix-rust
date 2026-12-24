import { useEffect, useRef, useState } from 'react';
import type { AuthConfig, AuthMode, WorkspaceOpenResponse } from '../../contract/generated';
import { findFolderInNodes } from '../collections/treeModel';
import type { MessageKey } from '../../i18n';
import type { AuthController } from './useAuthController';

interface Props {
  t: (key: MessageKey) => string;
  desktopReady: boolean;
  workspace: WorkspaceOpenResponse | null;
  configs: AuthConfig[];
  controller: AuthController;
}

function readNodeAuth(
  workspace: WorkspaceOpenResponse | null,
  collectionId: string,
  nodeKind: 'collection' | 'folder',
  nodeId: string | null,
): { mode: AuthMode; authRef: string } {
  const collection = workspace?.collections.find((item) => item.id === collectionId);
  if (collection === undefined)
    return { mode: nodeKind === 'collection' ? 'none' : 'inherit', authRef: '' };
  if (nodeKind === 'collection') {
    return { mode: collection.authMode ?? 'none', authRef: collection.authRef ?? '' };
  }
  const folder = nodeId !== null ? findFolderInNodes(collection.nodes, nodeId) : null;
  return {
    mode: folder?.authMode ?? 'inherit',
    authRef: folder?.authRef ?? '',
  };
}

export function NodeAuthDialog({ t, desktopReady, workspace, configs, controller }: Props) {
  const dialog = controller.nodeAuthDialog;
  const dialogRef = useRef<HTMLDivElement | null>(null);
  const selectRef = useRef<HTMLSelectElement | null>(null);
  const initial =
    dialog === null
      ? { mode: 'none' as AuthMode, authRef: '' }
      : readNodeAuth(workspace, dialog.collectionId, dialog.nodeKind, dialog.nodeId);
  const [mode, setMode] = useState<AuthMode>(initial.mode);
  const [authRef, setAuthRef] = useState(initial.authRef);
  const [conflict, setConflict] = useState(false);

  useEffect(() => {
    if (dialog === null) return;
    const fresh = readNodeAuth(workspace, dialog.collectionId, dialog.nodeKind, dialog.nodeId);
    setMode(fresh.mode);
    setAuthRef(fresh.authRef);
    setConflict(false);
  }, [dialog, workspace]);

  useEffect(() => {
    if (dialog !== null) selectRef.current?.focus();
  }, [dialog]);

  if (dialog === null) return null;
  const isCollection = dialog.nodeKind === 'collection';
  const missing =
    mode === 'config' && authRef !== '' && !configs.some((item) => item.id === authRef);
  const authRefMissing = mode === 'config' && authRef === '';
  const title = isCollection ? t('treeAuthDialogCollection') : t('treeAuthDialogFolder');

  const reload = async () => {
    const view = await controller.reloadNodeAuth();
    if (view === null) return;
    const fresh = readNodeAuth(view, dialog.collectionId, dialog.nodeKind, dialog.nodeId);
    setMode(fresh.mode);
    setAuthRef(fresh.authRef);
    setConflict(false);
  };

  const save = async () => {
    if (authRefMissing) return;
    const result = await controller.saveNodeAuth(mode, mode === 'config' ? authRef : null);
    if (result === 'conflict') setConflict(true);
  };

  return (
    <div className="tree-dialog-backdrop">
      <div
        ref={dialogRef}
        className="tree-dialog node-auth-dialog"
        role="dialog"
        aria-modal="true"
        aria-label={title}
        onKeyDown={(event) => {
          if (event.key === 'Escape') {
            event.preventDefault();
            controller.closeNodeAuth();
          }
        }}
      >
        <form
          className="tree-dialog-form"
          onSubmit={(event) => {
            event.preventDefault();
            void save();
          }}
        >
          <strong className="tree-dialog-title">{t('treeAuthDialogTitle')}</strong>
          <p className="tree-dialog-target">{dialog.label}</p>
          <label className="tree-dialog-field">
            <span>{t('treeAuthModeLabel')}</span>
            <select
              ref={selectRef}
              aria-label={t('treeAuthModeLabel')}
              value={mode}
              disabled={controller.busy}
              onChange={(event) => {
                const next = event.target.value as AuthMode;
                setMode(next);
                if (next !== 'config') setAuthRef('');
                setConflict(false);
              }}
            >
              {!isCollection ? <option value="inherit">{t('authModeInherit')}</option> : null}
              <option value="none">{t('authModeNone')}</option>
              <option value="config">{t('authModeConfig')}</option>
            </select>
          </label>
          {mode === 'config' ? (
            <label className="tree-dialog-field">
              <span>{t('treeAuthRefLabel')}</span>
              <select
                aria-label={t('treeAuthRefLabel')}
                value={authRef}
                disabled={controller.busy}
                onChange={(event) => {
                  setAuthRef(event.target.value);
                  setConflict(false);
                }}
              >
                <option value="">{t('authConfigSelectPlaceholder')}</option>
                {configs.map((auth) => (
                  <option key={auth.id} value={auth.id}>
                    {auth.name}
                  </option>
                ))}
                {missing ? <option value={authRef}>{t('treeAuthMissing')}</option> : null}
              </select>
            </label>
          ) : null}
          {configs.length === 0 && mode === 'config' ? (
            <p className="auth-hint">{t('treeAuthNoConfigs')}</p>
          ) : null}
          {missing ? <p className="auth-hint auth-warning-text">{t('treeAuthMissing')}</p> : null}
          {conflict ? (
            <p className="auth-warning-text" role="alert">
              {t('treeAuthConflict')}
            </p>
          ) : null}
          <div className="tree-dialog-actions">
            {conflict ? (
              <button
                type="button"
                className="outline-button small-button tree-auth-reload"
                disabled={controller.busy}
                onClick={() => void reload()}
              >
                {t('treeAuthReload')}
              </button>
            ) : null}
            <button
              type="button"
              className="outline-button small-button tree-dialog-cancel"
              disabled={controller.busy}
              onClick={controller.closeNodeAuth}
            >
              {t('treeAuthCancel')}
            </button>
            <button
              type="submit"
              className="outline-button small-button tree-dialog-confirm tree-auth-save"
              disabled={!desktopReady || controller.busy || authRefMissing}
            >
              {controller.busy ? t('treeAuthSaving') : t('treeAuthSave')}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
