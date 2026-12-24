import type {
  ImportConflictPolicy,
  WorkspaceOpenResponse,
  ImportDiagnosticDto,
  ImportFileInput,
  ImportKind,
  ImportPlanCreateParams,
  ImportPlanResponse,
  KeyValue,
  MappingCategory,
  RequestDraft,
} from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { findRequestFolderAncestorIds, treeCollectionKey } from '../collections/treeModel';

export const MAX_IMPORT_TOTAL_BYTES = 50 * 1024 * 1024;
export const MAX_IMPORT_FILES = 1000;

export const MAPPING_CATEGORIES: MappingCategory[] = [
  'complete',
  'partial',
  'unsupported',
  'lostScript',
  'unrecognizedAuth',
  'variableToConfirm',
  'sourceConflict',
  'targetConstraint',
];

export const SUMMARY_KEYS: Array<{
  key: keyof ImportPlanResponse['mappingReport']['summary'];
  label: MessageKey;
}> = [
  { key: 'total', label: 'importCountTotal' },
  { key: 'complete', label: 'importCountComplete' },
  { key: 'partial', label: 'importCountPartial' },
  { key: 'unsupported', label: 'importCountUnsupported' },
  { key: 'lostScript', label: 'importCountLostScript' },
  { key: 'unrecognizedAuth', label: 'importCountUnrecognizedAuth' },
  { key: 'variableToConfirm', label: 'importCountVariableToConfirm' },
  { key: 'sourceConflict', label: 'importCountSourceConflict' },
  { key: 'targetConstraint', label: 'importCountTargetConstraint' },
];

export function categoryLabelKey(category: MappingCategory): MessageKey {
  switch (category) {
    case 'complete':
      return 'importCategoryComplete';
    case 'partial':
      return 'importCategoryPartial';
    case 'unsupported':
      return 'importCategoryUnsupported';
    case 'lostScript':
      return 'importCategoryLostScript';
    case 'unrecognizedAuth':
      return 'importCategoryUnrecognizedAuth';
    case 'variableToConfirm':
      return 'importCategoryVariableToConfirm';
    case 'sourceConflict':
      return 'importCategorySourceConflict';
    case 'targetConstraint':
      return 'importCategoryTargetConstraint';
  }
}

export type DiagnosticFilter = 'all' | MappingCategory;

export function filterDiagnostics(
  diagnostics: ImportDiagnosticDto[],
  filter: DiagnosticFilter,
): ImportDiagnosticDto[] {
  return filter === 'all' ? diagnostics : diagnostics.filter((item) => item.category === filter);
}

export function buildImportPlanParams(input: {
  expectedKind: ImportKind;
  displayName: string;
  text: string;
  files: ImportFileInput[];
}): ImportPlanCreateParams {
  const params: ImportPlanCreateParams = {
    expectedKind: input.expectedKind,
    files: input.files,
  };
  const displayName = input.displayName.trim();
  if (displayName.length > 0) params.displayName = displayName;
  if (input.files.length === 0 && input.text.trim().length > 0) {
    params.text = input.text;
  }
  return params;
}

export function initialSelectedItemIds(plan: ImportPlanResponse): string[] {
  return plan.items.filter((item) => item.selected).map((item) => item.itemId);
}

export function editableVariableRows(variables: KeyValue[]): KeyValue[] {
  return variables.map((row) => ({ ...row }));
}

export function updateVariableValue(rows: KeyValue[], key: string, value: string): KeyValue[] {
  const index = rows.findIndex((row) => row.key === key);
  if (index < 0) {
    return [...rows, { key, value, enabled: true }];
  }
  return rows.map((row, rowIndex) => (rowIndex === index ? { ...row, value, enabled: true } : row));
}

export function sanitizeShellFileName(value: string): string {
  let replaced = '';
  for (const ch of value) {
    if (ch.charCodeAt(0) < 32 || ch.charCodeAt(0) === 127) {
      replaced += '-';
    } else if ('\\/:*?"<>|'.includes(ch) || ch.trim().length === 0) {
      replaced += '-';
    } else {
      replaced += ch;
    }
  }
  const cleaned = replaced
    .replace(/-+/g, '-')
    .replace(/^[-.]+|[-.]+$/g, '')
    .slice(0, 120)
    .replace(/-+$/g, '');
  return cleaned.length > 0 ? cleaned : 'apix-request';
}

export function deriveCurlFileName(draft: RequestDraft): string {
  const name = draft.name?.trim();
  let base = name && name.length > 0 ? name : '';
  if (base.length === 0) {
    const withoutQuery = draft.url.split(/[?#]/, 1)[0] ?? '';
    const last =
      withoutQuery
        .split('/')
        .filter((part) => part.length > 0)
        .pop() ?? '';
    base = last.length > 0 ? last : `${draft.method.toLowerCase()}-request`;
  }
  const sanitized = sanitizeShellFileName(base);
  return sanitized.toLowerCase().endsWith('.sh') ? sanitized : `${sanitized}.sh`;
}

export function selectedDiagnosticsCount(
  diagnostics: ImportDiagnosticDto[],
  filter: DiagnosticFilter,
): number {
  return filterDiagnostics(diagnostics, filter).length;
}

export async function readImportFileInputs(
  fileList: FileList | File[],
  readText: (file: File) => Promise<string>,
  directory: boolean,
): Promise<{ files: ImportFileInput[]; totalBytes: number; tooLarge: boolean }> {
  const files = Array.from(fileList);
  const totalBytes = files.reduce((sum, file) => sum + file.size, 0);
  if (files.length > MAX_IMPORT_FILES || totalBytes > MAX_IMPORT_TOTAL_BYTES) {
    return { files: [], totalBytes, tooLarge: true };
  }
  const inputs: ImportFileInput[] = [];
  for (const file of files) {
    const withPath = file as File & { webkitRelativePath?: string };
    const path = directory
      ? withPath.webkitRelativePath && withPath.webkitRelativePath.length > 0
        ? withPath.webkitRelativePath
        : file.name
      : file.name;
    inputs.push({ path, content: await readText(file) });
  }
  return { files: inputs, totalBytes, tooLarge: false };
}

export function conflictPolicyLabelKey(policy: ImportConflictPolicy): MessageKey {
  return policy === 'skip' ? 'importConflictPolicySkip' : 'importConflictPolicyKeepBoth';
}

export interface ImportedRequestLocation {
  collectionKey: string;
  folderIds: string[];
  folderId: string | null;
}

export function importedRequestLocation(
  view: WorkspaceOpenResponse,
  collectionId: string,
  requestId: string,
): ImportedRequestLocation {
  const collection = view.collections.find((item) => item.id === collectionId);
  const folderIds = collection
    ? (findRequestFolderAncestorIds(collection.nodes, requestId) ?? [])
    : [];
  return {
    collectionKey: treeCollectionKey(collectionId),
    folderIds,
    folderId: folderIds.length > 0 ? folderIds[folderIds.length - 1] : null,
  };
}
