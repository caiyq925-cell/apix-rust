import type { ApiError } from './contract/generated';
import type { MessageKey } from './i18n';

/** Stable keys from 06 §3.2; same key replaces the previous toast and resets its timer. */
export type ToastKey =
  | 'workspace'
  | 'save'
  | 'confirm'
  | 'tab-confirm'
  | 'field'
  | 'request'
  | 'execute'
  | 'history'
  | 'history-detail'
  | 'reload'
  | 'history-page'
  | 'history-binary'
  | 'history-truncated'
  | 'history-headers'
  | 'response-truncated'
  | 'response-binary'
  | 'response-cancelled'
  | 'response-format'
  | 'health'
  | 'environment'
  | 'env-confirm'
  | 'auth'
  | 'auth-confirm'
  | 'tree'
  | 'tree-confirm'
  | 'example'
  | 'example-confirm'
  | 'response-download'
  | 'variables'
  | 'variables-confirm'
  | 'network'
  | 'network-confirm'
  | 'import'
  | 'export'
  | 'import-confirm';

export type ToastTone = 'success' | 'error' | 'info' | 'warning';

/**
 * Structured toast message: rendered with the current language at render time so switching
 * language re-translates visible toasts (06 §3.4). Translated strings are never stored.
 */
export type ToastMessage =
  | { kind: 'plain'; key: MessageKey }
  | { kind: 'api'; key?: MessageKey; error: ApiError; showCode?: boolean }
  | { kind: 'fields'; error: ApiError }
  | { kind: 'historyPage'; returned: string; total: string }
  | { kind: 'confirm' }
  | { kind: 'envDeleteConfirm'; name: string; hasSecrets?: boolean }
  | { kind: 'authDeleteConfirm'; name: string }
  | { kind: 'treeDeleteConfirm'; name: string; unsaved: boolean }
  | { kind: 'exampleDeleteConfirm'; name: string }
  | { kind: 'exampleLoadConfirm'; name: string }
  | { kind: 'exampleResponseConfirm'; name: string }
  | { kind: 'exampleLoaded'; name: string }
  | { kind: 'variablesDiscardConfirm' }
  | { kind: 'networkDiscardConfirm' }
  | { kind: 'importDiscardConfirm' }
  | { kind: 'tabCloseConfirm'; title: string; dirty: boolean; running: boolean }
  | { kind: 'tabRefreshConfirm'; dirtyCount: number; runningCount: number }
  | { kind: 'tabError'; title: string; key?: MessageKey; error: ApiError; showCode?: boolean };

export interface ToastItem {
  key: ToastKey;
  tone: ToastTone;
  message: ToastMessage;
  /** Monotonic id; replacing a toast changes it so the auto-dismiss timer restarts. */
  nonce: number;
  /** Auto-dismiss delay in ms; null means persistent (errors and interactive confirm). */
  autoDismissMs: number | null;
  interactive?: boolean;
  action?: 'reload';
}

export type ToastDraft = Pick<ToastItem, 'key' | 'tone' | 'message' | 'interactive' | 'action'>;

export const MAX_TOASTS = 4;

export const TOAST_DURATION = {
  success: 3200,
  info: 4500,
  warning: 5500,
} as const;

export function toastLifetime(tone: ToastTone): number | null {
  if (tone === 'error') return null;
  return TOAST_DURATION[tone];
}

const INTERACTIVE_KEYS: readonly ToastKey[] = [
  'confirm',
  'tab-confirm',
  'env-confirm',
  'auth-confirm',
  'tree-confirm',
  'example-confirm',
  'variables-confirm',
  'network-confirm',
  'import-confirm',
];

function isInteractiveToast(toast: ToastItem): boolean {
  return toast.interactive === true || INTERACTIVE_KEYS.includes(toast.key);
}

export function orderToasts(list: ToastItem[]): ToastItem[] {
  const confirm = list.filter((toast) => INTERACTIVE_KEYS.includes(toast.key));
  const rest = list.filter((toast) => !INTERACTIVE_KEYS.includes(toast.key));
  return [...confirm, ...rest];
}

function oldestKey(list: ToastItem[], predicate: (toast: ToastItem) => boolean): ToastKey | null {
  let candidate: ToastItem | null = null;
  for (const toast of list) {
    if (!predicate(toast)) continue;
    if (candidate === null || toast.nonce < candidate.nonce) {
      candidate = toast;
    }
  }
  return candidate === null ? null : candidate.key;
}

/**
 * Adds or replaces a toast: same-key replacement, interactive confirm always kept and pinned
 * on top, max 4 items; overflow evicts the oldest non-persistent toast first, then the oldest
 * persistent non-confirm toast (06 §3.2).
 */
export function upsertToast(list: ToastItem[], next: ToastItem): ToastItem[] {
  let result = [...list.filter((toast) => toast.key !== next.key), next];
  while (result.length > MAX_TOASTS) {
    const ephemeral = oldestKey(
      result,
      (toast) => !isInteractiveToast(toast) && toast.autoDismissMs !== null,
    );
    const persistent = ephemeral ?? oldestKey(result, (toast) => !isInteractiveToast(toast));
    if (persistent === null) break;
    result = result.filter((toast) => toast.key !== persistent);
  }
  return orderToasts(result);
}

export function dismissToast(list: ToastItem[], key: ToastKey): ToastItem[] {
  return list.filter((toast) => toast.key !== key);
}

export function dismissToasts(list: ToastItem[], keys: ToastKey[]): ToastItem[] {
  return list.filter((toast) => !keys.includes(toast.key));
}
