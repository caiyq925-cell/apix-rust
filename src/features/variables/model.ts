import type { EnvironmentVariable, KeyValue } from '../../contract/generated';
import type { MessageKey } from '../../i18n';

export type VariablesScope = 'globals' | 'collection' | 'request' | 'temporary';
export type VariableSource = 'temporary' | 'environment' | 'request' | 'collection' | 'global';
export type VariableEditorTab = 'params' | 'headers' | 'body' | 'network';

export const DYNAMIC_VARIABLE_TOKENS = [
  '$guid',
  '$timestamp',
  '$isoTimestamp',
  '$randomInt',
  '$randomAlphaNumeric',
] as const;

export const VARIABLE_SCOPE_ORDER: readonly VariableSource[] = [
  'temporary',
  'environment',
  'request',
  'collection',
  'global',
];

export const INVALID_VARIABLE_KEY_MESSAGE =
  "Variable names must start with an ASCII letter or '_' and contain only ASCII letters, digits and '_'";

const VARIABLE_KEY_PATTERN = /^[A-Za-z_][A-Za-z0-9_]*$/;

export function isValidPlainVariableKey(key: string): boolean {
  if (!VARIABLE_KEY_PATTERN.test(key)) return false;
  return new TextEncoder().encode(key).length <= 64;
}

/** Index of the first enabled row with an invalid key, or -1 when all enabled rows are valid. */
export function firstInvalidPlainVariableIndex(rows: KeyValue[]): number {
  return rows.findIndex((row) => row.enabled && !isValidPlainVariableKey(row.key));
}

export interface EffectiveVariableEntry {
  key: string;
  value: string;
  source: VariableSource;
  secret: boolean;
  secretConfigured: boolean;
  shadowed: VariableSource[];
}

interface ScopeRows {
  temporary: KeyValue[];
  environment: EnvironmentVariable[];
  request: KeyValue[];
  collection: KeyValue[];
  globals: KeyValue[];
}

/**
 * Builds the read-only effective order summary: Temporary > Environment > Request > Collection
 * > Global. Within one scope the first enabled row wins; higher scopes shadow lower ones.
 * Environment secret values are never passed in; only secretConfigured is carried to the UI.
 */
export function computeEffectiveVariables(scopes: ScopeRows): EffectiveVariableEntry[] {
  const entries = new Map<string, EffectiveVariableEntry>();
  const order: EffectiveVariableEntry[] = [];
  const add = (source: VariableSource, rows: KeyValue[]) => {
    const seen = new Set<string>();
    for (const row of rows) {
      if (!row.enabled || seen.has(row.key)) continue;
      seen.add(row.key);
      const existing = entries.get(row.key);
      if (existing !== undefined) {
        if (!existing.shadowed.includes(source)) existing.shadowed.push(source);
        continue;
      }
      const entry: EffectiveVariableEntry = {
        key: row.key,
        value: row.value,
        source,
        secret: false,
        secretConfigured: false,
        shadowed: [],
      };
      entries.set(row.key, entry);
      order.push(entry);
    }
  };
  add('temporary', scopes.temporary);

  const envSeen = new Set<string>();
  for (const variable of scopes.environment) {
    if (!variable.enabled || envSeen.has(variable.key)) continue;
    envSeen.add(variable.key);
    const existing = entries.get(variable.key);
    if (existing !== undefined) {
      if (!existing.shadowed.includes('environment')) existing.shadowed.push('environment');
      continue;
    }
    const entry: EffectiveVariableEntry = {
      key: variable.key,
      value: variable.valueKind === 'secret' ? '' : (variable.value ?? ''),
      source: 'environment',
      secret: variable.valueKind === 'secret',
      secretConfigured: variable.valueKind === 'secret' && variable.secretConfigured,
      shadowed: [],
    };
    entries.set(variable.key, entry);
    order.push(entry);
  }
  add('request', scopes.request);
  add('collection', scopes.collection);
  add('global', scopes.globals);
  return order;
}

export interface VariableFieldTarget {
  tab: VariableEditorTab | null;
  selector: string;
}

/** Maps backend field paths to the request editor tab and focusable DOM selector. */
export function variableFieldTarget(field: string): VariableFieldTarget | null {
  if (field === 'url') {
    return { tab: null, selector: '[data-field="url"]' };
  }
  const kv = /^(query|pathParams|headers|formFields)\[(\d+)\]\.(key|value)$/.exec(field);
  if (kv !== null) {
    const kind = kv[1];
    const index = Number(kv[2]);
    const selector = `[data-kv-kind="${kind}"] [data-kv-row="${index}"] .kv-${kv[3]}`;
    if (kind === 'query' || kind === 'pathParams') return { tab: 'params', selector };
    if (kind === 'headers') return { tab: 'headers', selector };
    return { tab: 'body', selector };
  }
  if (field === 'body') {
    return { tab: 'body', selector: '[data-field="body"]' };
  }
  const multipart = /^multipartFields\[(\d+)\]\.value$/.exec(field);
  if (multipart !== null) {
    const index = Number(multipart[1]);
    return {
      tab: 'body',
      selector: `.multipart-row[data-multipart-row="${index}"] .multipart-value`,
    };
  }
  if (field === 'graphqlVariables') {
    return { tab: 'body', selector: '[data-field="graphqlVariables"]' };
  }
  if (field === 'graphqlOperationName') {
    return { tab: 'body', selector: '[data-field="graphqlOperationName"]' };
  }
  return null;
}

/** Localized human-readable field description used next to field error messages. */
export function describeVariableField(
  field: string,
  t: (key: MessageKey) => string,
): string | null {
  if (field === 'url') return t('variableFieldUrl');
  const kv = /^(query|pathParams|headers|formFields)\[(\d+)\]\.(key|value)$/.exec(field);
  if (kv !== null) {
    const prefixKey: Record<string, MessageKey> = {
      query: 'variableFieldQuery',
      pathParams: 'variableFieldPathParam',
      headers: 'variableFieldHeader',
      formFields: 'variableFieldFormField',
    };
    const part = kv[3] === 'key' ? t('variableFieldKeyPart') : t('variableFieldValuePart');
    return `${t(prefixKey[kv[1]])} #${Number(kv[2]) + 1} · ${part}`;
  }
  if (field === 'body') return t('variableFieldBody');
  const multipart = /^multipartFields\[(\d+)\]\.value$/.exec(field);
  if (multipart !== null) {
    return `${t('variableFieldMultipart')} #${Number(multipart[1]) + 1}`;
  }
  if (field === 'graphqlVariables') return t('variableFieldGraphqlVariables');
  if (field === 'graphqlOperationName') return t('variableFieldGraphqlOperationName');
  const scopeRow = /^(variables|temporaryVariables)\[(\d+)\]\.(key|value)$/.exec(field);
  if (scopeRow !== null) {
    const prefix =
      scopeRow[1] === 'temporaryVariables'
        ? t('variableFieldTemporaryRow')
        : t('variableFieldVariableRow');
    const part = scopeRow[3] === 'key' ? t('variableFieldKeyPart') : t('variableFieldValuePart');
    return `${prefix} #${Number(scopeRow[2]) + 1} · ${part}`;
  }
  return null;
}
