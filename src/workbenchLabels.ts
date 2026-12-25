import type { HistoryItem } from './contract/generated';
import type { MessageKey } from './i18n';
import type { ExecutionState } from './workbench';

type Translate = (key: MessageKey) => string;

export function historyStatusLabel(
  t: Translate,
  status: HistoryItem['status'],
  errorCode: HistoryItem['errorCode'] = null,
): string {
  if (errorCode === 'TLS_ERROR') {
    return t('tlsFailedShort');
  }
  switch (status) {
    case 'success':
      return t('historyStatusSuccess');
    case 'httpError':
      return t('historyStatusHttpError');
    case 'transportFailed':
      return t('historyStatusTransportFailed');
    case 'cancelled':
      return t('historyStatusCancelled');
  }
}

export function phaseLabel(t: Translate, phase: ExecutionState['phase']): string {
  switch (phase) {
    case 'starting':
    case 'running':
      return t('statusRunning');
    case 'cancelling':
      return t('statusCancelling');
    case 'completed':
      return t('statusCompleted');
    case 'failed':
      return t('statusFailed');
    case 'cancelled':
      return t('statusCancelled');
  }
}
