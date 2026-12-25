import { type RefObject, useEffect } from 'react';
import type { WorkspaceOpenResponse } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import type { ToastDraft } from '../../toast';
import { DataModelTreeSection } from './DataModelTreeSection';
import { EndpointTreeSection } from './EndpointTreeSection';
import type { EndpointTabRef } from './endpointTreeModel';
import { registerDataModelToast } from './datamodelWorkspaceBus';
import { registerResponseMapToast } from './responseMapWorkspaceBus';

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
  onOpenDataModel: (collectionId: string, datamodel: { id: string; name: string }) => void;
  onWorkspaceChange: (view: WorkspaceOpenResponse) => void;
  onEndpointDeleted: (collectionId: string, endpointId: string) => void;
  pushToast: (toast: ToastDraft) => void;
}

/** Endpoint tree plus DataModel list and create entry for one collection. */
export function CollectionAssetSections(props: Props) {
  useEffect(() => registerDataModelToast(props.pushToast), [props.pushToast]);
  useEffect(() => registerResponseMapToast(props.pushToast), [props.pushToast]);
  return (
    <>
      <EndpointTreeSection
        collectionId={props.collectionId}
        workspace={props.workspace}
        collapsed={props.collapsed}
        focusedKey={props.focusedKey}
        firstVisibleKey={props.firstVisibleKey}
        activeEndpointTab={props.activeEndpointTab}
        desktopReady={props.desktopReady}
        t={props.t}
        onToggle={props.onToggle}
        onFocusKey={props.onFocusKey}
        itemRefs={props.itemRefs}
        onOpenEndpoint={props.onOpenEndpoint}
        onWorkspaceChange={props.onWorkspaceChange}
        onEndpointDeleted={props.onEndpointDeleted}
        pushToast={props.pushToast}
      />
      <DataModelTreeSection
        collectionId={props.collectionId}
        workspace={props.workspace}
        desktopReady={props.desktopReady}
        t={props.t}
        onOpenDataModel={props.onOpenDataModel}
      />
    </>
  );
}
