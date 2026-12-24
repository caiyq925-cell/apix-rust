import type {
  CollectionNode,
  CollectionSummary,
  KeyValue,
  PlainVariableScope,
} from '../../contract/generated';

export interface CollectionVariablesState {
  collectionId: string | null;
  variables: KeyValue[];
  savedVariables: KeyValue[];
  revision: string | null;
  dirty: boolean;
  loading: boolean;
  saving: boolean;
  conflict: boolean;
}

export const EMPTY_COLLECTION_VARIABLES_STATE: CollectionVariablesState = {
  collectionId: null,
  variables: [],
  savedVariables: [],
  revision: null,
  dirty: false,
  loading: false,
  saving: false,
  conflict: false,
};

export function cloneVariableRows(rows: KeyValue[]): KeyValue[] {
  return rows.map((row) => ({ ...row }));
}

export function collectionLoadingState(collectionId: string): CollectionVariablesState {
  return {
    collectionId,
    variables: [],
    savedVariables: [],
    revision: null,
    dirty: false,
    loading: true,
    saving: false,
    conflict: false,
  };
}

export function collectionLoadedState(
  collectionId: string,
  scope: PlainVariableScope,
): CollectionVariablesState {
  const rows = cloneVariableRows(scope.variables);
  return {
    collectionId,
    variables: cloneVariableRows(rows),
    savedVariables: rows,
    revision: scope.revision,
    dirty: false,
    loading: false,
    saving: false,
    conflict: false,
  };
}

/** Target id is retained with zero rows so a failed load never shows another collection's data. */
export function collectionFailedState(collectionId: string): CollectionVariablesState {
  return {
    collectionId,
    variables: [],
    savedVariables: [],
    revision: null,
    dirty: false,
    loading: false,
    saving: false,
    conflict: false,
  };
}

export function discardedCollectionState(
  state: CollectionVariablesState,
): CollectionVariablesState {
  return {
    ...state,
    variables: cloneVariableRows(state.savedVariables),
    dirty: false,
    conflict: false,
  };
}

export function collectionSaveApplied(
  state: CollectionVariablesState,
  targetCollectionId: string,
  expectedSaveSeq: number,
  currentSaveSeq: number,
  currentCollectionId: string | null,
  savedRows: KeyValue[],
  revision: string | null,
  contentVersion: number,
  currentContentVersion: number,
): CollectionVariablesState | null {
  if (
    state.collectionId !== targetCollectionId ||
    state.collectionId !== currentCollectionId ||
    expectedSaveSeq !== currentSaveSeq
  ) {
    return null;
  }
  const saved = cloneVariableRows(savedRows);
  const sameContent = contentVersion === currentContentVersion;
  return {
    ...state,
    variables: sameContent ? cloneVariableRows(saved) : state.variables,
    savedVariables: saved,
    revision,
    dirty: !sameContent,
    saving: false,
    conflict: false,
  };
}

export function collectionSaveFailed(
  state: CollectionVariablesState,
  targetCollectionId: string,
  expectedSaveSeq: number,
  currentSaveSeq: number,
  currentCollectionId: string | null,
  conflict: boolean,
): CollectionVariablesState | null {
  if (
    state.collectionId !== targetCollectionId ||
    state.collectionId !== currentCollectionId ||
    expectedSaveSeq !== currentSaveSeq
  ) {
    return null;
  }
  return { ...state, saving: false, conflict };
}

function nodesContainRequest(nodes: CollectionNode[], requestId: string): boolean {
  for (const node of nodes) {
    if (node.kind === 'request' && node.requestId === requestId) return true;
    if (node.kind === 'folder' && nodesContainRequest(node.children, requestId)) return true;
  }
  return false;
}

/** Resolves the owning collection for an existing request in the workspace tree. */
export function findRequestCollectionId(
  collections: CollectionSummary[],
  requestId: string,
): string | null {
  for (const collection of collections) {
    if (nodesContainRequest(collection.nodes, requestId)) return collection.id;
  }
  return null;
}

/** Sentinel selection id used to compare the not-yet-created collection against the current one. */
export const NEW_COLLECTION_SELECTION_ID = '__new_collection__';

/** Frozen active collection precedence: active request -> new-draft placement -> tree context -> first collection. */
export function deriveActiveCollectionId(
  collections: CollectionSummary[],
  activeRequestId: string | null,
  pendingPlacementCollectionId: string | null,
  selectedCollectionId: string | null,
  selectedCollectionIsNew = false,
): string | null {
  if (activeRequestId !== null) {
    const owner = findRequestCollectionId(collections, activeRequestId);
    if (owner !== null) return owner;
  }
  if (
    pendingPlacementCollectionId !== null &&
    collections.some((collection) => collection.id === pendingPlacementCollectionId)
  ) {
    return pendingPlacementCollectionId;
  }
  if (selectedCollectionId !== null) {
    if (selectedCollectionIsNew) return selectedCollectionId;
    if (collections.some((collection) => collection.id === selectedCollectionId)) {
      return selectedCollectionId;
    }
  }
  return collections[0]?.id ?? null;
}

/** Active collection after deleting a collection: its placement/selection no longer resolve. */
export function deriveActiveCollectionAfterCollectionDelete(
  collections: CollectionSummary[],
  deletedCollectionId: string,
  activeRequestId: string | null,
  pendingPlacementCollectionId: string | null,
  selectedCollectionId: string | null,
): string | null {
  const remaining = collections.filter((collection) => collection.id !== deletedCollectionId);
  const nextPending =
    pendingPlacementCollectionId === deletedCollectionId ? null : pendingPlacementCollectionId;
  const nextSelected = selectedCollectionId === deletedCollectionId ? null : selectedCollectionId;
  return deriveActiveCollectionId(remaining, activeRequestId, nextPending, nextSelected);
}

/** Active collection after deleting a request: the fallback request (if any) is loaded next. */
export function deriveActiveCollectionAfterRequestDelete(
  collections: CollectionSummary[],
  deletedRequestId: string,
  fallbackRequestId: string | null,
  activeRequestId: string | null,
  pendingPlacementCollectionId: string | null,
  selectedCollectionId: string | null,
): string | null {
  if (activeRequestId !== deletedRequestId) {
    return deriveActiveCollectionId(
      collections,
      activeRequestId,
      pendingPlacementCollectionId,
      selectedCollectionId,
    );
  }
  if (fallbackRequestId !== null) {
    const owner = findRequestCollectionId(collections, fallbackRequestId);
    if (owner !== null) return owner;
  }
  const deletedOwner = findRequestCollectionId(collections, deletedRequestId);
  if (deletedOwner !== null) return deletedOwner;
  return deriveActiveCollectionId(
    collections,
    null,
    pendingPlacementCollectionId,
    selectedCollectionId,
  );
}
