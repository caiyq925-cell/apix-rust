import type { RequestLoadSource } from '../../appModel';
import type { ToastDraft, ToastKey } from '../../toast';
import { toApiError } from '../../workbench';

/** Keys cleared when a conflicted tab reloads the latest definition from disk. */
export const TAB_RELOAD_DISMISS_KEYS: ToastKey[] = [
  'save',
  'field',
  'request',
  'execute',
  'response-cancelled',
  'response-truncated',
  'response-binary',
  'response-format',
  'reload',
  'history-detail',
  'history-page',
  'history-binary',
  'history-truncated',
  'history-headers',
  'example-confirm',
];

export function reportTabLoadError(
  error: unknown,
  source: RequestLoadSource,
  pushToast: (toast: ToastDraft) => void,
): void {
  const apiError = toApiError(error);
  if (apiError.fieldErrors.length > 0) {
    pushToast({ key: 'field', tone: 'error', message: { kind: 'fields', error: apiError } });
    return;
  }
  pushToast({
    key: 'reload',
    tone: 'error',
    message: {
      kind: 'api',
      key: source === 'reload' ? 'reloadFailed' : 'loadFailed',
      error: apiError,
    },
  });
}

export function reportTabReloadSuccess(
  dismissToastKeys: (keys: ToastKey[]) => void,
  pushToast: (toast: ToastDraft) => void,
): void {
  dismissToastKeys(TAB_RELOAD_DISMISS_KEYS);
  pushToast({
    key: 'reload',
    tone: 'success',
    message: { kind: 'plain', key: 'reloadedLatest' },
  });
}
