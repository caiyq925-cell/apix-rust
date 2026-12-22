import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const root = process.cwd();
const tokensCss = readFileSync(resolve(root, 'src', 'tokens.css'), 'utf8');
const stylesCss = readFileSync(resolve(root, 'src', 'styles.css'), 'utf8');
const appSource = readFileSync(resolve(root, 'src', 'App.tsx'), 'utf8');
const toastsSource = readFileSync(resolve(root, 'src', 'Toasts.tsx'), 'utf8');

function stripComments(css: string): string {
  return css.replace(/\/\*[\s\S]*?\*\//g, '');
}

function blockAfter(css: string, selector: string, fromIndex = 0): string {
  const selectorIndex = css.indexOf(selector, fromIndex);
  if (selectorIndex < 0) throw new Error(`missing selector: ${selector}`);
  const open = css.indexOf('{', selectorIndex + selector.length);
  if (open < 0) throw new Error(`missing block for: ${selector}`);
  let depth = 0;
  for (let index = open; index < css.length; index += 1) {
    const char = css[index];
    if (char === '{') depth += 1;
    if (char === '}') {
      depth -= 1;
      if (depth === 0) return css.slice(open + 1, index);
    }
  }
  throw new Error(`unterminated block for: ${selector}`);
}

describe('M0-004 visual token guard', () => {
  it('defines canonical dark/light token values and a system light mapping', () => {
    const darkBlock = blockAfter(
      tokensCss,
      '.apix-app,\n.apix-app[data-theme="dark"]',
      tokensCss.indexOf('§9.4 暗色主题 Token — 背景、文字'),
    );
    expect(darkBlock).toContain('color-scheme: dark;');
    // v2.0 Dracula dark re-baseline (05 §13); light/system below remain Graphite v1.0.
    expect(darkBlock).toContain('--apix-color-bg-canvas: #21222c;');
    expect(darkBlock).toContain('--apix-color-bg-surface: #282a36;');
    expect(darkBlock).toContain('--apix-color-text-primary: #f8f8f2;');
    expect(darkBlock).toContain('--apix-color-text-muted: #a8b0cc;');

    const darkAccent = blockAfter(
      tokensCss,
      '.apix-app,\n.apix-app[data-theme="dark"]',
      tokensCss.indexOf('§9.4 暗色主题 Token — 边框、强调、焦点环、阴影'),
    );
    expect(darkAccent).toContain('--apix-color-accent-default: #bd93f9;');
    expect(darkAccent).toContain('--apix-color-border-focus: #bd93f9;');
    expect(darkAccent).toContain('--apix-color-border-control: #8291bd;');
    expect(darkAccent).toContain('--apix-color-focus-ring: rgba(189, 147, 249, 0.28);');

    const darkStatus = blockAfter(
      tokensCss,
      '.apix-app,\n.apix-app[data-theme="dark"]',
      tokensCss.indexOf('§9.4 暗色主题 Token — 状态、方法、代码'),
    );
    expect(darkStatus).toContain('--apix-color-status-success: #50fa7b;');
    expect(darkStatus).toContain('--apix-color-status-danger: #ff7a7a;');
    expect(darkStatus).toContain('--apix-color-status-danger-solid: #c93f50;');
    expect(darkStatus).toContain('--apix-color-status-info: #8ce9fd;');
    expect(darkStatus).toContain('--apix-color-method-get: #50fa7b;');
    // v2.0 Dracula (05 §13): PATCH purple / HEAD yellow / OPTIONS comment; JSON cyan/yellow/purple/pink.
    expect(darkStatus).toContain('--apix-color-method-patch: #bd93f9;');
    expect(darkStatus).toContain('--apix-color-method-head: #f1fa8c;');
    expect(darkStatus).toContain('--apix-color-method-options: #a8b0cc;');
    expect(darkStatus).toContain('--apix-color-code-key: #8ce9fd;');
    expect(darkStatus).toContain('--apix-color-code-string: #f1fa8c;');
    expect(darkStatus).toContain('--apix-color-code-number: #bd93f9;');
    expect(darkStatus).toContain('--apix-color-code-boolean: #ff79c6;');
    expect(darkStatus).toContain('--apix-color-code-null: #a8b0cc;');

    const lightIndex = tokensCss.indexOf('§9.5 明色主题 Token — 背景、文字');
    const lightBlock = blockAfter(tokensCss, '.apix-app[data-theme="light"]', lightIndex);
    expect(lightBlock).toContain('color-scheme: light;');
    expect(lightBlock).toContain('--apix-color-bg-canvas: #f4f6f9;');
    expect(lightBlock).toContain('--apix-color-text-primary: #17202b;');

    const lightAccent = blockAfter(
      tokensCss,
      '.apix-app[data-theme="light"]',
      tokensCss.indexOf('§9.5 明色主题 Token — 边框、强调、焦点环、阴影'),
    );
    expect(lightAccent).toContain('--apix-color-accent-default: #475dcf;');
    expect(lightAccent).toContain('--apix-color-border-focus: #475dcf;');

    const lightStatus = blockAfter(
      tokensCss,
      '.apix-app[data-theme="light"]',
      tokensCss.indexOf('§9.5 明色主题 Token — 状态、方法、代码'),
    );
    expect(lightStatus).toContain('--apix-color-status-success: #16795a;');
    expect(lightStatus).toContain('--apix-color-status-danger: #b43c4a;');
    expect(lightStatus).toContain('--apix-color-method-get: #16795a;');
    expect(lightStatus).toContain('--apix-color-method-patch: #7a3dbb;');
    expect(lightStatus).toContain('--apix-color-method-head: #37697b;');
    expect(lightStatus).toContain('--apix-color-method-options: #5b6575;');
    expect(lightStatus).toContain('--apix-color-code-boolean: #7a3dbb;');
    expect(lightStatus).toContain('--apix-color-code-null: #647184;');

    const mediaIndex = tokensCss.indexOf('@media (prefers-color-scheme: light)');
    expect(mediaIndex).toBeGreaterThan(-1);
    const systemBlock = blockAfter(tokensCss, '.apix-app[data-theme="system"]', mediaIndex);
    expect(systemBlock).toContain('color-scheme: light;');
    expect(systemBlock).toContain('--apix-color-bg-canvas: #f4f6f9;');
    expect(systemBlock).toContain('--apix-color-bg-surface: #ffffff;');
    expect(systemBlock).toContain('--apix-color-text-primary: #17202b;');
    expect(systemBlock).toContain('--apix-color-accent-default: #475dcf;');
    expect(systemBlock).toContain('--apix-color-status-success: #16795a;');
    expect(systemBlock).toContain('--apix-color-status-danger: #b43c4a;');
    expect(systemBlock).toContain('--apix-color-focus-ring: rgba(71, 93, 207, 0.22);');
    expect(systemBlock).toContain('--apix-color-method-patch: #7a3dbb;');
    expect(systemBlock).toContain('--apix-color-code-null: #647184;');
    expect(tokensCss).toContain('--apix-size-control-xs: 24px;');
    expect(tokensCss).toContain('--apix-color-code-punctuation: var(--apix-color-text-muted);');
  });

  it('imports tokens.css and consumes key shell and status tokens in styles.css', () => {
    expect(stylesCss.trimStart().startsWith('@import "./tokens.css";')).toBe(true);
    for (const token of [
      '--apix-size-titlebar',
      '--apix-size-rail',
      '--apix-size-sidebar',
      '--apix-size-sidebar-min',
      '--apix-size-tab',
      '--apix-size-statusbar',
      '--apix-button-height',
      '--apix-input-height',
      '--apix-size-row-md',
      '--apix-radius-full',
      '--apix-shadow-popover',
      '--apix-color-bg-raised',
      '--apix-color-bg-panel',
      '--apix-color-bg-surface',
      '--apix-color-bg-code',
      '--apix-color-status-success',
      '--apix-color-status-danger',
      '--apix-color-border-focus',
      '--apix-color-focus-ring',
      '--apix-color-method-patch',
      '--apix-color-method-head',
      '--apix-color-method-options',
      '--apix-color-code-null',
      '--apix-color-code-punctuation',
      '--apix-size-control-xs',
    ]) {
      expect(stylesCss).toContain(`var(${token})`);
    }
    expect(stylesCss).not.toMatch(
      /--(surface|surface-raised|surface-muted|surface-hover|border|text|muted|accent|accent-background|danger|good)\s*:/,
    );
  });

  it('has no raw colors, font sizes, radii or literal shadows outside tokens.css', () => {
    const css = stripComments(stylesCss);
    expect(css).not.toMatch(/#(?:[0-9a-fA-F]{3}|[0-9a-fA-F]{4}|[0-9a-fA-F]{6}|[0-9a-fA-F]{8})\b/);
    expect(css).not.toMatch(/\brgba?\(/);

    const fontSizes = [...css.matchAll(/font-size:\s*([^;]+);/g)].map((match) => match[1].trim());
    for (const value of fontSizes) {
      expect(value).toMatch(/^var\(--apix-font-size-\d+\)$/);
    }

    const lineHeights = [...css.matchAll(/line-height:\s*([^;]+);/g)].map((match) =>
      match[1].trim(),
    );
    for (const value of lineHeights) {
      expect(value).toMatch(/^var\(--apix-line-height-\d+\)$/);
    }

    const radii = [...css.matchAll(/border-radius:\s*([^;]+);/g)].map((match) => match[1].trim());
    expect(radii.length).toBeGreaterThan(0);
    for (const value of radii) {
      expect(value).toMatch(
        /^var\(--apix-(radius-(none|xs|sm|md|lg|xl|full)|input-radius|button-radius|menu-radius)\)$/,
      );
    }

    const shadows = [...css.matchAll(/box-shadow:\s*([^;]+);/g)].map((match) => match[1].trim());
    expect(shadows.length).toBeGreaterThan(0);
    const allowedShadow = [
      /^var\(--apix-shadow-(menu|popover|modal)\)$/,
      /^0 0 0 var\(--apix-border-width-focus\) var\(--apix-color-focus-(ring|danger)\)$/,
      /^inset var\(--apix-border-width-focus\) 0 0 0 var\(--apix-color-accent-default\)$/,
      /^inset 0 calc\(-1 \* var\(--apix-border-width-default\)\) 0 0\s+var\(--apix-color-border-default\)$/,
    ];
    for (const value of shadows) {
      expect(allowedShadow.some((pattern) => pattern.test(value))).toBe(true);
    }
  });

  it('removes legacy inline notice classes and mounts the token root class', () => {
    expect(stylesCss).not.toMatch(
      /\.(notice|error-banner|info-banner|warn-banner|field-error-banner|field-errors|conflict-confirm|error-text)\b/,
    );
    const legacyInline =
      /\b(notice|error-banner|info-banner|warn-banner|field-error-banner|field-errors|conflict-confirm)\b/;
    expect(appSource).not.toMatch(legacyInline);
    expect(toastsSource).not.toMatch(legacyInline);
    expect(appSource).toContain('className="app apix-app"');
    expect(appSource).toContain('data-theme={theme}');
  });
});
