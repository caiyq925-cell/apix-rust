import type { KeyValue } from '../../contract/generated';

export interface PlainVariablesView {
  variables: KeyValue[];
  revision: string | null;
  dirty: boolean;
  loading: boolean;
  saving: boolean;
  conflict: boolean;
}

export interface CollectionVariablesView extends PlainVariablesView {
  collectionId: string | null;
  collectionName: string | null;
}
