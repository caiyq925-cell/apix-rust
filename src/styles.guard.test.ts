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
    expect(darkBlock).toContain('--apix-color-bg-canvas: #111419;');
    expect(darkBlock).toContain('--apix-color-text-primary: #edf1f7;');

    const darkAccent = blockAfter(
      tokensCss,
      '.apix-app,\n.apix-app[data-theme="dark"]',
      tokensCss.indexOf('§9.4 暗色主题 Token — 边框、强调、焦点环、阴影'),
    );
    expect(darkAccent).toContain('--apix-color-accent-default: #8091f4;');
    expect(darkAccent).toContain('--apix-color-border-focus: #a9b8ff;');

    const darkStatus = blockAfter(
      tokensCss,
      '.apix-app,\n.apix-app[data-theme="dark"]',
      tokensCss.indexOf('§9.4 暗色主题 Token — 状态、方法、代码'),
    );
    expect(darkStatus).toContain('--apix-color-status-success: #68c995;');
    expect(darkStatus).toContain('--apix-color-status-danger: #eb858b;');
    expect(darkStatus).toContain('--apix-color-status-danger-solid: #c24752;');
    expect(darkStatus).toContain('--apix-color-method-get: #75cda3;');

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
