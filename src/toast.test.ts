import { describe, expect, it } from 'vitest';
import {
  MAX_TOASTS,
  type ToastItem,
  type ToastKey,
  type ToastTone,
  dismissToast,
  dismissToasts,
  orderToasts,
  toastLifetime,
  upsertToast,
} from './toast';

function makeToast(
  key: ToastKey,
  tone: ToastTone,
  nonce: number,
  overrides: Partial<ToastItem> = {},
): ToastItem {
  return {
    key,
    tone,
    message: { kind: 'plain', key: 'saveSuccess' },
    nonce,
    autoDismissMs: toastLifetime(tone),
    ...overrides,
  };
}

describe('M0-004 toast lifecycle model', () => {
  it('keeps success/info/warning ephemeral and errors persistent', () => {
    expect(toastLifetime('success')).toBe(3200);
    expect(toastLifetime('info')).toBe(4500);
    expect(toastLifetime('warning')).toBe(5500);
    expect(toastLifetime('error')).toBeNull();
  });

  it('replaces a toast with the same key and resets its nonce', () => {
    const first = makeToast('save', 'error', 1);
    const history = makeToast('history', 'info', 2);
    const replacement = makeToast('save', 'success', 3);
    const result = upsertToast([first, history], replacement);
    expect(result.map((toast) => toast.key)).toEqual(['history', 'save']);
    expect(result).toHaveLength(2);
    expect(result.find((toast) => toast.key === 'save')?.nonce).toBe(3);
    expect(result.find((toast) => toast.key === 'save')?.tone).toBe('success');
  });

  it(`caps the stack at ${MAX_TOASTS} and evicts the oldest ephemeral toast first`, () => {
    const toasts = [
      makeToast('workspace', 'error', 1),
      makeToast('history', 'success', 2),
      makeToast('save', 'error', 3),
      makeToast('execute', 'error', 4),
    ];
    const next = upsertToast(toasts, makeToast('health', 'success', 5));
    expect(next).toHaveLength(MAX_TOASTS);
    expect(next.map((toast) => toast.key)).toEqual(['workspace', 'save', 'execute', 'health']);
    expect(next.find((toast) => toast.key === 'history')).toBeUndefined();
  });

  it('falls back to evicting the oldest persistent non-confirm toast', () => {
    const toasts = [
      makeToast('workspace', 'error', 1),
      makeToast('save', 'error', 2),
      makeToast('execute', 'error', 3),
      makeToast('history', 'error', 4),
    ];
    const next = upsertToast(toasts, makeToast('request', 'error', 5));
    expect(next).toHaveLength(MAX_TOASTS);
    expect(next.map((toast) => toast.key)).toEqual(['save', 'execute', 'history', 'request']);
  });

  it('never evicts the interactive confirm toast and keeps it pinned on top', () => {
    let toasts = [
      makeToast('workspace', 'error', 1),
      makeToast('save', 'error', 2),
      makeToast('execute', 'error', 3),
      makeToast('history', 'error', 4),
    ];
    const confirm = makeToast('confirm', 'warning', 5, {
      interactive: true,
      autoDismissMs: null,
      message: { kind: 'confirm' },
    });
    toasts = upsertToast(toasts, confirm);
    expect(toasts).toHaveLength(MAX_TOASTS);
    expect(toasts[0].key).toBe('confirm');
    expect(toasts.find((toast) => toast.key === 'workspace')).toBeUndefined();

    toasts = upsertToast(toasts, makeToast('request', 'error', 6));
    toasts = upsertToast(toasts, makeToast('health', 'error', 7));
    expect(toasts).toHaveLength(MAX_TOASTS);
    expect(toasts.filter((toast) => toast.key === 'confirm')).toHaveLength(1);
    expect(toasts[0].key).toBe('confirm');
    expect(orderToasts(toasts)[0].key).toBe('confirm');
  });

  it('protects and pins the tab close confirmation like the conflict confirm', () => {
    let toasts = [
      makeToast('workspace', 'error', 1),
      makeToast('save', 'error', 2),
      makeToast('execute', 'error', 3),
      makeToast('history', 'error', 4),
    ];
    const tabConfirm = makeToast('tab-confirm', 'warning', 5, {
      interactive: true,
      autoDismissMs: null,
      message: { kind: 'tabCloseConfirm', title: 'GET /a', dirty: true, running: false },
    });
    toasts = upsertToast(toasts, tabConfirm);
    expect(toasts).toHaveLength(MAX_TOASTS);
    expect(toasts[0].key).toBe('tab-confirm');
    expect(toasts.find((toast) => toast.key === 'workspace')).toBeUndefined();
    toasts = upsertToast(toasts, makeToast('request', 'error', 6));
    expect(toasts).toHaveLength(MAX_TOASTS);
    expect(toasts.filter((toast) => toast.key === 'tab-confirm')).toHaveLength(1);
    expect(orderToasts(toasts)[0].key).toBe('tab-confirm');
  });

  it('protects and pins the environment delete confirmation like the conflict confirm', () => {
    let toasts = [
      makeToast('workspace', 'error', 1),
      makeToast('save', 'error', 2),
      makeToast('execute', 'error', 3),
      makeToast('history', 'error', 4),
    ];
    const envConfirm = makeToast('env-confirm', 'warning', 5, {
      interactive: true,
      autoDismissMs: null,
      message: { kind: 'envDeleteConfirm', name: 'Default' },
    });
    toasts = upsertToast(toasts, envConfirm);
    expect(toasts).toHaveLength(MAX_TOASTS);
    expect(toasts[0].key).toBe('env-confirm');
    expect(toasts.find((toast) => toast.key === 'workspace')).toBeUndefined();

    toasts = upsertToast(toasts, makeToast('request', 'error', 6));
    toasts = upsertToast(toasts, makeToast('health', 'error', 7));
    expect(toasts).toHaveLength(MAX_TOASTS);
    expect(toasts.filter((toast) => toast.key === 'env-confirm')).toHaveLength(1);
    expect(toasts[0].key).toBe('env-confirm');
  });

  it('protects and pins the auth delete confirmation like the environment confirm', () => {
    let toasts = [
      makeToast('workspace', 'error', 1),
      makeToast('save', 'error', 2),
      makeToast('execute', 'error', 3),
      makeToast('history', 'error', 4),
    ];
    const authConfirm = makeToast('auth-confirm', 'warning', 5, {
      interactive: true,
      autoDismissMs: null,
      message: { kind: 'authDeleteConfirm', name: 'GitHub' },
    });
    toasts = upsertToast(toasts, authConfirm);
    expect(toasts).toHaveLength(MAX_TOASTS);
    expect(toasts[0].key).toBe('auth-confirm');
    expect(toasts.find((toast) => toast.key === 'workspace')).toBeUndefined();

    toasts = upsertToast(toasts, makeToast('request', 'error', 6));
    toasts = upsertToast(toasts, makeToast('health', 'error', 7));
    expect(toasts).toHaveLength(MAX_TOASTS);
    expect(toasts.filter((toast) => toast.key === 'auth-confirm')).toHaveLength(1);
    expect(toasts[0].key).toBe('auth-confirm');
    expect(orderToasts(toasts)[0].key).toBe('auth-confirm');
  });

  it('protects and pins the example confirmation like the other interactive confirms', () => {
    let toasts = [
      makeToast('workspace', 'error', 1),
      makeToast('save', 'error', 2),
      makeToast('execute', 'error', 3),
      makeToast('history', 'error', 4),
    ];
    const exampleConfirm = makeToast('example-confirm', 'warning', 5, {
      interactive: true,
      autoDismissMs: null,
      message: { kind: 'exampleDeleteConfirm', name: 'Login success' },
    });
    toasts = upsertToast(toasts, exampleConfirm);
    expect(toasts).toHaveLength(MAX_TOASTS);
    expect(toasts[0].key).toBe('example-confirm');
    expect(toasts.find((toast) => toast.key === 'workspace')).toBeUndefined();

    toasts = upsertToast(toasts, makeToast('request', 'error', 6));
    toasts = upsertToast(toasts, makeToast('health', 'error', 7));
    expect(toasts).toHaveLength(MAX_TOASTS);
    expect(toasts.filter((toast) => toast.key === 'example-confirm')).toHaveLength(1);
    expect(toasts[0].key).toBe('example-confirm');
    expect(orderToasts(toasts)[0].key).toBe('example-confirm');
  });

  it('removes single keys and key groups', () => {
    const toasts = [
      makeToast('save', 'error', 1),
      makeToast('field', 'error', 2),
      makeToast('confirm', 'warning', 3, { interactive: true, autoDismissMs: null }),
    ];
    expect(dismissToast(toasts, 'save').map((toast) => toast.key)).toEqual(['field', 'confirm']);
    expect(dismissToasts(toasts, ['save', 'field']).map((toast) => toast.key)).toEqual(['confirm']);
    expect(dismissToasts(toasts, ['history'])).toHaveLength(3);
  });
});
