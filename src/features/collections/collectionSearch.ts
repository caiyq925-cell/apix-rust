import { type RequestSearchEntry, requestNameOf, requestRowText } from './treeModel';

export const COLLECTION_SEARCH_METHODS = [
  'GET',
  'POST',
  'PUT',
  'PATCH',
  'DELETE',
  'HEAD',
  'OPTIONS',
] as const;

export type CollectionSearchMethod = (typeof COLLECTION_SEARCH_METHODS)[number];
export type CollectionSearchMethodFilter = 'all' | CollectionSearchMethod;

export function normalizeCollectionSearchText(value: string): string {
  return value.trim().toLowerCase();
}

export function isCollectionSearchActive(
  query: string,
  method: CollectionSearchMethodFilter,
): boolean {
  return normalizeCollectionSearchText(query).length > 0 || method !== 'all';
}

/** Searchable fields for one request: name (or URL when unnamed), method, URL, collection name
 * and complete folder path. Pure, case-insensitive substring matching; no regex syntax. */
export function collectionSearchFields(entry: RequestSearchEntry): string[] {
  const name = requestNameOf(entry.request);
  const fields = [
    entry.request.method,
    requestRowText(entry.request),
    entry.request.url,
    entry.collectionName,
  ];
  if (name !== null) fields.push(name);
  if (entry.folderPath.length > 0) {
    fields.push(entry.folderPath.join(' / '));
    fields.push(entry.pathLabel);
  }
  return fields;
}

export function matchesCollectionSearch(
  entry: RequestSearchEntry,
  query: string,
  method: CollectionSearchMethodFilter,
): boolean {
  if (method !== 'all' && entry.request.method.toUpperCase() !== method) return false;
  const needle = normalizeCollectionSearchText(query);
  if (needle.length === 0) return true;
  return collectionSearchFields(entry).some((field) => field.toLowerCase().includes(needle));
}

export function filterCollectionRequests(
  entries: RequestSearchEntry[],
  query: string,
  method: CollectionSearchMethodFilter,
): RequestSearchEntry[] {
  if (!isCollectionSearchActive(query, method)) return entries;
  return entries.filter((entry) => matchesCollectionSearch(entry, query, method));
}
