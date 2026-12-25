import { describe, expect, it } from 'vitest';
import {
  defaultResponseMapDraft,
  draftFromMap,
  parseEditorDraft,
  parseNullableSchemaText,
  parseStatusCodeText,
} from './responseMapEditorModel';

const DM = 'dm-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';

describe('responseMapEditorModel', () => {
  it('parses comma-separated status codes and rejects empty or non-numeric text', () => {
    expect(parseStatusCodeText('200, 404')).toEqual([200, 404]);
    expect(parseStatusCodeText('')).toBeNull();
    expect(parseStatusCodeText('20a')).toBeNull();
  });

  it('parses empty or null schema text as no-contract object and rejects arrays', () => {
    expect(parseNullableSchemaText('')).toEqual({ type: 'null' });
    expect(parseNullableSchemaText('null')).toEqual({ type: 'null' });
    expect(parseNullableSchemaText('{ "type": "object", "properties": {} }')).toEqual({
      type: 'object',
      properties: {},
    });
    expect(parseNullableSchemaText('[]')).toBeUndefined();
    expect(parseNullableSchemaText('{')).toBeUndefined();
  });

  it('builds the default create draft and round-trips a loaded map', () => {
    expect(defaultResponseMapDraft()).toEqual({
      responses: [
        {
          statusCode: [200],
          headersSchema: { type: 'null' },
          bodySchema: { type: 'object', properties: {} },
          examples: [],
        },
      ],
    });
    const draft = draftFromMap({
      endpointId: 'ep-0123456789abcdef0123456789abcdef',
      revision: 'rev-0123456789abcdef0123456789abcdef',
      responses: [
        {
          statusCode: [200, 201],
          headersSchema: { type: 'null' },
          bodySchema: { $ref: DM },
          examples: [],
        },
      ],
    });
    expect(draft.entries[0]?.statusCodeText).toBe('200, 201');
    expect(draft.entries[0]?.headersSchemaText).toBe('');
    const parsed = parseEditorDraft(draft);
    expect(parsed.ok).toBe(true);
    if (parsed.ok) {
      expect(parsed.responses[0]?.headersSchema).toEqual({ type: 'null' });
      expect(parsed.responses[0]?.bodySchema).toEqual({ $ref: DM });
    }
  });
});
