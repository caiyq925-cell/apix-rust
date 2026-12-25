import { describe, expect, it } from 'vitest';
import type { DataModelDto } from '../../contract/generated';
import {
  applyParsedDraft,
  draftFromModel,
  newDataModelDraft,
  parseEditorDraft,
  parseExamplesText,
  parseSchemaText,
} from './datamodelEditorModel';

const model: DataModelDto = {
  id: 'dm-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa',
  revision: 'rev-0123456789abcdef0123456789abcdef',
  name: 'User',
  description: 'Account',
  schema: { type: 'object', properties: { id: { type: 'string' } } },
  examples: [{ label: 'sample', value: { id: 'u1' } }],
  metadata: { tags: ['core'] },
};

describe('datamodelEditorModel', () => {
  it('builds a default create draft and round-trips editor text', () => {
    expect(newDataModelDraft('Account')).toEqual({
      name: 'Account',
      schema: { type: 'object', properties: {} },
      examples: [],
      metadata: {},
    });
    const draft = draftFromModel(model);
    expect(parseSchemaText(draft.schemaText)).toEqual(model.schema);
    expect(parseExamplesText(draft.examplesText)).toEqual(model.examples);
    expect(applyParsedDraft(model, { ...draft, name: 'Account' })?.metadata).toEqual(
      model.metadata,
    );
  });

  it('rejects non-object schema and malformed examples', () => {
    expect(parseSchemaText('[]')).toBeNull();
    expect(parseSchemaText('null')).toBeNull();
    expect(parseExamplesText('{"label":"x"}')).toBeNull();
    expect(parseEditorDraft({ ...draftFromModel(model), schemaText: '{' }).ok).toBe(false);
  });
});
