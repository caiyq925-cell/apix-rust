import type { ApiError } from '../../contract/generated';
import type { MessageKey } from '../../i18n';

/** Shared ApiError -> localized text mapping used by App and feature panels. */
export function apiErrorText(error: ApiError, t: (key: MessageKey) => string): string {
  switch (error.code) {
    case 'TIMEOUT':
      return t('timeoutFailed');
    case 'CONNECT_FAILED':
    case 'TRANSPORT_ERROR':
      return t('networkFailed');
    case 'TLS_ERROR':
      return t('tlsFailed');
    case 'WORKSPACE_LOCKED':
      return t('workspaceLocked');
    case 'SAVE_CONFLICT':
      return t('saveConflict');
    case 'INVALID_INPUT':
      return t('validationFailed');
    case 'CANCELLED':
      return t('cancelledNote');
    case 'ENVIRONMENT_NOT_FOUND':
      return t('environmentNotFound');
    case 'VARIABLE_UNRESOLVED':
      return error.message.length > 0 ? error.message : t('variableUnresolved');
    case 'AUTH_NOT_FOUND':
      return t('authNotFound');
    case 'KEYCHAIN_UNAVAILABLE':
      return t('keychainUnavailable');
    case 'SECRET_NOT_FOUND':
      return t('secretNotFound');
    case 'AUTH_REFRESH_FAILED':
      return t('authRefreshFailed');
    case 'COLLECTION_NOT_FOUND':
      return t('collectionNotFound');
    case 'FOLDER_NOT_FOUND':
      return t('folderNotFound');
    case 'REQUEST_NOT_FOUND':
      return t('requestNotFound');
    case 'EXAMPLE_NOT_FOUND':
      return t('exampleNotFound');
    case 'IMPORT_INVALID':
      return t('importInvalidError');
    case 'IMPORT_UNSUPPORTED':
      return t('importUnsupportedError');
    case 'IMPORT_TOO_LARGE':
      return t('importTooLargeError');
    case 'IMPORT_PLAN_NOT_FOUND':
      return t('importPlanNotFoundError');
    case 'IMPORT_PLAN_EXPIRED':
      return t('importPlanExpiredError');
    case 'IMPORT_CONFLICT':
      return t('importConflictError');
    case 'EXPORT_INVALID':
      return t('exportInvalidError');
    default:
      return error.message;
  }
}
