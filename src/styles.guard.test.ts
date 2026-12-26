import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const root = process.cwd();
const tokensCss = readFileSync(resolve(root, 'src', 'tokens.css'), 'utf8');
const stylesCss = readFileSync(resolve(root, 'src', 'styles.css'), 'utf8');
const featureCssPaths = [
  'src/features/variables/variables.css',
  'src/features/variables/variables-focus.css',
  'src/features/examples/examples.css',
  'src/features/network/network.css',
  'src/features/auth/auth.css',
  'src/features/importExport/importExport.css',
  'src/features/collections/collectionSearch.css',
  'src/features/collections/endpointEditor.css',
  'src/features/tabs/tabs.css',
];
const nestedCssPaths = [
  'src/features/collections/datamodelEditor.css',
  'src/features/collections/responseMapEditor.css',
  'src/features/collections/responseValidation.css',
];
const featureCss = [...featureCssPaths, ...nestedCssPaths]
  .map((file) => readFileSync(resolve(root, file), 'utf8'))
  .join('\n');
const allStylesCss = `${stylesCss}\n${featureCss}`;
const featureSources = [
  'src/features/variables/VariablesArea.tsx',
  'src/features/variables/VariablesPanel.tsx',
  'src/features/variables/PlainScopePane.tsx',
  'src/features/variables/PlainVariableEditor.tsx',
  'src/features/variables/EffectiveVariablesSummary.tsx',
  'src/features/variables/useVariablesController.ts',
  'src/features/variables/useCollectionVariables.ts',
  'src/features/variables/useGlobalsVariables.ts',
  'src/features/variables/useUnresolvedFocus.ts',
  'src/features/variables/collectionScope.ts',
  'src/features/variables/model.ts',
  'src/features/toast/confirmation.ts',
  'src/features/toast/fieldErrors.ts',
  'src/features/collections/treeModel.ts',
  'src/features/collections/treeKeyboard.ts',
  'src/features/collections/collectionSearch.ts',
  'src/features/collections/useCollectionSearch.ts',
  'src/features/collections/CollectionSearchBar.tsx',
  'src/features/collections/CollectionSearchResults.tsx',
  'src/features/collections/CollectionSidebarActions.tsx',
  'src/features/collections/messages.ts',
  'src/features/collections/index.ts',
  'src/features/collections/EndpointEditor.tsx',
  'src/features/collections/EndpointOperationPanel.tsx',
  'src/features/collections/EndpointBodyEditor.tsx',
  'src/features/collections/EndpointAuthPanel.tsx',
  'src/features/collections/EndpointVariablesPanel.tsx',
  'src/features/collections/EndpointScriptsPanel.tsx',
  'src/features/collections/EndpointExecutionPanel.tsx',
  'src/features/collections/EndpointMetadataPanel.tsx',
  'src/features/collections/EndpointTreeSection.tsx',
  'src/features/collections/EndpointTreeMenu.tsx',
  'src/features/collections/EndpointTreeNodes.tsx',
  'src/features/collections/EndpointConfirmToast.tsx',
  'src/features/collections/EndpointPlaceholder.tsx',
  'src/features/collections/EndpointResponseValidationPanel.tsx',
  'src/features/collections/responseValidationModel.ts',
  'src/features/collections/RequestAuthTabSlot.tsx',
  'src/features/collections/useEndpointTabs.ts',
  'src/features/collections/useEndpointEditorSessions.ts',
  'src/features/collections/endpointEditorModel.ts',
  'src/features/environment/EnvironmentVariableEditor.tsx',
  'src/components/KeyValueEditor.tsx',
  'src/features/network/NetworkArea.tsx',
  'src/features/network/NetworkPanel.tsx',
  'src/features/network/NetworkSettingsFields.tsx',
  'src/features/network/NetworkCertificateControls.tsx',
  'src/features/network/NetworkCookieList.tsx',
  'src/features/network/NetworkRequestTab.tsx',
  'src/features/network/useNetworkController.ts',
  'src/features/network/useNetworkStore.ts',
  'src/features/network/NetworkProxyCookieFields.tsx',
  'src/features/network/networkModel.ts',
  'src/features/auth/AuthPanel.tsx',
  'src/features/auth/AuthItem.tsx',
  'src/features/auth/AuthFields.tsx',
  'src/features/auth/NodeAuthDialog.tsx',
  'src/features/auth/RequestAuthControl.tsx',
  'src/features/auth/RequestAuthStatus.tsx',
  'src/features/auth/useAuthController.ts',
  'src/features/auth/authModel.ts',
  'src/features/importExport/ImportExportArea.tsx',
  'src/features/importExport/ImportExportPanel.tsx',
  'src/features/importExport/ImportPlanPreview.tsx',
  'src/features/importExport/ImportExportResult.tsx',
  'src/features/importExport/useImportExportController.ts',
  'src/features/importExport/importExportModel.ts',
  'src/features/importExport/messages.ts',
  'src/features/toast/errorMapping.ts',
  'src/features/tabs/RequestTabs.tsx',
  'src/features/tabs/tabModel.ts',
  'src/features/tabs/tabExecutionModel.ts',
  'src/features/tabs/tabNotifications.ts',
  'src/features/tabs/tabWorkspaceSummary.ts',
  'src/features/tabs/tabRefreshModel.ts',
  'src/features/tabs/useTabCancel.ts',
  'src/features/tabs/useTabWorkspaceRefresh.ts',
  'src/features/tabs/types.ts',
  'src/features/tabs/useTabConfirm.ts',
  'src/features/tabs/useTabExecution.ts',
  'src/features/tabs/useTabSave.ts',
  'src/features/tabs/useTabsController.ts',
  'src/features/tabs/useTabSetters.ts',
  'src/features/tabs/useTabFileOrigin.ts',
  'src/features/tabs/useTabQueries.ts',
  'src/features/tabs/messages.ts',
  'src/features/tabs/index.ts',
]
  .map((file) => readFileSync(resolve(root, file), 'utf8'))
  .join('\n');
const appSource = readFileSync(resolve(root, 'src', 'App.tsx'), 'utf8');
const workbenchSource = readFileSync(resolve(root, 'src', 'workbench.ts'), 'utf8');
const toastsSource = readFileSync(resolve(root, 'src', 'Toasts.tsx'), 'utf8');
const tauriSource = readFileSync(resolve(root, 'src-tauri', 'src', 'lib.rs'), 'utf8');
const tauriConfig = JSON.parse(
  readFileSync(resolve(root, 'src-tauri', 'tauri.conf.json'), 'utf8'),
) as { app: { windows: Array<{ minWidth?: number; minHeight?: number }> } };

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

describe('Route A visual token guard', () => {
  it('defines canonical Route A dark/light token values and a system light mapping', () => {
    const darkBlock = blockAfter(
      tokensCss,
      '.apix-app,\n.apix-app[data-theme="dark"]',
      tokensCss.indexOf('§9.4 暗色主题 Token — 背景、文字'),
    );
    expect(darkBlock).toContain('color-scheme: dark;');
    // Route A dark primitives: cold charcoal + titanium white + electric cyan.
    expect(darkBlock).toContain('--bg-app: #0d0e11;');
    expect(darkBlock).toContain('--bg-sidebar: #131418;');
    expect(darkBlock).toContain('--bg-surface: #18191e;');
    expect(darkBlock).toContain('--bg-elevated: #202228;');
    expect(darkBlock).toContain('--brand-accent: #06b6d4;');
    expect(darkBlock).toContain('--brand-accent-glow: #22d3ee;');
    expect(darkBlock).toContain('--border-focus: rgba(6, 182, 212, 0.45);');
    expect(darkBlock).toContain('--text-primary: #f4f4f5;');
    expect(darkBlock).toContain('--text-secondary: #a1a1aa;');
    expect(darkBlock).toContain('--text-muted: #52525b;');
    expect(darkBlock).toContain('--color-method-get: #10b981;');
    expect(darkBlock).toContain('--color-method-post: #f59e0b;');
    expect(darkBlock).toContain('--color-method-delete: #ef4444;');
    expect(darkBlock).toContain('--color-status-ok: #10b981;');
    expect(darkBlock).toContain('--apix-color-bg-canvas: var(--bg-app);');
    expect(darkBlock).toContain('--apix-color-bg-panel: var(--bg-sidebar);');
    expect(darkBlock).toContain('--apix-color-bg-surface: var(--bg-surface);');
    expect(darkBlock).toContain('--apix-color-text-primary: var(--text-primary);');
    expect(darkBlock).toContain('--apix-color-text-muted: var(--text-muted);');

    const darkAccent = blockAfter(
      tokensCss,
      '.apix-app,\n.apix-app[data-theme="dark"]',
      tokensCss.indexOf('§9.4 暗色主题 Token — 边框、强调、焦点环、1px 微光阴影'),
    );
    expect(darkAccent).toContain('--apix-color-accent-default: var(--brand-accent);');
    expect(darkAccent).toContain('--apix-color-border-focus: var(--border-focus);');
    expect(darkAccent).toContain('--apix-color-border-control: var(--border-medium);');
    expect(darkAccent).toContain('--apix-color-focus-ring: rgba(6, 182, 212, 0.28);');
    // Crisp 1px hairlines instead of blurred drop shadows.
    expect(darkAccent).toContain(
      '--apix-theme-shadow-popover: 0 0 0 1px rgba(255, 255, 255, 0.14);',
    );
    expect(darkAccent).not.toMatch(/\d+px\s+\d+px/);

    const darkStatus = blockAfter(
      tokensCss,
      '.apix-app,\n.apix-app[data-theme="dark"]',
      tokensCss.indexOf('§9.4 暗色主题 Token — 状态、方法、代码'),
    );
    expect(darkStatus).toContain('--apix-color-status-success: var(--color-status-ok);');
    expect(darkStatus).toContain('--apix-color-status-danger: #ef4444;');
    expect(darkStatus).toContain('--apix-color-status-danger-solid: #dc2626;');
    expect(darkStatus).toContain('--apix-color-status-info: #22d3ee;');
    expect(darkStatus).toContain('--apix-color-method-get: var(--color-method-get);');
    expect(darkStatus).toContain('--apix-color-method-delete: var(--color-method-delete);');
    expect(darkStatus).toContain('--apix-color-method-patch: #f472b6;');
    expect(darkStatus).toContain('--apix-color-method-head: #facc15;');
    expect(darkStatus).toContain('--apix-color-method-options: #71717a;');
    expect(darkStatus).toContain('--apix-color-code-key: #22d3ee;');
    expect(darkStatus).toContain('--apix-color-code-string: #fcd34d;');
    expect(darkStatus).toContain('--apix-color-code-number: #60a5fa;');
    expect(darkStatus).toContain('--apix-color-code-boolean: #34d399;');
    expect(darkStatus).toContain('--apix-color-code-null: #a1a1aa;');

    const lightIndex = tokensCss.indexOf('§9.5 明色主题 Token — 背景、文字');
    const lightBlock = blockAfter(tokensCss, '.apix-app[data-theme="light"]', lightIndex);
    expect(lightBlock).toContain('color-scheme: light;');
    expect(lightBlock).toContain('--bg-app: #f4f5f7;');
    expect(lightBlock).toContain('--brand-accent: #0e7490;');
    expect(lightBlock).toContain('--apix-color-bg-canvas: var(--bg-app);');
    expect(lightBlock).toContain('--apix-color-text-primary: var(--text-primary);');
    expect(lightBlock).toContain('--text-primary: #111827;');

    const lightAccent = blockAfter(
      tokensCss,
      '.apix-app[data-theme="light"]',
      tokensCss.indexOf('§9.5 明色主题 Token — 边框、强调、焦点环、1px 微光阴影'),
    );
    expect(lightAccent).toContain('--apix-color-accent-default: var(--brand-accent);');
    expect(lightAccent).toContain('--apix-color-border-focus: var(--border-focus);');
    expect(lightAccent).toContain('--apix-theme-shadow-popover: 0 0 0 1px rgba(17, 24, 39, 0.12);');

    const lightStatus = blockAfter(
      tokensCss,
      '.apix-app[data-theme="light"]',
      tokensCss.indexOf('§9.5 明色主题 Token — 状态、方法、代码'),
    );
    expect(lightStatus).toContain('--apix-color-status-success: var(--color-status-ok);');
    expect(lightStatus).toContain('--apix-color-status-danger: #b91c1c;');
    expect(lightStatus).toContain('--apix-color-method-get: var(--color-method-get);');
    expect(lightStatus).toContain('--apix-color-method-patch: #be185d;');
    expect(lightStatus).toContain('--apix-color-method-head: #a16207;');
    expect(lightStatus).toContain('--apix-color-method-options: #4b5563;');
    expect(lightStatus).toContain('--apix-color-code-boolean: #047857;');
    expect(lightStatus).toContain('--apix-color-code-null: #6b7280;');

    const mediaIndex = tokensCss.indexOf('@media (prefers-color-scheme: light)');
    expect(mediaIndex).toBeGreaterThan(-1);
    const systemBlock = blockAfter(tokensCss, '.apix-app[data-theme="system"]', mediaIndex);
    expect(systemBlock).toContain('color-scheme: light;');
    expect(systemBlock).toContain('--bg-app: #f4f5f7;');
    expect(systemBlock).toContain('--apix-color-bg-canvas: var(--bg-app);');
    expect(systemBlock).toContain('--apix-color-bg-surface: var(--bg-surface);');
    expect(systemBlock).toContain('--apix-color-text-primary: var(--text-primary);');
    expect(systemBlock).toContain('--apix-color-accent-default: var(--brand-accent);');
    expect(systemBlock).toContain('--apix-color-status-success: var(--color-status-ok);');
    expect(systemBlock).toContain('--apix-color-status-danger: #b91c1c;');
    expect(systemBlock).toContain('--apix-color-focus-ring: rgba(6, 182, 212, 0.22);');
    expect(systemBlock).toContain('--apix-color-method-patch: #be185d;');
    expect(systemBlock).toContain('--apix-color-code-null: #6b7280;');
    expect(tokensCss).toContain('--radius-xs: 2px;');
    expect(tokensCss).toContain('--radius-sm: 4px;');
    expect(tokensCss).toContain('--radius-md: 6px;');
    expect(tokensCss).toContain('--apix-size-control-xs: 24px;');
    expect(tokensCss).toContain('--apix-color-code-punctuation: var(--apix-color-text-muted);');
    expect(stripComments(tokensCss)).not.toContain('9999px');
    expect(stripComments(tokensCss)).not.toContain('--apix-radius-full');
    expect(tokensCss).not.toMatch(/\d+px\s+\d+px\s+\d+px\s+rgba\(/);
  });

  it('imports tokens.css and consumes key shell and status tokens in styles.css', () => {
    expect(stylesCss.trimStart().startsWith('@import "./tokens.css";')).toBe(true);
    for (const layer of featureCssPaths) {
      expect(stylesCss).toContain(`@import "./${layer.replace(/^src\//, '')}";`);
    }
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
      '--apix-radius-xs',
      '--apix-color-bg-canvas',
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
    const css = stripComments(allStylesCss);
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
        /^var\(--(apix-)?(radius-(none|xs|sm|md|lg|xl|circle)|input-radius|button-radius|menu-radius)\)$/,
      );
    }

    const shadows = [...css.matchAll(/box-shadow:\s*([^;]+);/g)].map((match) => match[1].trim());
    expect(shadows.length).toBeGreaterThan(0);
    const allowedShadow = [
      /^var\(--apix-shadow-(menu|popover|modal)\)$/,
      /^0 0 0 var\(--apix-border-width-focus\) var\(--apix-color-focus-(ring|danger)\)$/,
      /^inset var\(--apix-border-width-focus\) 0 0 0 var\(--apix-color-(accent-default|text-accent)\)$/,
      /^none$/,
      /^inset 0 calc\(-1 \* var\(--apix-border-width-default\)\) 0 0\s+var\(--apix-color-border-default\)$/,
    ];
    for (const value of shadows) {
      expect(allowedShadow.some((pattern) => pattern.test(value))).toBe(true);
    }
  });

  it('removes legacy inline notice classes and mounts the token root class', () => {
    expect(allStylesCss).not.toMatch(
      /\.(notice|error-banner|info-banner|warn-banner|field-error-banner|field-errors|conflict-confirm|error-text)\b/,
    );
    const legacyInline =
      /\b(notice|error-banner|info-banner|warn-banner|field-error-banner|field-errors|conflict-confirm)\b/;
    expect(appSource).not.toMatch(legacyInline);
    expect(toastsSource).not.toMatch(legacyInline);
    expect(featureSources).not.toMatch(legacyInline);
    expect(appSource).toContain('className="app apix-app"');
    expect(appSource).toContain('data-theme={theme}');
  });

  it('removes pill radii and consumes Route A primitives through semantic tokens', () => {
    const legacyPurpleHexes = [
      ['#a78b', 'fa'],
      ['#8b5c', 'f6'],
      ['#7c3a', 'ed'],
      ['#bd93', 'f9'],
      ['#a77d', 'e8'],
      ['#cfb0', 'fa'],
      ['#f973', '16'],
      ['rgb(167, 139, ', '250)'],
      ['rgb(189, 147, ', '249)'],
    ].map((parts) => parts.join(''));
    for (const legacyHex of legacyPurpleHexes) {
      expect(tokensCss.toLowerCase()).not.toContain(legacyHex);
      expect(allStylesCss.toLowerCase()).not.toContain(legacyHex);
      expect(appSource.toLowerCase()).not.toContain(legacyHex);
      expect(featureSources.toLowerCase()).not.toContain(legacyHex);
    }
    expect(tokensCss).toContain('--apix-font-size-250: 15px;');
    expect(tokensCss).toContain('--apix-font-weight-bold: 700;');
    expect(tokensCss).toContain('--apix-color-accent-border: var(--brand-accent-border);');
    expect(stylesCss).toContain('var(--apix-color-accent-border)');
    expect(stylesCss).toContain('var(--radius-xs)');
    expect(stylesCss).not.toContain('var(--apix-radius-full)');
    expect(stylesCss).not.toMatch(/9999px/);
    expect(stylesCss).not.toMatch(/border-radius:\s*50%/);
    for (const primitive of [
      '--bg-app',
      '--bg-sidebar',
      '--bg-surface',
      '--bg-elevated',
      '--border-subtle',
      '--border-medium',
      '--border-focus',
      '--brand-accent',
      '--brand-accent-glow',
      '--text-primary',
      '--text-secondary',
      '--text-muted',
      '--color-method-get',
      '--color-method-post',
      '--color-method-delete',
      '--color-status-ok',
    ]) {
      expect(tokensCss).toContain(`${primitive}:`);
    }
  });
  it('enforces BUG-001 root containment and forbids automatic window resizing', () => {
    const css = stripComments(stylesCss);
    const rootBlock = blockAfter(css, 'html,\nbody,\n#root');
    expect(rootBlock).toContain('width: 100%;');
    expect(rootBlock).toContain('height: 100%;');
    expect(rootBlock).toContain('min-width: 0;');
    expect(rootBlock).toContain('min-height: 0;');
    expect(rootBlock).toContain('overflow: hidden;');
    expect(rootBlock).not.toMatch(/min-width:\s*[1-9]/);
    expect(rootBlock).not.toMatch(/min-height:\s*[1-9]/);

    const appBlock = blockAfter(css, '.apix-app');
    expect(appBlock).toContain('max-width: 100%;');
    expect(appBlock).toContain('max-height: 100%;');
    expect(appBlock).toContain('overflow: hidden;');

    const resizeApi =
      /\bresizeTo\s*\(|\bsetSize\s*\(|\bsetMinSize\s*\(|LogicalSize|PhysicalSize|innerSize\s*\(\s*\)\s*\.\s*setSize/;
    for (const source of [appSource, workbenchSource, toastsSource, tauriSource, featureSources]) {
      expect(source).not.toMatch(resizeApi);
    }
    const windowConfig = tauriConfig.app.windows[0];
    expect(windowConfig.minWidth).toBe(800);
    expect(windowConfig.minHeight).toBe(600);
  });
});
