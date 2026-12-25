import type { TabsController } from '../tabs';
import { useDataModelTabs } from './useDataModelTabs';
import { useEndpointTabs } from './useEndpointTabs';

/** Endpoint and DataModel tab mapping for the workbench asset panels. */
export function useAssetTabs(tabs: TabsController) {
  const endpointTabs = useEndpointTabs(tabs);
  const datamodelTabs = useDataModelTabs(tabs);
  return {
    ...endpointTabs,
    ...datamodelTabs,
    readOnlyAssetTab:
      endpointTabs.activeEndpointTab !== null || datamodelTabs.activeDataModelTab !== null,
  };
}
