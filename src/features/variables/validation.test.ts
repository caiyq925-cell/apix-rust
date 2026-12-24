import { describe, expect, it } from 'vitest';
import type { KeyValue } from '../../contract/generated';
import { plainVariablesValidationError } from './validation';

describe('plainVariablesValidationError', () => {
  it('accepts enabled valid rows, disabled invalid rows and duplicate keys', () => {
    const rows: KeyValue[] = [
      { key: 'ok_1', value: 'a', enabled: true },
      { key: 'dup', value: 'a', enabled: true },
      { key: 'dup', value: 'b', enabled: true },
      { key: 'bad key', value: 'ignored', enabled: false },
    ];
    expect(plainVariablesValidationError(rows)).toBeNull();
  });

  it('reports the first invalid enabled key as an INVALID_INPUT field error', () => {
    const error = plainVariablesValidationError([
      { key: 'ok', value: 'a', enabled: true },
      { key: '$guid', value: 'reserved', enabled: true },
      { key: 'bad-name', value: 'x', enabled: true },
    ]);
    expect(error).toMatchObject({
      code: 'INVALID_INPUT',
      fieldErrors: [{ field: 'variables[1].key' }],
    });
  });
});
