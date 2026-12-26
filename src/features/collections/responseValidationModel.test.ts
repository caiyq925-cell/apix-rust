import { describe, expect, it } from 'vitest';
import { invalidStatusResult, parseValidationStatus } from './responseValidationModel';

describe('response validation model', () => {
  it('accepts only integer HTTP statuses in 1..=599', () => {
    expect(parseValidationStatus('200')).toBe(200);
    expect(parseValidationStatus(' 599 ')).toBe(599);
    expect(parseValidationStatus('1')).toBe(1);
    expect(parseValidationStatus('0')).toBeNull();
    expect(parseValidationStatus('600')).toBeNull();
    expect(parseValidationStatus('20a')).toBeNull();
    expect(parseValidationStatus('')).toBeNull();
  });

  it('builds a structured failure for an invalid status input', () => {
    expect(invalidStatusResult('bad status')).toEqual({
      passed: false,
      statusCode: 0,
      issues: [{ target: 'status', path: 'statusCode', message: 'bad status' }],
    });
  });
});
