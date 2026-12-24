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

export function isHtmlContentType(value: string | null | undefined): boolean {
  if (value === null || value === undefined) return false;
  const media = mediaTypeOf(value);
  return media === 'text/html' || media === 'application/xhtml+xml';
}

/**
 * Wraps response HTML in a sandboxed preview document with a restrictive CSP. Used inside an
 * iframe with sandbox="" (no allow-scripts / allow-same-origin / forms / popups).
 */
export interface SearchMatch {
  start: number;
  end: number;
}

/** Case-insensitive non-overlapping match ranges over the exact displayed text. */
export function findSearchMatches(text: string, query: string): SearchMatch[] {
  if (query.length === 0) return [];
  const haystack = text.toLowerCase();
  const needle = query.toLowerCase();
  if (needle.length === 0) return [];
  const matches: SearchMatch[] = [];
  let cursor = 0;
  while (cursor <= haystack.length) {
    const hit = haystack.indexOf(needle, cursor);
    if (hit < 0) break;
    matches.push({ start: hit, end: hit + needle.length });
    cursor = hit + needle.length;
  }
  return matches;
}

function sanitizeHtmlPreviewBody(body: string): string {
  return body
    .replace(/<meta\b[^>]*http-equiv\s*=\s*(?:"refresh"|'refresh'|refresh)[^>]*>/gi, '')
    .replace(/<base\b[^>]*>/gi, '')
    .replace(/<iframe\b[^>]*>[\s\S]*?<\/iframe\s*>/gi, '')
    .replace(/<iframe\b[^>]*\/?>/gi, '')
    .replace(/<frame\b[^>]*\/?>/gi, '')
    .replace(/<object\b[^>]*>[\s\S]*?<\/object\s*>/gi, '')
    .replace(/<object\b[^>]*\/?>/gi, '')
    .replace(/<embed\b[^>]*\/?>/gi, '');
}

export function htmlPreviewSrcDoc(body: string): string {
  const csp =
    "default-src 'none'; style-src 'unsafe-inline'; img-src data:; font-src data:; form-action 'none'; base-uri 'none'; frame-src 'none'; object-src 'none'; script-src 'none'";
  const sanitized = sanitizeHtmlPreviewBody(body);
  return `<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${csp}"></head><body>${sanitized}</body></html>`;
}

const WINDOWS_RESERVED_STEMS = [
  'CON',
  'PRN',
  'AUX',
  'NUL',
  'COM1',
  'COM2',
  'COM3',
  'COM4',
  'COM5',
  'COM6',
  'COM7',
  'COM8',
  'COM9',
  'LPT1',
  'LPT2',
  'LPT3',
  'LPT4',
  'LPT5',
  'LPT6',
  'LPT7',
  'LPT8',
  'LPT9',
];

function stripUnsafeFileNameChars(value: string): string {
  let output = '';
  for (const char of value) {
    const code = char.codePointAt(0) ?? 0;
    if (code <= 0x1f || code === 0x7f || '<>:"/\\|?*'.includes(char)) continue;
    output += char;
  }
  return output;
}

function safeBaseName(raw: string): string | null {
  let value = raw.trim();
  if (value === '') return null;
  // Use the last path segment before sanitizing to defeat traversal segments.
  const segments = value.split(/[\\/]+/).filter((segment) => segment.length > 0);
  value = segments.length > 0 ? segments[segments.length - 1] : '';
  value = stripUnsafeFileNameChars(value);
  value = value.replace(/[. ]+$/g, '').trim();
  if (value === '' || value === '.' || value === '..') return null;
  const stem = value.split('.')[0].trim().toUpperCase();
  if (WINDOWS_RESERVED_STEMS.includes(stem)) return null;
  const encoder = new TextEncoder();
  let output = value;
  while (output.length > 0 && encoder.encode(output).length > 255) {
    output = output.slice(0, -1);
  }
  return output.trim().length > 0 ? output.trim() : null;
}

export function parseContentDispositionFilename(
  headerValue: string | null | undefined,
): string | null {
  if (headerValue === null || headerValue === undefined || headerValue === '') return null;
  const extended = /filename\*\s*=\s*(?:UTF-8'')?([^;]+)/i.exec(headerValue);
  if (extended) {
    const raw = extended[1].trim().replace(/^"|"$/g, '');
    try {
      const decoded = decodeURIComponent(raw);
      const safe = safeBaseName(decoded);
      if (safe !== null) return safe;
    } catch {
      // Fall back to the plain filename parameter below.
    }
  }
  const quoted = /filename\s*=\s*"((?:\\.|[^"])*)"/i.exec(headerValue);
  if (quoted) {
    const raw = quoted[1].replace(/\\(.)/g, '$1');
    const safe = safeBaseName(raw);
    if (safe !== null) return safe;
  }
  const plain = /filename\s*=\s*([^;]+)/i.exec(headerValue);
  if (plain) {
    const safe = safeBaseName(plain[1].trim().replace(/^"|"$/g, ''));
    if (safe !== null) return safe;
  }
  return null;
}

export function deriveDownloadFileName(options: {
  contentDisposition?: string | null;
  url?: string | null;
  status?: number | null;
  fallbackPrefix?: string;
}): string {
  const fromHeader = parseContentDispositionFilename(options.contentDisposition);
  if (fromHeader !== null) return fromHeader;
  if (options.url) {
    try {
      const parsed = new URL(options.url);
      const segments = parsed.pathname.split('/').filter((segment) => segment.length > 0);
      const last = segments.length > 0 ? decodeURIComponent(segments[segments.length - 1]) : '';
      const safe = safeBaseName(last);
      if (safe !== null) return safe;
    } catch {
      const withoutQuery = options.url.split(/[?#]/, 1)[0] ?? '';
      const segments = withoutQuery.split('/').filter((segment) => segment.length > 0);
      const last = segments.length > 0 ? segments[segments.length - 1] : '';
      const safe = safeBaseName(last);
      if (safe !== null) return safe;
    }
  }
  const prefix = options.fallbackPrefix ?? 'response';
  const status =
    options.status === null || options.status === undefined ? '' : `-${options.status}`;
  return `${prefix}${status}`;
}

/** Downloads a generated Blob through a temporary object URL without filesystem access. */
export function triggerBlobDownload(blob: Blob, fileName: string): void {
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement('a');
  anchor.href = url;
  anchor.download = fileName;
  anchor.style.display = 'none';
  document.body.appendChild(anchor);
  anchor.click();
  anchor.remove();
  window.setTimeout(() => URL.revokeObjectURL(url), 0);
}
