import { createRef } from 'react';
import { describe, expect, it, vi } from 'vitest';
import type { ToastItem } from '../../toast';
import type { MessageKey } from '../../i18n';
import { fieldErrorText } from './fieldErrors';
import { toastMessageText } from './toastContent';
import { isInteractiveToastKey, resolveToastConfirmation } from './confirmation';

const t = (key: MessageKey) => `t:${key}`;

function toast(key: ToastItem['key'], message: ToastItem['message']): ToastItem {
  return {
    key,
    tone: 'warning',
    message,
    nonce: 1,
    autoDismissMs: null,
    interactive: true,
  };
}

describe('toast confirmation helpers', () => {
  it('maps the variables safe-confirm toast to its own labels, handlers and refs', () => {
    const keepRef = createRef<HTMLButtonElement>();
    const acceptRef = createRef<HTMLButtonElement>();
    const cancel = vi.fn();
    const accept = vi.fn();
    const keyDown = vi.fn();
    const callbacks = {
      onConfirmKeep: vi.fn(),
      onConfirmAccept: vi.fn(),
      onConfirmKeyDown: vi.fn(),
      onTabConfirmKeep: vi.fn(),
      onTabConfirmAccept: vi.fn(),
      onTabConfirmKeyDown: vi.fn(),
      onEnvConfirmCancel: vi.fn(),
      onEnvConfirmAccept: vi.fn(),
      onEnvConfirmKeyDown: vi.fn(),
      onAuthConfirmCancel: vi.fn(),
      onAuthConfirmAccept: vi.fn(),
      onAuthConfirmKeyDown: vi.fn(),
      onTreeConfirmCancel: vi.fn(),
      onTreeConfirmAccept: vi.fn(),
      onTreeConfirmKeyDown: vi.fn(),
      onExampleConfirmCancel: vi.fn(),
      onExampleConfirmAccept: vi.fn(),
      onExampleConfirmKeyDown: vi.fn(),
      onVariablesConfirmCancel: cancel,
      onVariablesConfirmAccept: accept,
      onVariablesConfirmKeyDown: keyDown,
      onNetworkConfirmCancel: vi.fn(),
      onNetworkConfirmAccept: vi.fn(),
      onNetworkConfirmKeyDown: vi.fn(),
      onImportConfirmCancel: vi.fn(),
      onImportConfirmAccept: vi.fn(),
      onImportConfirmKeyDown: vi.fn(),
    };
    const refs = {
      keepButtonRef: createRef<HTMLButtonElement>(),
      acceptButtonRef: createRef<HTMLButtonElement>(),
      tabCancelButtonRef: createRef<HTMLButtonElement>(),
      tabAcceptButtonRef: createRef<HTMLButtonElement>(),
      envCancelButtonRef: createRef<HTMLButtonElement>(),
      envAcceptButtonRef: createRef<HTMLButtonElement>(),
      authCancelButtonRef: createRef<HTMLButtonElement>(),
      authAcceptButtonRef: createRef<HTMLButtonElement>(),
      treeCancelButtonRef: createRef<HTMLButtonElement>(),
      treeAcceptButtonRef: createRef<HTMLButtonElement>(),
      exampleCancelButtonRef: createRef<HTMLButtonElement>(),
      exampleAcceptButtonRef: createRef<HTMLButtonElement>(),
      variablesCancelButtonRef: keepRef,
      variablesAcceptButtonRef: acceptRef,
      networkCancelButtonRef: createRef<HTMLButtonElement>(),
      networkAcceptButtonRef: createRef<HTMLButtonElement>(),
      importCancelButtonRef: createRef<HTMLButtonElement>(),
      importAcceptButtonRef: createRef<HTMLButtonElement>(),
    };
    const resolved = resolveToastConfirmation(
      toast('variables-confirm', { kind: 'variablesDiscardConfirm' }),
      t,
      callbacks,
      refs,
    );
    expect(resolved.interactive).toBe(true);
    expect(resolved.keepRef).toBe(keepRef);
    expect(resolved.acceptRef).toBe(acceptRef);
    expect(resolved.keepLabel).toBe('t:variablesKeepDraft');
    expect(resolved.acceptLabel).toBe('t:variablesDiscardDraft');
    expect(resolved.dialogLabel).toBe('t:variablesDraftDiscardPrompt');
    resolved.handleKeep();
    resolved.handleAccept();
    expect(cancel).toHaveBeenCalledTimes(1);
    expect(accept).toHaveBeenCalledTimes(1);
    expect(callbacks.onConfirmAccept).not.toHaveBeenCalled();
  });

  it('keeps non-interactive toast keys out of the confirm trap', () => {
    expect(isInteractiveToastKey('variables-confirm')).toBe(true);
    expect(isInteractiveToastKey('variables')).toBe(false);
    expect(isInteractiveToastKey('save')).toBe(false);
  });

  it('maps the tab close confirmation to its own labels and state-specific prompt', () => {
    const keepRef = createRef<HTMLButtonElement>();
    const acceptRef = createRef<HTMLButtonElement>();
    const keep = vi.fn();
    const accept = vi.fn();
    const keyDown = vi.fn();
    const callbacks = {
      onConfirmKeep: vi.fn(),
      onConfirmAccept: vi.fn(),
      onConfirmKeyDown: vi.fn(),
      onTabConfirmKeep: keep,
      onTabConfirmAccept: accept,
      onTabConfirmKeyDown: keyDown,
      onEnvConfirmCancel: vi.fn(),
      onEnvConfirmAccept: vi.fn(),
      onEnvConfirmKeyDown: vi.fn(),
      onAuthConfirmCancel: vi.fn(),
      onAuthConfirmAccept: vi.fn(),
      onAuthConfirmKeyDown: vi.fn(),
      onTreeConfirmCancel: vi.fn(),
      onTreeConfirmAccept: vi.fn(),
      onTreeConfirmKeyDown: vi.fn(),
      onExampleConfirmCancel: vi.fn(),
      onExampleConfirmAccept: vi.fn(),
      onExampleConfirmKeyDown: vi.fn(),
      onVariablesConfirmCancel: vi.fn(),
      onVariablesConfirmAccept: vi.fn(),
      onVariablesConfirmKeyDown: vi.fn(),
      onNetworkConfirmCancel: vi.fn(),
      onNetworkConfirmAccept: vi.fn(),
      onNetworkConfirmKeyDown: vi.fn(),
      onImportConfirmCancel: vi.fn(),
      onImportConfirmAccept: vi.fn(),
      onImportConfirmKeyDown: vi.fn(),
    };
    const refs = {
      keepButtonRef: createRef<HTMLButtonElement>(),
      acceptButtonRef: createRef<HTMLButtonElement>(),
      tabCancelButtonRef: keepRef,
      tabAcceptButtonRef: acceptRef,
      envCancelButtonRef: createRef<HTMLButtonElement>(),
      envAcceptButtonRef: createRef<HTMLButtonElement>(),
      authCancelButtonRef: createRef<HTMLButtonElement>(),
      authAcceptButtonRef: createRef<HTMLButtonElement>(),
      treeCancelButtonRef: createRef<HTMLButtonElement>(),
      treeAcceptButtonRef: createRef<HTMLButtonElement>(),
      exampleCancelButtonRef: createRef<HTMLButtonElement>(),
      exampleAcceptButtonRef: createRef<HTMLButtonElement>(),
      variablesCancelButtonRef: createRef<HTMLButtonElement>(),
      variablesAcceptButtonRef: createRef<HTMLButtonElement>(),
      networkCancelButtonRef: createRef<HTMLButtonElement>(),
      networkAcceptButtonRef: createRef<HTMLButtonElement>(),
      importCancelButtonRef: createRef<HTMLButtonElement>(),
      importAcceptButtonRef: createRef<HTMLButtonElement>(),
    };
    const dirty = resolveToastConfirmation(
      toast('tab-confirm', {
        kind: 'tabCloseConfirm',
        title: 'GET /a',
        dirty: true,
        running: false,
      }),
      t,
      callbacks,
      refs,
    );
    expect(isInteractiveToastKey('tab-confirm')).toBe(true);
    expect(dirty.keepRef).toBe(keepRef);
    expect(dirty.acceptRef).toBe(acceptRef);
    expect(dirty.keepLabel).toBe('t:tabCloseKeep');
    expect(dirty.acceptLabel).toBe('t:tabCloseConfirm');
    expect(dirty.dialogLabel).toBe('t:tabCloseDirtyPrompt');
    dirty.handleKeep();
    dirty.handleAccept();
    expect(keep).toHaveBeenCalledTimes(1);
    expect(accept).toHaveBeenCalledTimes(1);

    const running = resolveToastConfirmation(
      toast('tab-confirm', {
        kind: 'tabCloseConfirm',
        title: 'GET /b',
        dirty: true,
        running: true,
      }),
      t,
      callbacks,
      refs,
    );
    expect(running.dialogLabel).toBe('t:tabCloseDirtyRunningPrompt');

    const refresh = resolveToastConfirmation(
      toast('tab-confirm', { kind: 'tabRefreshConfirm', dirtyCount: 1, runningCount: 1 }),
      t,
      callbacks,
      refs,
    );
    expect(refresh.keepLabel).toBe('t:tabRefreshKeep');
    expect(refresh.acceptLabel).toBe('t:tabRefreshConfirm');
    expect(refresh.dialogLabel).toBe('t:tabRefreshDiscardPrompt');
  });

  it('attributes background tab errors to the tab title', () => {
    const text = toastMessageText(
      {
        kind: 'tabError',
        title: 'GET http://api.test/a',
        key: 'saveFailed',
        error: {
          code: 'STORAGE_ERROR',
          message: 'disk full',
          retryable: false,
          fieldErrors: [],
          details: null,
        },
      },
      t,
      (error) => error.message,
    );
    expect(text).toBe('GET http://api.test/a · t:saveFailed: disk full');
    const untitled = toastMessageText(
      {
        kind: 'tabError',
        title: 'POST /b',
        error: {
          code: 'IPC_ERROR',
          message: 'boom',
          retryable: false,
          fieldErrors: [],
          details: null,
        },
        showCode: true,
      },
      t,
      (error) => error.message,
    );
    expect(untitled).toBe('POST /b · boom (IPC_ERROR)');
  });

  it('maps known field errors and leaves unknown messages verbatim', () => {
    expect(fieldErrorText('Binary body must be valid base64', t)).toBe('t:binaryBodyInvalid');
    expect(fieldErrorText('unknown message', t)).toBe('unknown message');
  });
});
