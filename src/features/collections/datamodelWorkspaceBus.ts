import type { ToastDraft } from '../../toast';

type ListListener = (collectionId: string) => void;

interface DataModelHost {
  pushToast: ((toast: ToastDraft) => void) | null;
  closeDataModel: ((collectionId: string, datamodelId: string) => void) | null;
  renameDataModelTab: ((datamodelId: string, name: string, dirty: boolean) => void) | null;
}

const host: DataModelHost = {
  pushToast: null,
  closeDataModel: null,
  renameDataModelTab: null,
};

const listListeners = new Set<ListListener>();
let toastRegistrations = 0;

export function registerDataModelToast(pushToast: (toast: ToastDraft) => void): () => void {
  host.pushToast = pushToast;
  toastRegistrations += 1;
  return () => {
    toastRegistrations = Math.max(0, toastRegistrations - 1);
    if (toastRegistrations === 0 && host.pushToast === pushToast) host.pushToast = null;
  };
}

export function registerDataModelTabs(handlers: {
  closeDataModel: (collectionId: string, datamodelId: string) => void;
  renameDataModelTab: (datamodelId: string, name: string, dirty: boolean) => void;
}): () => void {
  host.closeDataModel = handlers.closeDataModel;
  host.renameDataModelTab = handlers.renameDataModelTab;
  return () => {
    if (host.closeDataModel === handlers.closeDataModel) host.closeDataModel = null;
    if (host.renameDataModelTab === handlers.renameDataModelTab) host.renameDataModelTab = null;
  };
}

export function pushDataModelToast(toast: ToastDraft): void {
  host.pushToast?.(toast);
}

export function closeDeletedDataModel(collectionId: string, datamodelId: string): void {
  host.closeDataModel?.(collectionId, datamodelId);
}

export function syncDataModelTab(datamodelId: string, name: string, dirty: boolean): void {
  host.renameDataModelTab?.(datamodelId, name, dirty);
}

export function notifyDataModelListChanged(collectionId: string): void {
  for (const listener of listListeners) listener(collectionId);
}

export function subscribeDataModelList(listener: ListListener): () => void {
  listListeners.add(listener);
  return () => {
    listListeners.delete(listener);
  };
}

export function resetDataModelWorkspaceBusForTests(): void {
  host.pushToast = null;
  host.closeDataModel = null;
  host.renameDataModelTab = null;
  toastRegistrations = 0;
  listListeners.clear();
}
