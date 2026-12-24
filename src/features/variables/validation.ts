import type { ApiError, KeyValue } from '../../contract/generated';
import { firstInvalidPlainVariableIndex, INVALID_VARIABLE_KEY_MESSAGE } from './model';

/** Converts the first invalid enabled plain variable row into the shared INVALID_INPUT shape. */
export function plainVariablesValidationError(rows: KeyValue[]): ApiError | null {
  const index = firstInvalidPlainVariableIndex(rows);
  if (index < 0) return null;
  return {
    code: 'INVALID_INPUT',
    message: 'Variable validation failed',
    retryable: false,
    fieldErrors: [{ field: `variables[${index}].key`, message: INVALID_VARIABLE_KEY_MESSAGE }],
    details: null,
  };
}
