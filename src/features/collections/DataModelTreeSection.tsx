import { useEffect, useState } from 'react';
import { desktopClient } from '../../contract/client';
import type { DataModelSummary, WorkspaceOpenResponse } from '../../contract/generated';
import type { MessageKey } from '../../i18n';

interface Props {
  collectionId: string;
  workspace: WorkspaceOpenResponse | null;
  t: (key: MessageKey) => string;
  onOpenDataModel: (collectionId: string, datamodel: { id: string; name: string }) => void;
}

/** Read-only DataModel list for one v2 collection. */
export function DataModelTreeSection({ collectionId, workspace, t, onOpenDataModel }: Props) {
  const [models, setModels] = useState<DataModelSummary[]>([]);
  const isV2 = workspace?.endpointTrees !== undefined;

  useEffect(() => {
    if (!isV2) {
      setModels([]);
      return;
    }
    let cancelled = false;
    void desktopClient
      .datamodelList({ collectionId })
      .then((response) => {
        if (!cancelled) setModels(response.datamodels);
      })
      .catch(() => {
        if (!cancelled) setModels([]);
      });
    return () => {
      cancelled = true;
    };
  }, [collectionId, isV2]);

  if (!isV2) return null;

  return (
    <div className="datamodel-tree-section" data-datamodel-collection={collectionId}>
      <div className="datamodel-tree-heading">{t('datamodelTreeSection')}</div>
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
    </div>
  );
}
