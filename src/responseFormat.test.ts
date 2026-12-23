import { describe, expect, it } from 'vitest';
import {
  deriveDownloadFileName,
  findSearchMatches,
  formatJsonText,
  htmlPreviewSrcDoc,
  isHtmlContentType,
  isJsonContentType,
  jsonSegments,
  looksLikeJsonBody,
  mediaTypeOf,
  responseContentType,
} from './responseFormat';

describe('response JSON formatting helpers', () => {
  it('recognizes JSON media types and extracts the response content-type header', () => {
    expect(mediaTypeOf(' Application/JSON ; charset=utf-8 ')).toBe('application/json');
    expect(isJsonContentType('application/json')).toBe(true);
    expect(isJsonContentType('application/json; charset=utf-8')).toBe(true);
    expect(isJsonContentType('APPLICATION/PROBLEM+JSON')).toBe(true);
    expect(isJsonContentType('text/json')).toBe(true);
    expect(isJsonContentType('text/plain')).toBe(false);
    expect(isJsonContentType('application/jsonx')).toBe(false);
    expect(isJsonContentType(null)).toBe(false);
    expect(
      responseContentType([
        { key: 'Content-Type', value: 'text/plain', enabled: false },
        { key: 'content-type', value: 'application/json; charset=utf-8', enabled: true },
      ]),
    ).toBe('application/json; charset=utf-8');
    expect(responseContentType([])).toBeNull();
  });

  it('formats valid JSON with two-space indentation and falls back with an error message', () => {
    const compact = '{"ok":true,"nested":{"items":[1,2]},"text":"你好"}';
    const result = formatJsonText(compact);
    expect(result.ok).toBe(true);
    if (result.ok) {
      expect(result.formatted).toBe(JSON.stringify(JSON.parse(compact), null, 2));
      expect(result.formatted).toContain('\n  "ok": true');
      expect(result.formatted).toContain('\n    "items": [');
    }

    const invalid = formatJsonText('{"broken":');
    expect(invalid.ok).toBe(false);
    if (!invalid.ok) {
      expect(invalid.error.length).toBeGreaterThan(0);
    }

    expect(formatJsonText('42')).toEqual({ ok: true, formatted: '42' });
    expect(formatJsonText('null')).toEqual({ ok: true, formatted: 'null' });
  });

  it('offers history formatting for JSON-looking slices and keeps plain text raw', () => {
    expect(looksLikeJsonBody('  {"a": 1}')).toBe(true);
    expect(looksLikeJsonBody('[1,2,3]')).toBe(true);
    expect(looksLikeJsonBody('{"broken":')).toBe(true);
    expect(looksLikeJsonBody('true')).toBe(true);
    expect(looksLikeJsonBody('plain text')).toBe(false);
    expect(looksLikeJsonBody('')).toBe(false);
  });
});

describe('jsonSegments lossless tokenizer (05 §12)', () => {
  const sample = JSON.stringify(
    {
      ok: true,
      count: 3,
      ratio: -1.5e2,
      name: 'a"b\\c',
      note: '你好',
      items: [1, null, false],
      nested: { key: 'value' },
    },
    null,
    2,
  );

  it('concatenates back to the exact input so textContent is preserved', () => {
    expect(
      jsonSegments(sample)
        .map((segment) => segment.text)
        .join(''),
    ).toBe(sample);
    expect(
      jsonSegments('{"broken":')
        .map((segment) => segment.text)
        .join(''),
    ).toBe('{"broken":');
    expect(
      jsonSegments('plain text')
        .map((segment) => segment.text)
        .join(''),
    ).toBe('plain text');
    expect(jsonSegments('')).toEqual([]);
  });

  it('classifies keys, strings, numbers, booleans, null and punctuation', () => {
    const segments = jsonSegments(sample);
    const of = (text: string) => segments.find((segment) => segment.text === text)?.kind;
    expect(of('"ok"')).toBe('key');
    expect(of('"name"')).toBe('key');
    expect(of('"key"')).toBe('key');
    expect(of('"value"')).toBe('string');
    expect(of('"你好"')).toBe('string');
    expect(of('true')).toBe('boolean');
    expect(of('false')).toBe('boolean');
    expect(of('null')).toBe('null');
    expect(of('3')).toBe('number');
    expect(of('-150')).toBe('number');
    expect(of('{')).toBe('punctuation');
    expect(of('[')).toBe('punctuation');
    expect(of(':')).toBe('punctuation');
    expect(of(',')).toBe('punctuation');
  });

  it('keeps escaped quotes and backslashes inside a single string segment', () => {
    const segments = jsonSegments(sample);
    const nameValue = segments.find(
      (segment) => segment.kind === 'string' && segment.text === JSON.stringify('a"b\\c'),
    );
    expect(nameValue).toBeTruthy();
  });

  it('emits whitespace gaps as plain segments without dropping characters', () => {
    const segments = jsonSegments('{\n  "a": 1\n}');
    expect(segments.map((segment) => segment.text).join('')).toBe('{\n  "a": 1\n}');
    expect(
      segments.some((segment) => segment.kind === 'plain' && segment.text.includes('\n')),
    ).toBe(true);
  });
});

describe('V0.1-007 response preview and download filename helpers', () => {
  it('detects HTML content types and builds a restrictive sandbox CSP document', () => {
    expect(isHtmlContentType('text/html; charset=utf-8')).toBe(true);
    expect(isHtmlContentType('application/xhtml+xml')).toBe(true);
    expect(isHtmlContentType('application/json')).toBe(false);
    expect(isHtmlContentType(null)).toBe(false);
    const doc = htmlPreviewSrcDoc('<h1>Hello</h1>');
    expect(doc).toContain('Content-Security-Policy');
    expect(doc).toContain("default-src 'none'");
    expect(doc).toContain("script-src 'none'");
    expect(doc).toContain("form-action 'none'");
    expect(doc).toContain('img-src data:');
    expect(doc).toContain("style-src 'unsafe-inline'");
    expect(doc).toContain('<h1>Hello</h1>');
    const hostile =
      '<meta http-equiv="refresh" content="0;url=https://evil.test/refresh"><base href="https://evil.test/"><iframe src="https://evil.test/frame">x</iframe><h1>Safe</h1>';
    const sanitized = htmlPreviewSrcDoc(hostile);
    expect(sanitized).not.toContain('http-equiv="refresh"');
    expect(sanitized).not.toContain('<base');
    expect(sanitized).not.toContain('<iframe');
    expect(sanitized).not.toContain('evil.test');
    expect(sanitized).toContain('<h1>Safe</h1>');
  });

  it('finds case-insensitive non-overlapping search matches on exact displayed text', () => {
    expect(findSearchMatches('alpha\nbeta\nalpha gamma\nALPHA', 'alpha')).toEqual([
      { start: 0, end: 5 },
      { start: 11, end: 16 },
      { start: 23, end: 28 },
    ]);
    expect(findSearchMatches('aaaa', 'aa')).toEqual([
      { start: 0, end: 2 },
      { start: 2, end: 4 },
    ]);
    expect(findSearchMatches('alpha', '')).toEqual([]);
    expect(findSearchMatches('', 'alpha')).toEqual([]);
    expect(findSearchMatches('<script>alert(1)</script>', '<script>')).toEqual([
      { start: 0, end: 8 },
    ]);
  });

  it('derives safe download file names from disposition, url and fallback', () => {
    expect(
      deriveDownloadFileName({
        contentDisposition: 'attachment; filename="../evil/report.txt"',
        url: 'http://127.0.0.1:8787/ignored',
        status: 200,
      }),
    ).toBe('report.txt');
    expect(
      deriveDownloadFileName({
        contentDisposition: "attachment; filename*=UTF-8''%E4%B8%AD%E6%96%87.txt",
        url: null,
      }),
    ).toBe('中文.txt');
    expect(
      deriveDownloadFileName({
        contentDisposition: 'attachment; filename="CON.txt"',
        url: 'http://127.0.0.1:8787/path/data.json?x=1',
        status: 200,
      }),
    ).toBe('data.json');
    expect(
      deriveDownloadFileName({
        contentDisposition: null,
        url: 'http://127.0.0.1:8787/',
        status: 404,
      }),
    ).toBe('response-404');
    expect(
      deriveDownloadFileName({
        contentDisposition: 'attachment; filename="..\\\\..\\\\etc\\\\passwd"',
        url: null,
        status: 500,
      }),
    ).toBe('passwd');
    expect(
      deriveDownloadFileName({
        contentDisposition: 'attachment; filename="bad\u0001name.txt"',
        url: null,
        status: 200,
      }),
    ).toBe('badname.txt');
  });
});
