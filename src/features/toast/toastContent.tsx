import type { ApiError } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { ErrorIcon, InfoIcon, SuccessIcon, WarningIcon } from '../../icons';
import type { ToastMessage, ToastTone } from '../../toast';

export function ToastIcon({ tone }: { tone: ToastTone }) {
  switch (tone) {
    case 'success':
      return <SuccessIcon className="icon-md" />;
    case 'error':
      return <ErrorIcon className="icon-md" />;
    case 'warning':
      return <WarningIcon className="icon-md" />;
    case 'info':
      return <InfoIcon className="icon-md" />;
  }
}

export function toastMessageText(
  message: ToastMessage,
  t: (key: MessageKey) => string,
  errorText: (error: ApiError) => string,
): string {
  switch (message.kind) {
    case 'plain':
      return t(message.key);
    case 'api': {
      const prefix = message.key === undefined ? '' : `${t(message.key)}: `;
      const code = message.showCode === true ? ` (${message.error.code})` : '';
      return `${prefix}${errorText(message.error)}${code}`;
    }
    case 'tabError': {
      const prefix = message.key === undefined ? '' : `${t(message.key)}: `;
      const code = message.showCode === true ? ` (${message.error.code})` : '';
      return `${message.title} · ${prefix}${errorText(message.error)}${code}`;
    }
    case 'historyPage':
      return `${t('historyPagePrefix')} ${message.returned}/${message.total} ${t('bytes')}`;
    case 'exampleLoaded':
      return `${t('exampleLoaded')}: ${message.name}`;
    case 'fields':
    case 'confirm':
    case 'envDeleteConfirm':
    case 'authDeleteConfirm':
    case 'treeDeleteConfirm':
    case 'exampleDeleteConfirm':
    case 'exampleLoadConfirm':
    case 'exampleResponseConfirm':
    case 'variablesDiscardConfirm':
    case 'networkDiscardConfirm':
    case 'importDiscardConfirm':
    case 'tabCloseConfirm':
    case 'tabRefreshConfirm':
      return '';
  }
}
