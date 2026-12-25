import { describe, expect, it } from 'vitest';
import type { EndpointResponseMapDto } from '../../contract/generated';
import {
  collectSchemaRefIds,
  formatSchemaJson,
  responseMapBodyRefIds,
  responseMapStatusCodes,
} from './datamodelPlaceholderModel';

const DM_A = 'dm-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
const DM_B = 'dm-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb';

describe('datamodelPlaceholderModel', () => {
  it('collects nested $ref ids and formats schema JSON', () => {
    const schema = {
      type: 'object',
      properties: {
        user: { $ref: DM_A },
        items: { type: 'array', items: { $ref: DM_B } },
      },
    };
    expect(collectSchemaRefIds(schema)).toEqual([DM_A, DM_B]);
    expect(formatSchemaJson({ $ref: DM_A })).toContain(DM_A);
  });

  it('reads response status codes and body $ref ids', () => {
    const map: EndpointResponseMapDto = {
      endpointId: 'ep-0123456789abcdef0123456789abcdef',
      revision: 'rev-0123456789abcdef0123456789abcdef',
      responses: [
        {
          statusCode: [200, 201],
          headersSchema: { type: 'object', properties: {} },
          bodySchema: { $ref: DM_A },
          examples: [],
        },
      ],
    };
    expect(responseMapStatusCodes(map)).toEqual(['200', '201']);
    expect(responseMapBodyRefIds(map)).toEqual([DM_A]);
  });
});
