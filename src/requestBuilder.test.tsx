import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from './App';
import { desktopClient } from './contract/client';
import {
  type ApiError,
  type EnvironmentListResponse,
  type ExecuteResponse,
  type HistoryItem,
  IPC_CONTRACT_VERSION,
  MAX_BINARY_BODY_BYTES,
  MAX_GRAPHQL_VARIABLES_BYTES,
  MAX_MULTIPART_FILE_BYTES,
  type RequestDefinition,
  type SavedExample,
  type SavedExampleListResponse,
  type SavedExampleRequest,
  type SavedExampleResponse,
  type WorkspaceOpenResponse,
} from './contract/generated';
import { htmlPreviewSrcDoc } from './responseFormat';

vi.mock('./contract/client', () => ({
  desktopClient: {
    healthCheck: vi.fn(),
    workspaceOpen: vi.fn(),
    requestLoad: vi.fn(),
    requestSave: vi.fn(),
    requestExecute: vi.fn(),
    requestCancel: vi.fn(),
    historyList: vi.fn(),
    executionReadBody: vi.fn(),
    environmentList: vi.fn(),
    environmentCreate: vi.fn(),
    environmentUpdate: vi.fn(),
    environmentDelete: vi.fn(),
    environmentSetActive: vi.fn(),
    environmentSetSecret: vi.fn(),
    environmentClearSecret: vi.fn(),
    authList: vi.fn(),
    authCreate: vi.fn(),
    authUpdate: vi.fn(),
    authDelete: vi.fn(),
    authSetSecret: vi.fn(),
    authClearSecret: vi.fn(),
    collectionCreate: vi.fn(),
    collectionUpdate: vi.fn(),
    collectionDelete: vi.fn(),
    folderCreate: vi.fn(),
    folderUpdate: vi.fn(),
    folderDelete: vi.fn(),
    treeMove: vi.fn(),
    requestDelete: vi.fn(),
    exampleList: vi.fn(),
    exampleLoad: vi.fn(),
    exampleSave: vi.fn(),
    exampleDelete: vi.fn(),
  },
  createEventChannel: vi.fn(),
}));

const timestamp = '2026-12-21T00:00:00Z';
const REQUEST_ID = 'req-1';

function apiError(
  code: string,
  message = 'error',
  fieldErrors: ApiError['fieldErrors'] = [],
): ApiError {
  return { code, message, retryable: false, fieldErrors, details: null };
}

function definition(overrides: Partial<RequestDefinition> = {}): RequestDefinition {
  return {
    formatVersion: 1,
    id: REQUEST_ID,
    revision: 'rev-1',
    name: 'Login',
    method: 'GET',
    url: 'http://127.0.0.1:8787/ok',
    query: [],
    headers: [{ key: 'Accept', value: 'application/json', enabled: true }],
    bodyKind: 'none',
    body: '',
    formFields: [],
    preRequestScript: null,
    postResponseScript: null,
    timeoutMs: '30000',
    authRef: null,
    pathParams: [],
    multipartFields: [],
    bodyFileName: null,
    graphqlVariables: '',
    graphqlOperationName: null,
    ...overrides,
    variables: overrides.variables ?? [],
  };
}

const baseDefinition = definition();

const baseWorkspace: WorkspaceOpenResponse = {
  workspaceId: 'ws-1',
  workspaceName: 'Local Workspace',
  formatVersion: 1,
  collections: [
    {
      id: 'col-default',
      name: 'Default',
      revision: 'rev-col-1',
      nodes: [{ kind: 'request', requestId: REQUEST_ID }],
      requestIds: [REQUEST_ID],
    },
  ],
  requests: [
    {
      id: REQUEST_ID,
      name: 'Login',
      method: 'GET',
      url: 'http://127.0.0.1:8787/ok',
      revision: 'rev-1',
    },
  ],
};

const emptyEnvironments: EnvironmentListResponse = {
  environments: [],
  activeEnvironmentId: null,
};

function resetClient() {
  vi.mocked(desktopClient.healthCheck).mockReset().mockResolvedValue({
    status: 'ready',
    contractVersion: IPC_CONTRACT_VERSION,
    timestamp,
  });
  vi.mocked(desktopClient.workspaceOpen).mockReset().mockResolvedValue(baseWorkspace);
  vi.mocked(desktopClient.requestLoad).mockReset().mockResolvedValue(baseDefinition);
  vi.mocked(desktopClient.requestSave)
    .mockReset()
    .mockImplementation(({ draft }) =>
      Promise.resolve(
        definition({
          ...draft,
          id: draft.id ?? REQUEST_ID,
          revision: 'rev-2',
          name: draft.name,
          formatVersion: 1,
        }),
      ),
    );
  vi.mocked(desktopClient.requestExecute).mockReset().mockResolvedValue({ executionId: 'exec-1' });
  vi.mocked(desktopClient.requestCancel).mockReset().mockResolvedValue({
    executionId: 'exec-1',
    outcome: 'requested',
  });
  vi.mocked(desktopClient.historyList)
    .mockReset()
    .mockResolvedValue({ items: [], nextCursor: null });
  vi.mocked(desktopClient.executionReadBody).mockReset();
  vi.mocked(desktopClient.environmentList).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.environmentCreate).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.environmentUpdate).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.environmentDelete).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.environmentSetActive).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.environmentSetSecret).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.environmentClearSecret).mockReset().mockResolvedValue(emptyEnvironments);
  vi.mocked(desktopClient.authList).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.authCreate).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.authUpdate).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.authDelete).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.authSetSecret).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.authClearSecret).mockReset().mockResolvedValue({ authConfigs: [] });
  vi.mocked(desktopClient.collectionCreate).mockReset();
  vi.mocked(desktopClient.collectionUpdate).mockReset();
  vi.mocked(desktopClient.collectionDelete).mockReset();
  vi.mocked(desktopClient.folderCreate).mockReset();
  vi.mocked(desktopClient.folderUpdate).mockReset();
  vi.mocked(desktopClient.folderDelete).mockReset();
  vi.mocked(desktopClient.treeMove).mockReset();
  vi.mocked(desktopClient.requestDelete).mockReset();
  vi.mocked(desktopClient.exampleList)
    .mockReset()
    .mockResolvedValue({ requestId: REQUEST_ID, examples: [] });
  vi.mocked(desktopClient.exampleLoad).mockReset();
  vi.mocked(desktopClient.exampleSave).mockReset();
  vi.mocked(desktopClient.exampleDelete).mockReset();
}

function toastElement(key: string): HTMLElement | null {
  const element = document.querySelector(`.toast[data-toast-key="${key}"]`);
  return element instanceof HTMLElement ? element : null;
}

async function renderLoaded() {
  render(<App />);
  await waitFor(() =>
    expect(document.querySelector('.status-health')?.textContent).toContain('已连接'),
  );
  await waitFor(() =>
    expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(baseDefinition.url),
  );
}

function mockCompletedExecution(options: {
  executionId?: string;
  status?: number;
  preview?: string;
  headers?: { key: string; value: string; enabled: boolean }[];
  durationMs?: string;
  bodySizeBytes?: string;
  truncated?: boolean;
  invalidUtf8?: boolean;
}) {
  const executionId = options.executionId ?? 'exec-1';
  vi.mocked(desktopClient.requestExecute).mockImplementationOnce((_params, onEvent) => {
    const base = { executionId, timestamp };
    onEvent({ ...base, type: 'started', sequence: '1' });
    onEvent({
      ...base,
      type: 'responseMetadata',
      sequence: '2',
      statusCode: options.status ?? 200,
      headers: options.headers ?? [
        { key: 'Content-Type', value: 'application/json', enabled: true },
      ],
    });
    onEvent({
      ...base,
      type: 'preview',
      sequence: '3',
      text: options.preview ?? '{"ok":true}',
      truncated: options.truncated ?? false,
      invalidUtf8: options.invalidUtf8 ?? false,
    });
    onEvent({
      ...base,
      type: 'completed',
      sequence: '4',
      statusCode: options.status ?? 200,
      durationMs: options.durationMs ?? '8',
      bodySizeBytes: options.bodySizeBytes ?? '42',
      previewTruncated: options.truncated ?? false,
      previewInvalidUtf8: options.invalidUtf8 ?? false,
    });
    return Promise.resolve<ExecuteResponse>({ executionId });
  });
}

function fileWithContent(content: Uint8Array, name: string, type: string): File {
  const buffer = content.buffer.slice(
    content.byteOffset,
    content.byteOffset + content.byteLength,
  ) as ArrayBuffer;
  return new File([buffer], name, { type });
}

function selectFile(input: HTMLElement, file: File) {
  Object.defineProperty(input, 'files', { configurable: true, value: [file] });
  fireEvent.change(input);
}

function blobText(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result ?? ''));
    reader.onerror = () => reject(reader.error ?? new Error('read failed'));
    reader.readAsText(blob);
  });
}

describe('V0.1-007 request builder and response workspace', () => {
  beforeEach(() => {
    resetClient();
    Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
    window.localStorage.removeItem('apix.tree.collapsed');
    window.localStorage.removeItem('apix.workbench.splitRatio');
  });

  afterEach(() => {
    cleanup();
    Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
    window.localStorage.removeItem('apix.tree.collapsed');
    window.localStorage.removeItem('apix.workbench.splitRatio');
    vi.restoreAllMocks();
  });

  it('edits path params with placeholder detection and applies Bulk Edit headers', async () => {
    await renderLoaded();
    fireEvent.change(screen.getByLabelText('请求 URL'), {
      target: { value: 'http://127.0.0.1:8787/users/:id/items/{slug}?x=1' },
    });
    fireEvent.click(screen.getByRole('tab', { name: '参数' }));
    await waitFor(() =>
      expect(screen.getByText(/检测到的 Path 参数/).textContent).toContain('id, slug'),
    );
    expect(screen.getByText(/URL 中的占位符缺少启用的 Path 参数/).textContent).toContain(
      'id, slug',
    );
    fireEvent.click(screen.getByRole('button', { name: '添加缺失项' }));
    await waitFor(() => {
      const keys = screen.getAllByLabelText(/Path 参数名/) as HTMLInputElement[];
      expect(keys.map((input) => input.value)).toEqual(['id', 'slug']);
    });
    const values = screen.getAllByLabelText(/Path 参数值/) as HTMLInputElement[];
    fireEvent.change(values[0], { target: { value: 'a/b' } });
    fireEvent.change(values[1], { target: { value: '中文' } });

    fireEvent.click(screen.getByRole('tab', { name: '请求头' }));
    const bulkTrigger = screen.getByRole('button', { name: '批量编辑' });
    fireEvent.click(bulkTrigger);
    const dialog = await screen.findByRole('dialog', { name: '批量编辑请求头' });
    const textarea = within(dialog).getByLabelText('批量编辑') as HTMLTextAreaElement;
    expect(textarea.value).toContain('Accept: application/json');
    await waitFor(() => expect(document.activeElement).toBe(textarea));

    // Invalid line shows localized line error and leaves original headers untouched.
    fireEvent.change(textarea, { target: { value: 'MissingColon\n: empty\nX: 1\u0007X: 2' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '应用' }));
    const alert = await within(dialog).findByRole('alert');
    expect(alert.textContent).toContain('第 1 行：缺少冒号');
    expect(alert.textContent).toContain('第 2 行：请求头名称不能为空');
    expect(alert.textContent).toContain('第 3 行：包含控制字符');
    expect(
      (screen.getAllByLabelText(/请求头名称/) as HTMLInputElement[]).map((i) => i.value),
    ).toEqual(['Accept']);

    // Escape cancels and returns focus to the trigger.
    fireEvent.keyDown(dialog, { key: 'Escape' });
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: '批量编辑请求头' })).toBeNull(),
    );
    expect(document.activeElement).toBe(bulkTrigger);

    // Apply a valid edit preserving order, duplicates, empty value and disabled state.
    fireEvent.click(screen.getByRole('tab', { name: '请求头' }));
    fireEvent.click(screen.getByRole('button', { name: '批量编辑' }));
    const dialog2 = await screen.findByRole('dialog', { name: '批量编辑请求头' });
    const textarea2 = within(dialog2).getByLabelText('批量编辑') as HTMLTextAreaElement;
    fireEvent.change(textarea2, {
      target: {
        value: '// X-Off: no\nX-Dup: one\nX-Dup: two\nX-Empty:\nBlank: value:with:colons',
      },
    });
    fireEvent.click(within(dialog2).getByRole('button', { name: '应用' }));
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: '批量编辑请求头' })).toBeNull(),
    );
    const keys = screen.getAllByLabelText(/请求头名称/) as HTMLInputElement[];
    const headerValues = screen.getAllByLabelText(/请求头值/) as HTMLInputElement[];
    expect(keys.map((input) => input.value)).toEqual([
      'X-Off',
      'X-Dup',
      'X-Dup',
      'X-Empty',
      'Blank',
    ]);
    expect(headerValues.map((input) => input.value)).toEqual([
      'no',
      'one',
      'two',
      '',
      'value:with:colons',
    ]);
    expect(
      (screen.getAllByLabelText(/启用 \d+/) as HTMLInputElement[]).map((i) => i.checked),
    ).toEqual([false, true, true, true, true]);
    expect(screen.getByText('未保存')).toBeTruthy();

    vi.mocked(desktopClient.requestSave).mockClear();
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalled());
    const savedDraft = vi.mocked(desktopClient.requestSave).mock.calls[0][0].draft;
    expect(savedDraft.pathParams).toEqual([
      { key: 'id', value: 'a/b', enabled: true },
      { key: 'slug', value: '中文', enabled: true },
    ]);
    expect(savedDraft.headers.map((h) => [h.key, h.value, h.enabled])).toEqual([
      ['X-Off', 'no', false],
      ['X-Dup', 'one', true],
      ['X-Dup', 'two', true],
      ['X-Empty', '', true],
      ['Blank', 'value:with:colons', true],
    ]);
  }, 20000);

  it('switches all eight body modes without losing drafts, handles binary/multipart files and GraphQL fields', async () => {
    await renderLoaded();
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    const bodyType = screen.getByLabelText('正文类型') as HTMLSelectElement;
    expect(Array.from(bodyType.options).map((option) => option.textContent)).toEqual([
      '无正文',
      'JSON',
      'Text',
      'XML',
      'GraphQL',
      'Form（multipart）',
      'URL Encoded',
      'Binary',
    ]);
    expect(Array.from(bodyType.options).map((option) => option.value)).toEqual([
      'none',
      'json',
      'raw',
      'xml',
      'graphql',
      'formData',
      'formUrlEncoded',
      'binary',
    ]);

    // C1: JSON / Text / XML keep independent session drafts and restore them on switch-back.
    fireEvent.change(bodyType, { target: { value: 'json' } });
    fireEvent.change(screen.getByLabelText('正文内容'), { target: { value: '{"a":1}' } });
    fireEvent.change(bodyType, { target: { value: 'raw' } });
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).toBe('');
    fireEvent.change(screen.getByLabelText('正文内容'), { target: { value: 'plain text' } });
    fireEvent.change(bodyType, { target: { value: 'xml' } });
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).toBe('');
    fireEvent.change(screen.getByLabelText('正文内容'), {
      target: { value: '<root><id>1</id></root>' },
    });
    fireEvent.change(bodyType, { target: { value: 'json' } });
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).toBe('{"a":1}');
    fireEvent.change(bodyType, { target: { value: 'raw' } });
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).toBe('plain text');
    fireEvent.change(bodyType, { target: { value: 'xml' } });
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).toBe(
      '<root><id>1</id></root>',
    );

    // GraphQL query has its own draft; variables/operation name remain on the draft.
    fireEvent.change(bodyType, { target: { value: 'graphql' } });
    expect((screen.getByLabelText('GraphQL Query') as HTMLTextAreaElement).value).toBe('');
    fireEvent.change(screen.getByLabelText('GraphQL Query'), {
      target: { value: 'query Q($id: ID!) { user(id: $id) { id } }' },
    });
    fireEvent.change(screen.getByLabelText('GraphQL Variables (JSON)'), {
      target: { value: '{"id":"1"}' },
    });
    fireEvent.change(screen.getByLabelText('Operation Name'), { target: { value: 'Q' } });
    const oversizedVariables = `{"a":"${'x'.repeat(MAX_GRAPHQL_VARIABLES_BYTES)}"}`;
    fireEvent.change(screen.getByLabelText('GraphQL Variables (JSON)'), {
      target: { value: oversizedVariables },
    });
    await waitFor(() =>
      expect(toastElement('request')?.textContent).toContain('GraphQL Variables 超过 262144 字节'),
    );
    expect((screen.getByLabelText('GraphQL Variables (JSON)') as HTMLTextAreaElement).value).toBe(
      '{"id":"1"}',
    );
    fireEvent.change(bodyType, { target: { value: 'xml' } });
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).toBe(
      '<root><id>1</id></root>',
    );
    fireEvent.change(bodyType, { target: { value: 'json' } });
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).toBe('{"a":1}');
    fireEvent.change(bodyType, { target: { value: 'graphql' } });
    expect((screen.getByLabelText('GraphQL Query') as HTMLTextAreaElement).value).toBe(
      'query Q($id: ID!) { user(id: $id) { id } }',
    );

    // Multipart text + file rows, file clear and local size rejection.
    fireEvent.change(bodyType, { target: { value: 'formData' } });
    expect(screen.queryByLabelText('正文内容')).toBeNull();
    fireEvent.click(screen.getByRole('button', { name: '+ 添加文本字段' }));
    fireEvent.change(screen.getByLabelText('字段名 1'), { target: { value: 'name' } });
    fireEvent.change(screen.getByLabelText('文本值 1'), { target: { value: 'apix {{var}}' } });
    fireEvent.click(screen.getByRole('button', { name: '+ 添加文件字段' }));
    fireEvent.change(screen.getByLabelText('字段名 2'), { target: { value: 'file' } });
    const multipartFileInput = screen.getByLabelText('选择文件 2') as HTMLInputElement;
    const tooBigFile = new File([new Uint8Array(MAX_MULTIPART_FILE_BYTES + 1)], 'big.bin', {
      type: 'application/octet-stream',
    });
    selectFile(multipartFileInput, tooBigFile);
    await waitFor(() =>
      expect(toastElement('request')?.textContent).toContain('文件超过 2 MiB 上限'),
    );
    expect(screen.queryByText(/big\.bin/)).toBeNull();
    const smallFile = fileWithContent(new Uint8Array([104, 105]), 'hello.txt', 'text/plain');
    selectFile(multipartFileInput, smallFile);
    await waitFor(() => expect(screen.getByText(/hello\.txt · text\/plain · 2 B/)).toBeTruthy());
    fireEvent.click(screen.getByRole('button', { name: '清除文件 2' }));
    await waitFor(() => expect(screen.getByText('未选择文件')).toBeTruthy());
    selectFile(multipartFileInput, smallFile);
    await waitFor(() => expect(screen.getByText(/hello\.txt/)).toBeTruthy());

    // Binary file selection + clear + size limit.
    fireEvent.change(bodyType, { target: { value: 'binary' } });
    const binaryInput = screen.getByLabelText('选择二进制文件') as HTMLInputElement;
    fireEvent.change(binaryInput, {
      target: { files: [new File([new Uint8Array(MAX_BINARY_BODY_BYTES + 1)], 'huge.bin')] },
    });
    await waitFor(() =>
      expect(toastElement('request')?.textContent).toContain('文件超过 2 MiB 上限'),
    );
    const binaryFile = fileWithContent(
      new Uint8Array([0, 1, 255]),
      'payload.bin',
      'application/octet-stream',
    );
    fireEvent.change(binaryInput, { target: { files: [binaryFile] } });
    await waitFor(() => expect(screen.getByText(/payload\.bin · 大小: 3 B/)).toBeTruthy());

    // Binary Base64 is isolated from text modes and restored only when switching back.
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'json' } });
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).toBe('{"a":1}');
    expect((screen.getByLabelText('正文内容') as HTMLTextAreaElement).value).not.toContain('AAH/');
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'binary' } });
    expect(screen.getByText(/payload\.bin/)).toBeTruthy();
    fireEvent.click(screen.getByRole('button', { name: '清除文件' }));
    await waitFor(() => expect(screen.getByText('未选择文件')).toBeTruthy());

    // Switching back preserves GraphQL fields and keeps hidden binary metadata out of wire body.
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'graphql' } });
    expect((screen.getByLabelText('GraphQL Query') as HTMLTextAreaElement).value).toBe(
      'query Q($id: ID!) { user(id: $id) { id } }',
    );
    expect((screen.getByLabelText('GraphQL Variables (JSON)') as HTMLTextAreaElement).value).toBe(
      '{"id":"1"}',
    );
    expect((screen.getByLabelText('Operation Name') as HTMLInputElement).value).toBe('Q');

    // URL Encoded keeps the existing formFields editor.
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'formUrlEncoded' } });
    expect(screen.getByRole('button', { name: '添加字段' })).toBeTruthy();

    // Save payload carries new fields for the last mode and preserves GraphQL values.
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'graphql' } });
    vi.mocked(desktopClient.requestSave).mockClear();
    fireEvent.click(screen.getByRole('button', { name: '保存' }));
    await waitFor(() => expect(desktopClient.requestSave).toHaveBeenCalled());
    const savedDraft = vi.mocked(desktopClient.requestSave).mock.calls[0][0].draft;
    expect(savedDraft.bodyKind).toBe('graphql');
    expect(savedDraft.body).toBe('query Q($id: ID!) { user(id: $id) { id } }');
    expect(savedDraft.graphqlVariables).toBe('{"id":"1"}');
    expect(savedDraft.graphqlOperationName).toBe('Q');
    expect(savedDraft.multipartFields).toHaveLength(2);
    expect(savedDraft.multipartFields?.[1]?.fileName).toBe('hello.txt');
    expect(savedDraft.bodyFileName).toBeNull();

    // Execute also receives only the active mode's body.
    vi.mocked(desktopClient.requestExecute).mockClear();
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() => expect(desktopClient.requestExecute).toHaveBeenCalled());
    const executedDraft = vi.mocked(desktopClient.requestExecute).mock.calls[0][0].draft;
    expect(executedDraft.bodyKind).toBe('graphql');
    expect(executedDraft.body).toBe('query Q($id: ID!) { user(id: $id) { id } }');
    expect(executedDraft.bodyFileName).toBeNull();
  }, 20000);

  it('renders sandboxed HTML preview, search, filter and wrap with reset guards', async () => {
    const scrollIntoView = vi.fn();
    Object.defineProperty(HTMLElement.prototype, 'scrollIntoView', {
      configurable: true,
      value: scrollIntoView,
    });
    await renderLoaded();
    mockCompletedExecution({
      executionId: 'exec-html',
      status: 200,
      preview:
        '<html><body><h1>Hello</h1><script>window.hacked=1</script><img src="https://evil.test/x.png"></body></html>',
      headers: [{ key: 'Content-Type', value: 'text/html; charset=utf-8', enabled: true }],
      truncated: true,
      invalidUtf8: true,
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-execution-phase')).toBe(
        'completed',
      ),
    );
    const previewButton = screen.getByRole('button', { name: '预览' });
    expect(previewButton.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(previewButton);
    await waitFor(() => expect(document.querySelector('iframe')).not.toBeNull());
    const frame = document.querySelector('iframe') as HTMLIFrameElement;
    expect(frame.getAttribute('sandbox')).toBe('');
    expect(frame.getAttribute('sandbox')).not.toContain('allow-scripts');
    expect(frame.getAttribute('sandbox')).not.toContain('allow-same-origin');
    const srcDoc = frame.getAttribute('srcdoc') ?? '';
    expect(srcDoc).toContain('Content-Security-Policy');
    expect(srcDoc).toContain("default-src 'none'");
    expect(srcDoc).toContain("script-src 'none'");
    expect(srcDoc).toContain("form-action 'none'");
    expect(srcDoc).toContain('<h1>Hello</h1>');
    expect(frame.getAttribute('sandbox')).toBe('');
    const sanitizedPreview = htmlPreviewSrcDoc(
      '<meta http-equiv="refresh" content="0;url=https://evil.test/refresh"><base href="https://evil.test/"><iframe src="https://evil.test/frame">x</iframe><h1>Safe</h1>',
    );
    expect(sanitizedPreview).not.toContain('http-equiv="refresh"');
    expect(sanitizedPreview).not.toContain('<base');
    expect(sanitizedPreview).not.toContain('<iframe');
    expect(screen.getByText(/预览在禁用脚本、表单与外部请求的沙箱中渲染/)).toBeTruthy();
    expect(screen.getByText('正文预览已截断')).toBeTruthy();
    expect(screen.getByText('正文包含非法 UTF-8 替换字符')).toBeTruthy();
    expect((screen.getByLabelText('搜索正文') as HTMLInputElement).disabled).toBe(true);
    expect((screen.getByLabelText('过滤行') as HTMLInputElement).disabled).toBe(true);

    // Non-HTML plain response: no Preview toggle; search/filter/wrap and empty-state.
    mockCompletedExecution({
      executionId: 'exec-text',
      status: 200,
      preview: 'alpha\nbeta\nalpha gamma\nALPHA',
      headers: [{ key: 'Content-Type', value: 'text/plain', enabled: true }],
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-execution-id')).toBe(
        'exec-text',
      ),
    );
    expect(screen.queryByRole('button', { name: '预览' })).toBeNull();
    expect(screen.getByText('仅 text/html 或 application/xhtml+xml 响应提供预览')).toBeTruthy();
    expect(screen.queryByRole('button', { name: '原文' })).toBeNull();

    const search = screen.getByLabelText('搜索正文') as HTMLInputElement;
    const marks = () =>
      Array.from(document.querySelectorAll<HTMLElement>('.response-body mark.response-search-hit'));
    fireEvent.change(search, { target: { value: 'alpha' } });
    await waitFor(() =>
      expect(document.querySelector('.response-search-count')?.textContent).toBe('1 / 3'),
    );
    await waitFor(() => expect(scrollIntoView).toHaveBeenCalled());
    expect(marks()).toHaveLength(3);
    expect(marks().map((mark) => mark.textContent)).toEqual(['alpha', 'alpha', 'ALPHA']);
    expect(marks()[0].classList.contains('is-current')).toBe(true);
    expect(marks()[0].getAttribute('data-search-current')).toBe('true');
    expect(document.querySelector('.response-body')?.getAttribute('data-search-scope')).toBe('all');
    const initialScrollCalls = scrollIntoView.mock.calls.length;
    fireEvent.click(screen.getByRole('button', { name: '下一处' }));
    expect(document.querySelector('.response-search-count')?.textContent).toBe('2 / 3');
    expect(marks()[1].classList.contains('is-current')).toBe(true);
    expect(marks()[1].getAttribute('data-search-current')).toBe('true');
    expect(marks()[0].getAttribute('data-search-current')).toBe('false');
    expect(scrollIntoView.mock.calls.length).toBeGreaterThan(initialScrollCalls);
    fireEvent.click(screen.getByRole('button', { name: '下一处' }));
    expect(document.querySelector('.response-search-count')?.textContent).toBe('3 / 3');
    expect(marks()[2].classList.contains('is-current')).toBe(true);
    fireEvent.click(screen.getByRole('button', { name: '下一处' }));
    expect(document.querySelector('.response-search-count')?.textContent).toBe('1 / 3');
    expect(marks()[0].classList.contains('is-current')).toBe(true);
    fireEvent.click(screen.getByRole('button', { name: '上一处' }));
    expect(document.querySelector('.response-search-count')?.textContent).toBe('3 / 3');
    expect(marks()[2].classList.contains('is-current')).toBe(true);
    fireEvent.click(screen.getByRole('button', { name: '清除搜索' }));
    expect((screen.getByLabelText('搜索正文') as HTMLInputElement).value).toBe('');
    expect(document.querySelector('.response-search-count')?.textContent).toBe('0 / 0');
    expect(marks()).toHaveLength(0);

    const filter = screen.getByLabelText('过滤行') as HTMLInputElement;
    fireEvent.change(filter, { target: { value: 'beta' } });
    await waitFor(() =>
      expect(document.querySelector('.response-filter-count')?.textContent).toContain('1/4'),
    );
    expect(document.querySelector('.response-body')?.textContent).toBe('beta');
    fireEvent.change(filter, { target: { value: 'missing-line' } });
    await waitFor(() => expect(screen.getByText('没有匹配的行')).toBeTruthy());
    fireEvent.change(filter, { target: { value: '' } });
    await waitFor(() =>
      expect(document.querySelector('.response-filter-count')?.textContent).toContain('4/4'),
    );
    const wrap = screen.getByRole('button', { name: '自动换行' });
    expect(wrap.getAttribute('aria-pressed')).toBe('false');
    fireEvent.click(wrap);
    expect(wrap.getAttribute('aria-pressed')).toBe('true');
    expect(document.querySelector('.response-body')?.classList.contains('is-wrapped')).toBe(true);

    // C2: Filter + Search share the visible filtered scope and expose it in the UI.
    fireEvent.change(filter, { target: { value: 'alpha' } });
    await waitFor(() =>
      expect(document.querySelector('.response-filter-count')?.textContent).toContain('3/4'),
    );
    fireEvent.change(search, { target: { value: 'alpha' } });
    await waitFor(() =>
      expect(document.querySelector('.response-search-count')?.textContent).toBe('1 / 3'),
    );
    expect(screen.getByText('仅搜索过滤后的行')).toBeTruthy();
    expect(document.querySelector('.response-body')?.getAttribute('data-search-scope')).toBe(
      'filtered',
    );
    expect(marks()).toHaveLength(3);
    expect(document.querySelector('.response-body')?.textContent).toBe('alpha\nalpha gamma\nALPHA');
    fireEvent.click(screen.getByRole('button', { name: '下一处' }));
    expect(document.querySelector('.response-search-count')?.textContent).toBe('2 / 3');
    expect(marks()[1].classList.contains('is-current')).toBe(true);
    fireEvent.change(filter, { target: { value: 'beta' } });
    await waitFor(() =>
      expect(document.querySelector('.response-search-count')?.textContent).toBe('0 / 0'),
    );
    expect(marks()).toHaveLength(0);
    expect(screen.getByText('仅搜索过滤后的行')).toBeTruthy();
    expect(document.querySelector('.response-body')?.textContent).toBe('beta');
    fireEvent.change(filter, { target: { value: '' } });
    await waitFor(() =>
      expect(document.querySelector('.response-search-count')?.textContent).toBe('1 / 3'),
    );
    expect(marks()).toHaveLength(3);

    // Search/filter reset when response source/execution body changes.
    fireEvent.change(screen.getByLabelText('搜索正文'), { target: { value: 'alpha' } });
    fireEvent.change(screen.getByLabelText('过滤行'), { target: { value: 'beta' } });
    mockCompletedExecution({
      executionId: 'exec-next',
      status: 200,
      preview: 'fresh body',
      headers: [{ key: 'Content-Type', value: 'text/plain', enabled: true }],
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-execution-id')).toBe(
        'exec-next',
      ),
    );
    expect((screen.getByLabelText('搜索正文') as HTMLInputElement).value).toBe('');
    expect((screen.getByLabelText('过滤行') as HTMLInputElement).value).toBe('');
    expect(document.querySelector('.response-search-count')?.textContent).toBe('0 / 0');

    // Formatted JSON keeps token spans while highlighting search matches safely.
    mockCompletedExecution({
      executionId: 'exec-json-search',
      status: 200,
      preview: '{"alpha":"alpha"}',
      headers: [{ key: 'Content-Type', value: 'application/json', enabled: true }],
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-execution-id')).toBe(
        'exec-json-search',
      ),
    );
    fireEvent.click(screen.getByRole('button', { name: '格式化' }));
    await waitFor(() => expect(document.querySelector('.response-body .json-key')).not.toBeNull());
    const formattedBefore = document.querySelector('.response-body')?.textContent ?? '';
    fireEvent.change(screen.getByLabelText('搜索正文'), { target: { value: 'alpha' } });
    await waitFor(() =>
      expect(document.querySelector('.response-search-count')?.textContent).toBe('1 / 2'),
    );
    expect(marks()).toHaveLength(2);
    expect(document.querySelector('.response-body')?.textContent).toBe(formattedBefore);
    expect(document.querySelector('.response-body .json-key')).not.toBeNull();
    expect(marks()[0].querySelector('.json-key')).not.toBeNull();
    expect(marks()[1].querySelector('.json-string')).not.toBeNull();
  }, 20000);

  it('downloads live responses via paged blob reads, example previews and sanitizes names', async () => {
    const createObjectURL = vi.fn((_blob: Blob) => 'blob:mock-url');
    const revokeObjectURL = vi.fn();
    Object.defineProperty(URL, 'createObjectURL', { configurable: true, value: createObjectURL });
    Object.defineProperty(URL, 'revokeObjectURL', { configurable: true, value: revokeObjectURL });
    const clickSpy = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {});
    let anchorDownload = '';
    Object.defineProperty(HTMLAnchorElement.prototype, 'download', {
      configurable: true,
      get() {
        return anchorDownload;
      },
      set(value: string) {
        anchorDownload = value;
      },
    });

    await renderLoaded();
    mockCompletedExecution({
      executionId: 'exec-download',
      status: 200,
      preview: 'abcdef',
      bodySizeBytes: '6',
      headers: [
        { key: 'Content-Type', value: 'application/octet-stream', enabled: true },
        {
          key: 'Content-Disposition',
          value: 'attachment; filename="../evil/report.txt"',
          enabled: true,
        },
      ],
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-execution-phase')).toBe(
        'completed',
      ),
    );
    vi.mocked(desktopClient.executionReadBody)
      .mockResolvedValueOnce({
        executionId: 'exec-download',
        offset: '0',
        returnedBytes: '4',
        totalBytes: '6',
        eof: false,
        utf8Valid: true,
        dataBase64: btoa('abcd'),
      })
      .mockResolvedValueOnce({
        executionId: 'exec-download',
        offset: '4',
        returnedBytes: '2',
        totalBytes: '6',
        eof: true,
        utf8Valid: true,
        dataBase64: btoa('ef'),
      });
    fireEvent.click(screen.getByRole('button', { name: '下载' }));
    await waitFor(() => expect(desktopClient.executionReadBody).toHaveBeenCalledTimes(2));
    await waitFor(() =>
      expect(toastElement('response-download')?.textContent).toContain('响应已下载'),
    );
    expect(desktopClient.executionReadBody).toHaveBeenNthCalledWith(1, {
      executionId: 'exec-download',
      offset: '0',
      length: '65536',
    });
    expect(desktopClient.executionReadBody).toHaveBeenNthCalledWith(2, {
      executionId: 'exec-download',
      offset: '4',
      length: '65536',
    });
    expect(createObjectURL).toHaveBeenCalledTimes(1);
    const blob = createObjectURL.mock.calls[0][0] as Blob;
    expect(await blobText(blob)).toBe('abcdef');
    expect(anchorDownload).toBe('report.txt');
    expect(clickSpy).toHaveBeenCalledTimes(1);
    await waitFor(() => expect(revokeObjectURL).toHaveBeenCalledWith('blob:mock-url'));

    // Oversized responses disable Download with a localized reason.
    mockCompletedExecution({
      executionId: 'exec-too-big',
      status: 200,
      preview: 'x',
      bodySizeBytes: String(64 * 1024 * 1024 + 1),
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-execution-id')).toBe(
        'exec-too-big',
      ),
    );
    const downloadButton = screen.getByRole('button', { name: '下载' }) as HTMLButtonElement;
    expect(downloadButton.disabled).toBe(true);
    expect(downloadButton.getAttribute('title')).toContain('64 MiB');

    // Example preview download uses the saved preview body and explicit preview wording.
    const exampleResponse: SavedExampleResponse = {
      status: 200,
      headers: [{ key: 'Content-Type', value: 'text/plain' }],
      body: 'saved preview body',
      bodyTruncated: true,
      bodyInvalidUtf8: false,
      bodyBytes: '999',
      durationMs: '5',
    };
    const example: SavedExample = {
      formatVersion: 1,
      id: 'ex-00000000000000000000000000000001',
      requestId: REQUEST_ID,
      revision: 'rev-ex-1',
      order: 1,
      name: 'Preview example',
      request: {
        method: 'GET',
        url: 'http://127.0.0.1:8787/ok',
        query: [],
        headers: [],
        bodyKind: 'none',
        body: '',
        formFields: [],
        preRequestScript: null,
        postResponseScript: null,
        timeoutMs: '30000',
        authRef: null,
        pathParams: [],
        multipartFields: [],
        bodyFileName: null,
        graphqlVariables: '',
        graphqlOperationName: null,
        variables: [],
      },
      response: exampleResponse,
    };
    vi.mocked(desktopClient.exampleList).mockResolvedValue({
      requestId: REQUEST_ID,
      examples: [
        {
          id: example.id,
          requestId: REQUEST_ID,
          name: example.name,
          revision: example.revision,
          order: 1,
          responseStatus: 200,
        },
      ],
    });
    vi.mocked(desktopClient.exampleLoad).mockResolvedValue(example);
    fireEvent.click(screen.getByRole('button', { name: '用例' }));
    const panel = await screen.findByRole('dialog', { name: '保存的用例' });
    await waitFor(() => expect(within(panel).getByText('Preview example')).toBeTruthy());
    fireEvent.click(within(panel).getByRole('button', { name: '加载 Preview example' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-response-source')).toBe(
        'example',
      ),
    );
    const exampleDownloadButton = screen.getByRole('button', { name: '下载' }) as HTMLButtonElement;
    expect(exampleDownloadButton.disabled).toBe(false);
    expect(exampleDownloadButton.getAttribute('title')).toContain('已保存的示例预览');
    const readsBeforeExampleDownload = vi.mocked(desktopClient.executionReadBody).mock.calls.length;
    fireEvent.click(exampleDownloadButton);
    await waitFor(() =>
      expect(toastElement('response-download')?.textContent).toContain(
        '已下载已保存的示例预览正文（保存时已截断）',
      ),
    );
    expect(createObjectURL).toHaveBeenCalledTimes(2);
    const exampleBlob = createObjectURL.mock.calls[1][0] as Blob;
    expect(await blobText(exampleBlob)).toBe('saved preview body');
    expect(vi.mocked(desktopClient.executionReadBody).mock.calls.length).toBe(
      readsBeforeExampleDownload,
    );
  }, 20000);

  it('saves a completed live response as a new example with disabled reasons and failure retention', async () => {
    await renderLoaded();
    // Running response disables Save Response with a localized reason.
    mockCompletedExecution({
      executionId: 'exec-save',
      status: 201,
      preview: '{"created":true}',
      bodySizeBytes: '16',
      truncated: true,
      invalidUtf8: false,
      headers: [
        { key: 'Content-Type', value: 'application/json', enabled: true },
        { key: 'Set-Cookie', value: 'token=secret', enabled: true },
      ],
    });
    fireEvent.click(screen.getByRole('button', { name: '发送' }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-execution-phase')).toBe(
        'completed',
      ),
    );
    const saveResponseButton = screen.getByRole('button', { name: '保存响应' });
    expect((saveResponseButton as HTMLButtonElement).disabled).toBe(false);
    fireEvent.click(saveResponseButton);
    const dialog = await screen.findByRole('dialog', { name: '保存当前响应为用例' });
    const input = within(dialog).getByLabelText('用例名称') as HTMLInputElement;
    expect(input.value).toBe('Login');
    await waitFor(() => expect(document.activeElement).toBe(input));
    const savedExample: SavedExample = {
      formatVersion: 1,
      id: 'ex-00000000000000000000000000000099',
      requestId: REQUEST_ID,
      revision: 'rev-ex-99',
      order: 1,
      name: 'Created response',
      request: {
        method: 'GET',
        url: 'http://127.0.0.1:8787/ok',
        query: [],
        headers: [{ key: 'Accept', value: 'application/json', enabled: true }],
        bodyKind: 'none',
        body: '',
        formFields: [],
        preRequestScript: null,
        postResponseScript: null,
        timeoutMs: '30000',
        authRef: null,
        pathParams: [],
        multipartFields: [],
        bodyFileName: null,
        graphqlVariables: '',
        graphqlOperationName: null,
        variables: [],
      },
      response: {
        status: 201,
        headers: [
          { key: 'Content-Type', value: 'application/json' },
          { key: 'Set-Cookie', value: '[REDACTED]' },
        ],
        body: '{"created":true}',
        bodyTruncated: true,
        bodyInvalidUtf8: false,
        bodyBytes: '16',
        durationMs: '8',
      },
    };
    vi.mocked(desktopClient.exampleSave).mockImplementationOnce(({ draft }) => {
      expect(draft.id).toBeNull();
      expect(draft.baseRevision).toBeNull();
      expect(draft.requestId).toBe(REQUEST_ID);
      expect(draft.name).toBe('Created response');
      expect(draft.request.url).toBe('http://127.0.0.1:8787/ok');
      expect(draft.response).toEqual({
        status: 201,
        headers: [
          { key: 'Content-Type', value: 'application/json' },
          { key: 'Set-Cookie', value: 'token=secret' },
        ],
        body: '{"created":true}',
        bodyTruncated: true,
        bodyInvalidUtf8: false,
        bodyBytes: '16',
        durationMs: '8',
      });
      return Promise.resolve(savedExample);
    });
    fireEvent.change(input, { target: { value: 'Created response' } });
    fireEvent.click(within(dialog).getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(screen.queryByRole('dialog', { name: '保存当前响应为用例' })).toBeNull(),
    );
    await waitFor(() =>
      expect(toastElement('example')?.textContent).toContain(
        '响应已保存到用例（仅保存已加载的截断正文）',
      ),
    );

    // Failure keeps the dialog and input intact.
    vi.mocked(desktopClient.exampleSave).mockRejectedValueOnce(
      apiError('INVALID_INPUT', 'bad', [
        { field: 'name', message: 'Name must not contain control characters' },
      ]),
    );
    fireEvent.click(screen.getByRole('button', { name: '保存响应' }));
    const dialog2 = await screen.findByRole('dialog', { name: '保存当前响应为用例' });
    const input2 = within(dialog2).getByLabelText('用例名称') as HTMLInputElement;
    fireEvent.change(input2, { target: { value: 'Broken name' } });
    fireEvent.click(within(dialog2).getByRole('button', { name: '保存' }));
    await waitFor(() =>
      expect(toastElement('example')?.textContent).toContain('名称需为 1-128 字节'),
    );
    expect(screen.getByRole('dialog', { name: '保存当前响应为用例' })).toBeTruthy();
    expect((within(dialog2).getByLabelText('用例名称') as HTMLInputElement).value).toBe(
      'Broken name',
    );
    fireEvent.keyDown(dialog2, { key: 'Escape' });

    // History source disables Save Response with a localized reason.
    const historyItem: HistoryItem = {
      executionId: 'exec-history',
      requestId: REQUEST_ID,
      method: 'GET',
      url: 'http://127.0.0.1:8787/ok',
      startedAt: timestamp,
      finishedAt: timestamp,
      status: 'success',
      httpStatus: 200,
      durationMs: '4',
      bodySizeBytes: '2',
      hasBody: true,
      errorCode: null,
      errorMessage: null,
      previewTruncated: false,
      headers: [],
    };
    vi.mocked(desktopClient.historyList).mockResolvedValue({
      items: [historyItem],
      nextCursor: null,
    });
    vi.mocked(desktopClient.executionReadBody).mockResolvedValue({
      executionId: 'exec-history',
      offset: '0',
      returnedBytes: '2',
      totalBytes: '2',
      eof: true,
      utf8Valid: true,
      dataBase64: btoa('ok'),
    });
    fireEvent.click(screen.getByRole('button', { name: '历史' }));
    fireEvent.click(screen.getByRole('button', { name: '刷新历史' }));
    fireEvent.click(await screen.findByRole('button', { name: /8787\/ok/ }));
    await waitFor(() =>
      expect(document.querySelector('.response-pane')?.getAttribute('data-response-source')).toBe(
        'history',
      ),
    );
    const historySaveButton = screen.getByRole('button', { name: '保存响应' }) as HTMLButtonElement;
    expect(historySaveButton.disabled).toBe(true);
    expect(historySaveButton.getAttribute('title')).toContain('仅实时完成的响应可保存为新用例');
  }, 20000);
  it('clears hidden body-mode drafts when starting a new request, switching requests, or loading an example', async () => {
    const secondId = 'req-2';
    const secondSummary = {
      id: secondId,
      name: 'Second',
      method: 'GET',
      url: 'http://127.0.0.1:8787/second',
      revision: 'rev-2-1',
    };
    const defB = definition({
      id: secondId,
      revision: 'rev-2-1',
      name: 'Second',
      url: 'http://127.0.0.1:8787/second',
    });
    vi.mocked(desktopClient.workspaceOpen).mockResolvedValue({
      ...baseWorkspace,
      collections: [
        {
          ...baseWorkspace.collections[0],
          nodes: [
            { kind: 'request', requestId: REQUEST_ID },
            { kind: 'request', requestId: secondId },
          ],
          requestIds: [REQUEST_ID, secondId],
        },
      ],
      requests: [...baseWorkspace.requests, secondSummary],
    });
    vi.mocked(desktopClient.requestLoad).mockImplementation(({ requestId }) =>
      Promise.resolve(requestId === REQUEST_ID ? baseDefinition : defB),
    );
    const exampleRequest: SavedExampleRequest = {
      method: 'GET',
      url: 'http://127.0.0.1:8787/example',
      query: [],
      headers: [],
      bodyKind: 'json',
      body: '{"from":"example"}',
      formFields: [],
      preRequestScript: null,
      postResponseScript: null,
      timeoutMs: '30000',
      authRef: null,
      pathParams: [],
      multipartFields: [],
      bodyFileName: null,
      graphqlVariables: '',
      graphqlOperationName: null,
      variables: [],
    };
    const exampleId = 'ex-00000000000000000000000000000001';
    const savedExample: SavedExample = {
      formatVersion: 1,
      id: exampleId,
      requestId: secondId,
      revision: 'rev-ex-1',
      order: 1,
      name: 'From example',
      request: exampleRequest,
      response: null,
    };
    const exampleList: SavedExampleListResponse = {
      requestId: secondId,
      examples: [
        {
          id: exampleId,
          requestId: secondId,
          name: 'From example',
          revision: 'rev-ex-1',
          order: 1,
          responseStatus: null,
        },
      ],
    };
    vi.mocked(desktopClient.exampleList).mockImplementation(({ requestId }) =>
      Promise.resolve(requestId === secondId ? exampleList : { requestId, examples: [] }),
    );
    vi.mocked(desktopClient.exampleLoad).mockResolvedValue(savedExample);

    await renderLoaded();
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    const bodyType = screen.getByLabelText('正文类型') as HTMLSelectElement;
    const bodyTextarea = () => screen.getByLabelText('正文内容') as HTMLTextAreaElement;

    // New request clears cached JSON/Text hidden drafts.
    fireEvent.change(bodyType, { target: { value: 'json' } });
    fireEvent.change(bodyTextarea(), { target: { value: '{"hidden":1}' } });
    fireEvent.change(bodyType, { target: { value: 'raw' } });
    fireEvent.change(bodyTextarea(), { target: { value: 'hidden text' } });
    fireEvent.click(screen.getByRole('button', { name: '新建标签页' }));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(''),
    );
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'json' } });
    expect(bodyTextarea().value).toBe('');
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'raw' } });
    expect(bodyTextarea().value).toBe('');

    // Switching requests clears cached JSON/Text hidden drafts.
    fireEvent.click(screen.getByRole('button', { name: /Login/ }));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/ok',
      ),
    );
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'json' } });
    fireEvent.change(bodyTextarea(), { target: { value: '{"req1":1}' } });
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'raw' } });
    fireEvent.change(bodyTextarea(), { target: { value: 'req1 hidden' } });
    fireEvent.click(screen.getByRole('button', { name: /Second/ }));
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/second',
      ),
    );
    fireEvent.click(screen.getByRole('tab', { name: '请求正文' }));
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'json' } });
    expect(bodyTextarea().value).toBe('');
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'raw' } });
    expect(bodyTextarea().value).toBe('');

    // Loading an example clears the previous request's hidden drafts.
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'json' } });
    fireEvent.change(bodyTextarea(), { target: { value: '{"second":1}' } });
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'raw' } });
    fireEvent.change(bodyTextarea(), { target: { value: 'second hidden' } });
    fireEvent.click(screen.getByRole('button', { name: '用例' }));
    const panel = await screen.findByRole('dialog', { name: '保存的用例' });
    await within(panel).findByText('From example');
    fireEvent.click(within(panel).getByRole('button', { name: '加载 From example' }));
    const confirm = await waitFor(() => {
      const toast = document.querySelector(
        '.toast[data-toast-key="example-confirm"] .toast-confirm-accept',
      );
      if (!(toast instanceof HTMLButtonElement)) throw new Error('missing example dirty confirm');
      return toast;
    });
    fireEvent.click(confirm);
    await waitFor(() =>
      expect((screen.getByLabelText('请求 URL') as HTMLInputElement).value).toBe(
        'http://127.0.0.1:8787/example',
      ),
    );
    expect(bodyTextarea().value).toBe('{"from":"example"}');
    fireEvent.change(screen.getByLabelText('正文类型'), { target: { value: 'raw' } });
    expect(bodyTextarea().value).toBe('');
  }, 20000);
});
