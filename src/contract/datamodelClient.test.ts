import { beforeEach, describe, expect, it, vi } from 'vitest';

const { invokeMock } = vi.hoisted(() => ({ invokeMock: vi.fn() }));

vi.mock('@tauri-apps/api/core', () => ({
  invoke: invokeMock,
  Channel: class {
    onmessage: ((event: unknown) => void) | null = null;
  },
}));

import { desktopClient } from './client';
import type { DataModelDto, EndpointResponseMapDto } from './generated';

const COL = 'col-0123456789abcdef0123456789abcdef';
const DM = 'dm-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa';
const EP = 'ep-0123456789abcdef0123456789abcdef';
const REV = 'rev-0123456789abcdef0123456789abcdef';

const model: DataModelDto = {
  id: DM,
  revision: REV,
  name: 'User',
  schema: { type: 'object', properties: { id: { type: 'string' } } },
  examples: [],
  metadata: {},
};

const responseMap: EndpointResponseMapDto = {
  endpointId: EP,
  revision: REV,
  responses: [
    {
      statusCode: [200],
      headersSchema: { type: 'object', properties: {} },
      bodySchema: { $ref: DM },
      examples: [],
    },
  ],
};

describe('datamodel and response map client commands', () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it('maps DataModel commands with exact parameter keys', async () => {
    invokeMock.mockResolvedValueOnce({
      collectionId: COL,
      datamodels: [{ id: DM, name: 'User', revision: REV }],
    });
    expect(await desktopClient.datamodelList({ collectionId: COL })).toEqual({
      collectionId: COL,
      datamodels: [{ id: DM, name: 'User', revision: REV }],
    });
    expect(invokeMock).toHaveBeenLastCalledWith('datamodel_list', {
      params: { collectionId: COL },
    });

    invokeMock.mockResolvedValueOnce(model);
    expect(await desktopClient.datamodelLoad({ datamodelId: DM })).toEqual(model);
    expect(invokeMock).toHaveBeenLastCalledWith('datamodel_load', { params: { datamodelId: DM } });
  });

  it('maps ResponseMap load with collection and endpoint ids', async () => {
    invokeMock.mockResolvedValueOnce(responseMap);
    expect(await desktopClient.responseMapLoad({ collectionId: COL, endpointId: EP })).toEqual(
      responseMap,
    );
    expect(invokeMock).toHaveBeenLastCalledWith('response_map_load', {
      params: { collectionId: COL, endpointId: EP },
    });
  });
});
