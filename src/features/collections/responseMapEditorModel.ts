import type {
  DataExampleDto,
  EndpointResponseEntryDto,
  EndpointResponseMapDraftDto,
  EndpointResponseMapDto,
  JsonValue,
} from '../../contract/generated';
import { collectSchemaRefIds, formatSchemaJson } from './datamodelPlaceholderModel';
import { parseExamplesText } from './datamodelEditorModel';

export const DEFAULT_RESPONSE_BODY_SCHEMA: JsonValue = { type: 'object', properties: {} };
/** S2 IPC `schema_from_ipc` only accepts JSON Schema objects; Null is `{ "type": "null" }`. */
export const NO_CONTRACT_SCHEMA: JsonValue = { type: 'null' };

export function isNoContractSchema(schema: JsonValue): boolean {
  if (schema === null) return true;
  if (typeof schema !== 'object' || Array.isArray(schema)) return false;
  const record = schema as { [key: string]: JsonValue };
  return Object.keys(record).length === 1 && record.type === 'null';
}

export interface ResponseMapEntryDraft {
  id: string;
  statusCodeText: string;
  headersSchemaText: string;
  bodySchemaText: string;
  description: string;
  examplesText: string;
}

let entryDraftSeq = 0;

export function nextEntryDraftId(): string {
  entryDraftSeq += 1;
  return `rme-${entryDraftSeq}`;
}

export interface ResponseMapEditorDraft {
  entries: ResponseMapEntryDraft[];
}

export type ResponseMapJsonParseError = 'status' | 'headers' | 'body' | 'examples';

export function formatStatusCodeText(statusCode: number[]): string {
  return statusCode.join(', ');
}

export function formatNullableSchemaText(schema: JsonValue): string {
  return isNoContractSchema(schema) ? '' : formatSchemaJson(schema);
}

export function defaultEntryDraft(): ResponseMapEntryDraft {
  return {
    id: nextEntryDraftId(),
    statusCodeText: '200',
    headersSchemaText: '',
    bodySchemaText: formatSchemaJson(DEFAULT_RESPONSE_BODY_SCHEMA),
    description: '',
    examplesText: '[]',
  };
}

export function defaultResponseMapDraft(): EndpointResponseMapDraftDto {
  return {
    responses: [
      {
        statusCode: [200],
        headersSchema: NO_CONTRACT_SCHEMA,
        bodySchema: DEFAULT_RESPONSE_BODY_SCHEMA,
        examples: [],
      },
    ],
  };
}

export function draftFromMap(map: EndpointResponseMapDto): ResponseMapEditorDraft {
  return {
    entries: map.responses.map((entry) => ({
      id: nextEntryDraftId(),
      statusCodeText: formatStatusCodeText(entry.statusCode),
      headersSchemaText: formatNullableSchemaText(entry.headersSchema),
      bodySchemaText: formatNullableSchemaText(entry.bodySchema),
      description: entry.description ?? '',
      examplesText: JSON.stringify(entry.examples, null, 2),
    })),
  };
}

function entryContentEqual(left: ResponseMapEntryDraft, right: ResponseMapEntryDraft): boolean {
  return (
    left.statusCodeText === right.statusCodeText &&
    left.headersSchemaText === right.headersSchemaText &&
    left.bodySchemaText === right.bodySchemaText &&
    left.description === right.description &&
    left.examplesText === right.examplesText
  );
}

export function draftsEqual(left: ResponseMapEditorDraft, right: ResponseMapEditorDraft): boolean {
  return (
    left.entries.length === right.entries.length &&
    left.entries.every((entry, index) => {
      const other = right.entries[index];
      return other !== undefined && entryContentEqual(entry, other);
    })
  );
}

export function parseStatusCodeText(text: string): number[] | null {
  const parts = text
    .split(/[,\s]+/)
    .map((part) => part.trim())
    .filter((part) => part.length > 0);
  if (parts.length === 0) return null;
  const codes: number[] = [];
  for (const part of parts) {
    if (!/^[0-9]+$/.test(part)) return null;
    codes.push(Number(part));
  }
  return codes;
}

/** Empty text and JSON `null` become `{ type: "null" }`; objects stay objects. Arrays/scalars fail. */
export function parseNullableSchemaText(text: string): JsonValue | undefined {
  const trimmed = text.trim();
  if (trimmed.length === 0) return NO_CONTRACT_SCHEMA;
  try {
    const parsed: unknown = JSON.parse(trimmed);
    if (parsed === null) return NO_CONTRACT_SCHEMA;
    if (parsed !== null && typeof parsed === 'object' && !Array.isArray(parsed)) {
      return parsed as JsonValue;
    }
    return undefined;
  } catch {
    return undefined;
  }
}

export function parseEntryDraft(
  draft: ResponseMapEntryDraft,
): { ok: true; entry: EndpointResponseEntryDto } | { ok: false; error: ResponseMapJsonParseError } {
  const statusCode = parseStatusCodeText(draft.statusCodeText);
  if (statusCode === null) return { ok: false, error: 'status' };
  const headersSchema = parseNullableSchemaText(draft.headersSchemaText);
  if (headersSchema === undefined) return { ok: false, error: 'headers' };
  const bodySchema = parseNullableSchemaText(draft.bodySchemaText);
  if (bodySchema === undefined) return { ok: false, error: 'body' };
  const examples = parseExamplesText(draft.examplesText);
  if (examples === null) return { ok: false, error: 'examples' };
  const description = draft.description.trim();
  const entry: EndpointResponseEntryDto = {
    statusCode,
    headersSchema,
    bodySchema,
    examples: examples as DataExampleDto[],
  };
  if (description.length > 0) entry.description = description;
  return { ok: true, entry };
}

export function parseEditorDraft(
  draft: ResponseMapEditorDraft,
):
  | { ok: true; responses: EndpointResponseEntryDto[] }
  | { ok: false; error: ResponseMapJsonParseError } {
  if (draft.entries.length === 0) return { ok: false, error: 'status' };
  const responses: EndpointResponseEntryDto[] = [];
  for (const entry of draft.entries) {
    const parsed = parseEntryDraft(entry);
    if (!parsed.ok) return parsed;
    responses.push(parsed.entry);
  }
  return { ok: true, responses };
}

export function applyParsedDraft(
  map: EndpointResponseMapDto,
  draft: ResponseMapEditorDraft,
): EndpointResponseMapDto | null {
  const parsed = parseEditorDraft(draft);
  if (!parsed.ok) return null;
  return { ...map, responses: parsed.responses };
}

export function summaryFromDraft(draft: ResponseMapEditorDraft): {
  statuses: string[];
  bodyRefs: string[];
} | null {
  const parsed = parseEditorDraft(draft);
  if (!parsed.ok) return null;
  const statuses = parsed.responses.flatMap((entry) =>
    entry.statusCode.map((code) => String(code)),
  );
  const bodyRefs: string[] = [];
  for (const entry of parsed.responses) collectSchemaRefIds(entry.bodySchema, bodyRefs);
  return { statuses, bodyRefs };
}
