import type { MessageKey } from '../../i18n';
import type { AuthController } from '../auth/useAuthController';
import { DataModelPlaceholder } from './DataModelPlaceholder';
import { EndpointTabPanel } from './EndpointTabPanel';
import type { DataModelTabRef } from './useDataModelTabs';
import type { EndpointTabRef } from './endpointTreeModel';
import type { EndpointEditorSessionsController } from './useEndpointEditorSessions';

interface Props {
  tabId: string;
  endpointTab: EndpointTabRef | null;
  datamodelTab: DataModelTabRef | null;
  controller: EndpointEditorSessionsController;
  desktopReady: boolean;
  auth: AuthController;
  t: (key: MessageKey) => string;
}

/** Endpoint editor/placeholder or read-only DataModel detail for the active asset tab. */
export function AssetReadOnlyStage({
  tabId,
  endpointTab,
  datamodelTab,
  controller,
  desktopReady,
  auth,
  t,
}: Props) {
  if (endpointTab !== null) {
    return (
      <EndpointTabPanel
        tabId={tabId}
        endpointTab={endpointTab}
        controller={controller}
        desktopReady={desktopReady}
        auth={auth}
        t={t}
      />
    );
  }
  if (datamodelTab !== null) {
    return <DataModelPlaceholder datamodelId={datamodelTab.datamodelId} t={t} />;
  }
  return null;
}
