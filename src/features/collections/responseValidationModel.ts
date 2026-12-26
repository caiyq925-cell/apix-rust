import type { ResponseMapValidateResponse } from '../../contract/generated';

/** Parses the manual status code input as an HTTP status in 1..=599. */
export function parseValidationStatus(text: string): number | null {
  const trimmed = text.trim();
  if (!/^[0-9]+$/.test(trimmed)) return null;
  const value = Number(trimmed);
  if (!Number.isInteger(value) || value < 1 || value > 599) return null;
  return value;
}

/** Local failed result used when the status input cannot be sent to the command. */
export function invalidStatusResult(message: string): ResponseMapValidateResponse {
  return {
    passed: false,
    statusCode: 0,
    issues: [{ target: 'status', path: 'statusCode', message }],
  };
}
