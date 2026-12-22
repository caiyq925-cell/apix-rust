import type { KeyValue } from './contract/generated';

export type ResponseView = 'raw' | 'formatted';

export function mediaTypeOf(value: string): string {
  return value.split(';', 1)[0].trim().toLowerCase();
}

export function isJsonContentType(value: string | null | undefined): boolean {
  if (value === null || value === undefined) {
    return false;
  }
  const media = mediaTypeOf(value);
  if (media === 'application/json' || media === 'text/json') {
    return true;
  }
  return media.includes('/') && media.endsWith('+json');
}

export function responseContentType(headers: KeyValue[]): string | null {
  const header = headers.find((item) => item.enabled && item.key.toLowerCase() === 'content-type');
  return header ? header.value : null;
}

export type JsonFormatResult = { ok: true; formatted: string } | { ok: false; error: string };

export function formatJsonText(text: string): JsonFormatResult {
  try {
    const value: unknown = JSON.parse(text);
    const formatted = JSON.stringify(value, null, 2);
    return { ok: true, formatted: formatted ?? text };
  } catch (error) {
    return {
      ok: false,
      error: error instanceof Error ? error.message : String(error),
    };
  }
}

/**
 * History items do not persist response headers (frozen M0 DTO), so the history viewer
 * offers formatting when the loaded slice looks like a JSON object/array or parses as JSON.
 */
export function looksLikeJsonBody(text: string): boolean {
  const trimmed = text.trim();
  if (trimmed.length === 0) {
    return false;
  }
  if (trimmed.startsWith('{') || trimmed.startsWith('[')) {
    return true;
  }
  return formatJsonText(trimmed).ok;
}

export type JsonSegmentKind =
  | 'key'
  | 'string'
  | 'number'
  | 'boolean'
  | 'null'
  | 'punctuation'
  | 'plain';

export interface JsonSegment {
  kind: JsonSegmentKind;
  text: string;
}

const JSON_TOKEN =
  /"(?:\\.|[^"\\])*"|\b(?:true|false|null)\b|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|[{}[\],:]/g;

/**
 * Lossless lightweight JSON tokenizer for the bounded formatted preview (05 §11.3 / §12).
 * Returns segments whose concatenated text equals the input exactly, so rendering them as
 * React spans never changes textContent, selection, or copy semantics. No HTML is produced
 * and no dangerouslySetInnerHTML is involved. Intended for already-validated formatted JSON;
 * it still tokenizes arbitrary text losslessly (unmatched gaps become 'plain').
 */
export function jsonSegments(text: string): JsonSegment[] {
  const segments: JsonSegment[] = [];
  let last = 0;
  for (const match of text.matchAll(JSON_TOKEN)) {
    const index = match.index ?? 0;
    if (index > last) {
      segments.push({ kind: 'plain', text: text.slice(last, index) });
    }
    const token = match[0];
    let kind: JsonSegmentKind;
    if (token.startsWith('"')) {
      let cursor = index + token.length;
      while (
        cursor < text.length &&
        (text[cursor] === ' ' ||
          text[cursor] === '\n' ||
          text[cursor] === '\r' ||
          text[cursor] === '\t')
      ) {
        cursor += 1;
      }
      kind = text[cursor] === ':' ? 'key' : 'string';
    } else if (token === 'true' || token === 'false') {
      kind = 'boolean';
    } else if (token === 'null') {
      kind = 'null';
    } else if (token.length === 1 && '{}[],:'.includes(token)) {
      kind = 'punctuation';
    } else {
      kind = 'number';
    }
    segments.push({ kind, text: token });
    last = index + token.length;
  }
  if (last < text.length) {
    segments.push({ kind: 'plain', text: text.slice(last) });
  }
  return segments;
}
