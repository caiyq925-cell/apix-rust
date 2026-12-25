import { useEffect, useState } from 'react';
import { desktopClient } from '../../contract/client';
import type { DataModelSummary, WorkspaceOpenResponse } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { PlusIcon } from '../../icons';
import { toApiError } from '../../workbench';
import { DataModelCreateDialog } from './DataModelCreateDialog';
import { newDataModelDraft } from './datamodelEditorModel';
import {
  notifyDataModelListChanged,
  pushDataModelToast,
  subscribeDataModelList,
} from './datamodelWorkspaceBus';

interface Props {
  collectionId: string;
  workspace: WorkspaceOpenResponse | null;
  desktopReady: boolean;
  t: (key: MessageKey) => string;
  onOpenDataModel: (collectionId: string, datamodel: { id: string; name: string }) => void;
}

/** v2 collection DataModel list with a create entry for the current collection. */
export function DataModelTreeSection({
  collectionId,
  workspace,
  desktopReady,
  t,
  onOpenDataModel,
}: Props) {
  const [models, setModels] = useState<DataModelSummary[]>([]);
  const [dialogOpen, setDialogOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const isV2 = workspace?.endpointTrees !== undefined;

  useEffect(() => {
    if (!isV2) {
      setModels([]);
      return;
    }
    let cancelled = false;
    const load = () => {
      void desktopClient
        .datamodelList({ collectionId })
        .then((response) => {
          if (!cancelled) setModels(response.datamodels);
        })
        .catch(() => {
          if (!cancelled) setModels([]);
        });
    };
    load();
    const unsubscribe = subscribeDataModelList((changedId) => {
      if (changedId === collectionId) load();
    });
    return () => {
      cancelled = true;
      unsubscribe();
    };
  }, [collectionId, isV2]);

  if (!isV2) return null;

  const createModel = async (name: string) => {
    if (busy || !desktopReady) return;
    setBusy(true);
    try {
      const created = await desktopClient.datamodelCreate({
        collectionId,
        draft: newDataModelDraft(name),
      });
      setDialogOpen(false);
      notifyDataModelListChanged(collectionId);
      pushDataModelToast({
        key: 'tree',
        tone: 'success',
        message: { kind: 'plain', key: 'datamodelCreated' },
      });
      onOpenDataModel(collectionId, { id: created.id, name: created.name });
    } catch (error: unknown) {
      const apiError = toApiError(error);
      pushDataModelToast({
        key: 'tree',
        tone: 'error',
        message: { kind: 'api', key: 'datamodelCreateFailed', error: apiError },
      });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="datamodel-tree-section" data-datamodel-collection={collectionId}>
      <div className="datamodel-tree-heading-row">
        <div className="datamodel-tree-heading">{t('datamodelTreeSection')}</div>
        <button
          type="button"
          className="icon-button tree-heading-button datamodel-tree-create"
          aria-label={t('datamodelNew')}
          title={t('datamodelNew')}
          disabled={!desktopReady || busy}
          onClick={() => setDialogOpen(true)}
        >
          <PlusIcon className="icon-sm" />
        </button>
      </div>
      {models.length === 0 ? (
        <div className="datamodel-tree-empty">{t('datamodelTreeEmpty')}</div>
      ) : (
        models.map((model) => (
          <button
            key={model.id}
            type="button"
            className="tree-label datamodel-tree-row"
            data-datamodel-id={model.id}
            title={model.name}
            onClick={() => onOpenDataModel(collectionId, { id: model.id, name: model.name })}
          >
            <span className="tree-name">{model.name}</span>
          </button>
        ))
      )}
      {dialogOpen ? (
        <DataModelCreateDialog
          t={t}
          busy={busy}
          onCancel={() => {
            if (!busy) setDialogOpen(false);
          }}
          onCreate={(name) => void createModel(name)}
        />
      ) : null}
    </div>
  );
}
