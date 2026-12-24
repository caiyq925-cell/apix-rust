import { useCallback, useEffect, useRef, useState } from 'react';
import type { ApiError } from '../../contract/generated';
import { variableFieldTarget, type VariableEditorTab } from './model';

interface UnresolvedFocusRequest {
  field: string;
  nonce: number;
}

interface HighlightedElement {
  element: HTMLElement;
  timer: number;
  previousTabIndex: string | null;
  hadTabIndex: boolean;
}

interface Options {
  editorTab: VariableEditorTab;
  setEditorTab: (tab: VariableEditorTab) => void;
}

/** Focuses the first unresolved variable field, switching editor tab and highlighting it briefly. */
export function useUnresolvedFocus({ editorTab, setEditorTab }: Options) {
  const [request, setRequest] = useState<UnresolvedFocusRequest | null>(null);
  const seqRef = useRef(0);
  const highlightRef = useRef<HighlightedElement | null>(null);

  const focusUnresolvedVariableField = useCallback(
    (apiError: ApiError) => {
      if (apiError.code !== 'VARIABLE_UNRESOLVED' || apiError.fieldErrors.length === 0) return;
      const field = apiError.fieldErrors[0].field;
      const target = variableFieldTarget(field);
      if (target === null) return;
      if (target.tab !== null) setEditorTab(target.tab);
      seqRef.current += 1;
      setRequest({ field, nonce: seqRef.current });
    },
    [setEditorTab],
  );

  useEffect(() => {
    if (request === null) return;
    const target = variableFieldTarget(request.field);
    if (target === null) return;
    if (target.tab !== null && editorTab !== target.tab) return;
    const previous = highlightRef.current;
    if (previous !== null) {
      window.clearTimeout(previous.timer);
      previous.element.classList.remove('variable-unresolved-target');
      previous.element.removeAttribute('data-variable-unresolved');
      if (previous.hadTabIndex) {
        previous.element.setAttribute('tabindex', previous.previousTabIndex ?? '-1');
      } else {
        previous.element.removeAttribute('tabindex');
      }
      highlightRef.current = null;
    }
    const apply = (): boolean => {
      const element = document.querySelector<HTMLElement>(target.selector);
      if (element === null) return false;
      const hadTabIndex = element.hasAttribute('tabindex');
      const previousTabIndex = element.getAttribute('tabindex');
      if (!hadTabIndex) element.setAttribute('tabindex', '-1');
      element.focus();
      element.classList.add('variable-unresolved-target');
      element.setAttribute('data-variable-unresolved', 'true');
      const timer = window.setTimeout(() => {
        element.classList.remove('variable-unresolved-target');
        element.removeAttribute('data-variable-unresolved');
        if (hadTabIndex) {
          element.setAttribute('tabindex', previousTabIndex ?? '-1');
        } else {
          element.removeAttribute('tabindex');
        }
        if (highlightRef.current?.element === element) highlightRef.current = null;
      }, 2600);
      highlightRef.current = { element, timer, previousTabIndex, hadTabIndex };
      return true;
    };
    if (apply()) return undefined;
    const retry = window.setTimeout(() => apply(), 0);
    return () => window.clearTimeout(retry);
  }, [editorTab, request]);

  return focusUnresolvedVariableField;
}
