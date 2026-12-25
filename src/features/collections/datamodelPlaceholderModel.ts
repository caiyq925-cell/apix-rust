import type { EndpointResponseMapDto, JsonValue } from '../../contract/generated';

/** Collects `$ref` DataModel ids from a JSON Schema object in document order. */
export function collectSchemaRefIds(schema: JsonValue, out: string[] = []): string[] {
  if (schema === null || typeof schema !== 'object' || Array.isArray(schema)) return out;
  const record = schema as { [key: string]: JsonValue };
  if (typeof record.$ref === 'string') {
    out.push(record.$ref);
    return out;
  }
  if (record.items !== undefined) collectSchemaRefIds(record.items, out);
  if (
    record.properties !== undefined &&
    typeof record.properties === 'object' &&
    record.properties !== null &&
    !Array.isArray(record.properties)
  ) {
    for (const value of Object.values(record.properties)) collectSchemaRefIds(value, out);
  }
  if (Array.isArray(record.oneOf)) {
    for (const variant of record.oneOf) collectSchemaRefIds(variant, out);
  }
  if (Array.isArray(record.allOf)) {
    for (const variant of record.allOf) collectSchemaRefIds(variant, out);
  }
  return out;
}

export function formatSchemaJson(schema: JsonValue): string {
  return JSON.stringify(schema, null, 2);
}

export function responseMapStatusCodes(map: EndpointResponseMapDto): string[] {
  return map.responses.flatMap((entry) => entry.statusCode.map((code) => String(code)));
}

export function responseMapBodyRefIds(map: EndpointResponseMapDto): string[] {
  const ids: string[] = [];
  for (const entry of map.responses) collectSchemaRefIds(entry.bodySchema, ids);
  return ids;
}
