import { createRef } from 'react';
import { describe, expect, it, vi } from 'vitest';
import type { ToastItem } from '../../toast';
import type { MessageKey } from '../../i18n';
import { fieldErrorText } from './fieldErrors';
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
    };
    const refs = {
      keepButtonRef: createRef<HTMLButtonElement>(),
      acceptButtonRef: createRef<HTMLButtonElement>(),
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

  it('maps known field errors and leaves unknown messages verbatim', () => {
    expect(fieldErrorText('Binary body must be valid base64', t)).toBe('t:binaryBodyInvalid');
    expect(fieldErrorText('unknown message', t)).toBe('unknown message');
  });
});
