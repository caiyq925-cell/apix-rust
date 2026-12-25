import type { ToastDraft } from '../../toast';

interface ResponseMapHost {
  pushToast: ((toast: ToastDraft) => void) | null;
}

const host: ResponseMapHost = {
  pushToast: null,
};

let toastRegistrations = 0;

export function registerResponseMapToast(pushToast: (toast: ToastDraft) => void): () => void {
  host.pushToast = pushToast;
  toastRegistrations += 1;
  return () => {
    toastRegistrations = Math.max(0, toastRegistrations - 1);
    if (toastRegistrations === 0 && host.pushToast === pushToast) host.pushToast = null;
  };
}

export function pushResponseMapToast(toast: ToastDraft): void {
  host.pushToast?.(toast);
}

export function resetResponseMapWorkspaceBusForTests(): void {
  host.pushToast = null;
  toastRegistrations = 0;
}
