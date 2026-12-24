import { useCallback } from 'react';
import { applyDraftEdit } from './tabModel';
import type { FileWriteOrigin, TabState } from './types';

interface Options {
  getActive: () => TabState;
  updateTab: (tabId: string, updater: (tab: TabState) => TabState) => void;
}

/** Routes async file reads back to the originating tab and context generation only. */
export function useTabFileOrigin({ getActive, updateTab }: Options) {
  const captureFileOrigin = useCallback(
    (multipartIndex?: number): FileWriteOrigin | null => {
      const tab = getActive();
      const multipartRow =
        multipartIndex === undefined ? null : (tab.draft.multipartFields[multipartIndex] ?? null);
      if (multipartIndex !== undefined && multipartRow === null) return null;
      return {
        tabId: tab.id,
        contextEpoch: tab.contextEpoch,
        bodyKind: tab.draft.bodyKind,
        multipartRow,
      };
    },
    [getActive],
  );

  const applyBinaryFile = useCallback(
    (origin: FileWriteOrigin, value: string, fileName: string): boolean => {
      let applied = false;
      updateTab(origin.tabId, (current) => {
        if (current.contextEpoch !== origin.contextEpoch) return current;
        if (current.draft.bodyKind !== origin.bodyKind) return current;
        applied = true;
        return applyDraftEdit(current, (draft) => ({
          ...draft,
          body: value,
          bodyFileName: fileName,
        }));
      });
      return applied;
    },
    [updateTab],
  );

  const applyMultipartFile = useCallback(
    (
      origin: FileWriteOrigin,
      index: number,
      patch: { value: string; fileName: string; contentType: string | null },
    ): boolean => {
      if (origin.multipartRow === null) return false;
      let applied = false;
      updateTab(origin.tabId, (current) => {
        if (current.contextEpoch !== origin.contextEpoch) return current;
        if (current.draft.bodyKind !== origin.bodyKind) return current;
        if (current.draft.multipartFields[index] !== origin.multipartRow) return current;
        applied = true;
        return applyDraftEdit(current, (draft) => ({
          ...draft,
          multipartFields: draft.multipartFields.map((field, rowIndex) =>
            rowIndex === index ? { ...field, ...patch } : field,
          ),
        }));
      });
      return applied;
    },
    [updateTab],
  );

  return { captureFileOrigin, applyBinaryFile, applyMultipartFile };
}
