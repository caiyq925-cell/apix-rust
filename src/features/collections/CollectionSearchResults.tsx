import type { KeyboardEvent as ReactKeyboardEvent } from 'react';
import type { MessageKey } from '../../i18n';
import {
  type RequestSearchEntry,
  requestFullTitle,
  requestNameOf,
  requestRowText,
} from './treeModel';

interface Props {
  t: (key: MessageKey) => string;
  entries: RequestSearchEntry[];
  activeRequestId: string | null;
  onOpen: (entry: RequestSearchEntry, trigger: HTMLElement | null) => void;
}

export function CollectionSearchResults({ t, entries, activeRequestId, onOpen }: Props) {
  if (entries.length === 0) {
    return (
      <output className="collection-search-empty" aria-live="polite">
        <strong>{t('collectionSearchEmptyTitle')}</strong>
        <span className="collection-search-empty-hint">{t('collectionSearchEmptyHint')}</span>
      </output>
    );
  }
  const handleKeyDown = (
    event: ReactKeyboardEvent<HTMLButtonElement>,
    entry: RequestSearchEntry,
  ) => {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    onOpen(entry, event.currentTarget);
  };
  return (
    <ul className="collection-search-results" aria-label={t('collectionSearchResults')}>
      {entries.map((entry) => {
        const method = entry.request.method || 'GET';
        const rowText = requestRowText(entry.request);
        const name = requestNameOf(entry.request);
        const isActive = entry.request.id === activeRequestId;
        return (
          <li key={entry.request.id} className="collection-search-result-item">
            <button
              type="button"
              className={
                isActive ? 'collection-search-result is-active' : 'collection-search-result'
              }
              aria-label={`${method} ${rowText} · ${entry.pathLabel}`}
              title={requestFullTitle(entry.request)}
              data-request-id={entry.request.id}
              onClick={(event) => onOpen(entry, event.currentTarget)}
              onKeyDown={(event) => handleKeyDown(event, entry)}
            >
              <span className={`method-tag method-${method.toLowerCase()}`}>{method}</span>
              <span className="collection-search-result-body">
                <span className="collection-search-result-name">{rowText}</span>
                {name !== null ? (
                  <span className="collection-search-result-url">{entry.request.url}</span>
                ) : null}
                <span className="collection-search-result-path" title={entry.pathLabel}>
                  {entry.pathLabel}
                </span>
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
