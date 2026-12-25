import type {
  DataExampleDto,
  DataModelDraftDto,
  DataModelDto,
  JsonValue,
} from '../../contract/generated';
import { formatSchemaJson } from './datamodelPlaceholderModel';

export const DEFAULT_DATAMODEL_SCHEMA: JsonValue = { type: 'object', properties: {} };

export interface DataModelEditorDraft {
  name: string;
  description: string;
  schemaText: string;
  examplesText: string;
}

export type DataModelJsonParseError = 'schema' | 'examples';

export function formatExamplesJson(examples: DataExampleDto[]): string {
  return JSON.stringify(examples, null, 2);
}

export function draftFromModel(model: DataModelDto): DataModelEditorDraft {
  return {
    name: model.name,
    description: model.description ?? '',
    schemaText: formatSchemaJson(model.schema),
    examplesText: formatExamplesJson(model.examples),
  };
}

export function draftsEqual(left: DataModelEditorDraft, right: DataModelEditorDraft): boolean {
  return (
    left.name === right.name &&
    left.description === right.description &&
    left.schemaText === right.schemaText &&
    left.examplesText === right.examplesText
  );
}

export function newDataModelDraft(name: string): DataModelDraftDto {
  return {
    name,
    schema: DEFAULT_DATAMODEL_SCHEMA,
    examples: [],
    metadata: {},
  };
}

function isJsonObject(value: unknown): value is { [key: string]: JsonValue } {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function isExample(value: unknown): value is DataExampleDto {
  if (!isJsonObject(value)) return false;
  return typeof value.label === 'string' && 'value' in value;
}

export function parseSchemaText(text: string): JsonValue | null {
  try {
    const parsed: unknown = JSON.parse(text);
    return isJsonObject(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

export function parseExamplesText(text: string): DataExampleDto[] | null {
  try {
    const parsed: unknown = JSON.parse(text);
    if (!Array.isArray(parsed) || !parsed.every(isExample)) return null;
    return parsed.map((example) => ({ label: example.label, value: example.value as JsonValue }));
  } catch {
    return null;
  }
}

export function parseEditorDraft(
  draft: DataModelEditorDraft,
):
  | { ok: true; name: string; description?: string; schema: JsonValue; examples: DataExampleDto[] }
  | { ok: false; error: DataModelJsonParseError } {
  const schema = parseSchemaText(draft.schemaText);
  if (schema === null) return { ok: false, error: 'schema' };
  const examples = parseExamplesText(draft.examplesText);
  if (examples === null) return { ok: false, error: 'examples' };
  const description = draft.description.trim();
  return {
    ok: true,
    name: draft.name,
    ...(description.length > 0 ? { description } : {}),
    schema,
    examples,
  };
}

export function applyParsedDraft(
  model: DataModelDto,
  draft: DataModelEditorDraft,
): DataModelDto | null {
  const parsed = parseEditorDraft(draft);
  if (!parsed.ok) return null;
  const next: DataModelDto = {
    ...model,
    name: parsed.name,
    schema: parsed.schema,
    examples: parsed.examples,
  };
  if (parsed.description === undefined) {
    delete next.description;
  } else {
    next.description = parsed.description;
  }
  return next;
}
