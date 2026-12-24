import { useCallback } from 'react';
import type { CollectionSummary } from '../../contract/generated';
import {
  deriveActiveCollectionAfterCollectionDelete,
  deriveActiveCollectionAfterRequestDelete,
  deriveActiveCollectionId,
  findRequestCollectionId,
  NEW_COLLECTION_SELECTION_ID,
} from './collectionScope';
import type { VariablesConfirmation } from './useVariablesConfirmation';

interface Options {
  panelOpen: boolean;
  collectionDirty: boolean;
  globalsDirty: boolean;
  activeCollectionId: string | null;
  collections: CollectionSummary[];
  activeRequestId: string | null;
  pendingPlacementCollectionId: string | null;
  selectedCollectionId: string | null;
  promptConfirm: VariablesConfirmation['promptConfirm'];
}

/** Shared Collection-draft guards for every entry that can change the active collection. */
export function useVariableGuards({
  panelOpen,
  collectionDirty,
  globalsDirty,
  activeCollectionId,
  collections,
  activeRequestId,
  pendingPlacementCollectionId,
  selectedCollectionId,
  promptConfirm,
}: Options) {
  const guardCollectionChange = useCallback(
    (
      targetCollectionId: string | null,
      trigger: HTMLElement | null,
      proceed: () => void | Promise<void>,
    ): Promise<void> => {
      if (
        panelOpen &&
        collectionDirty &&
        targetCollectionId !== null &&
        targetCollectionId !== activeCollectionId
      ) {
        promptConfirm({ kind: 'discard-and-run', proceed }, trigger);
        return Promise.resolve();
      }
      return Promise.resolve(proceed());
    },
    [activeCollectionId, collectionDirty, panelOpen, promptConfirm],
  );

  const guardSelectedCollectionChange = useCallback(
    (
      selectedCollectionId: string | null,
      trigger: HTMLElement | null,
      proceed: () => void | Promise<void>,
    ): Promise<void> => {
      const targetCollectionId = deriveActiveCollectionId(
        collections,
        activeRequestId,
        pendingPlacementCollectionId,
        selectedCollectionId,
      );
      return guardCollectionChange(targetCollectionId, trigger, proceed);
    },
    [activeRequestId, collections, guardCollectionChange, pendingPlacementCollectionId],
  );

  const guardNewCollectionChange = useCallback(
    (trigger: HTMLElement | null, proceed: () => void | Promise<void>): Promise<void> => {
      const targetCollectionId = deriveActiveCollectionId(
        collections,
        activeRequestId,
        pendingPlacementCollectionId,
        NEW_COLLECTION_SELECTION_ID,
        true,
      );
      return guardCollectionChange(targetCollectionId, trigger, proceed);
    },
    [activeRequestId, collections, guardCollectionChange, pendingPlacementCollectionId],
  );

  const guardCollectionDelete = useCallback(
    (
      deletedCollectionId: string,
      trigger: HTMLElement | null,
      proceed: () => void | Promise<void>,
    ): Promise<void> => {
      const targetCollectionId = deriveActiveCollectionAfterCollectionDelete(
        collections,
        deletedCollectionId,
        activeRequestId,
        pendingPlacementCollectionId,
        selectedCollectionId,
      );
      return guardCollectionChange(targetCollectionId, trigger, proceed);
    },
    [
      activeRequestId,
      collections,
      guardCollectionChange,
      pendingPlacementCollectionId,
      selectedCollectionId,
    ],
  );

  const guardActiveRequestDelete = useCallback(
    (
      deletedRequestId: string,
      fallbackRequestId: string | null,
      trigger: HTMLElement | null,
      proceed: () => void | Promise<void>,
    ): Promise<void> => {
      const targetCollectionId = deriveActiveCollectionAfterRequestDelete(
        collections,
        deletedRequestId,
        fallbackRequestId,
        activeRequestId,
        pendingPlacementCollectionId,
        selectedCollectionId,
      );
      return guardCollectionChange(targetCollectionId, trigger, proceed);
    },
    [
      activeRequestId,
      collections,
      guardCollectionChange,
      pendingPlacementCollectionId,
      selectedCollectionId,
    ],
  );

  const guardRequestById = useCallback(
    (
      requestId: string,
      trigger: HTMLElement | null,
      proceed: () => void | Promise<void>,
    ): Promise<void> =>
      guardCollectionChange(findRequestCollectionId(collections, requestId), trigger, proceed),
    [collections, guardCollectionChange],
  );

  const guardWorkspaceRefresh = useCallback(
    (trigger: HTMLElement | null, proceed: () => void | Promise<void>): Promise<void> => {
      if (panelOpen && (globalsDirty || collectionDirty)) {
        promptConfirm({ kind: 'discard-and-run', proceed }, trigger);
        return Promise.resolve();
      }
      return Promise.resolve(proceed());
    },
    [collectionDirty, globalsDirty, panelOpen, promptConfirm],
  );

  return {
    guardCollectionChange,
    guardSelectedCollectionChange,
    guardNewCollectionChange,
    guardCollectionDelete,
    guardActiveRequestDelete,
    guardRequestById,
    guardWorkspaceRefresh,
  };
}
