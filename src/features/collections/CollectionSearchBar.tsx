import type { MessageKey } from '../../i18n';
import { COLLECTION_SEARCH_METHODS, type CollectionSearchMethodFilter } from './collectionSearch';

interface Props {
  t: (key: MessageKey) => string;
  query: string;
  method: CollectionSearchMethodFilter;
  active: boolean;
  resultCount: number;
  totalCount: number;
  disabled: boolean;
  onQueryChange: (value: string) => void;
  onMethodChange: (value: CollectionSearchMethodFilter) => void;
  onClear: () => void;
}

export function CollectionSearchBar({
  t,
  query,
  method,
  active,
  resultCount,
  totalCount,
  disabled,
  onQueryChange,
  onMethodChange,
  onClear,
}: Props) {
  return (
    // biome-ignore lint/a11y/useSemanticElements: WebView2/jsdom React runtime does not support the <search> element; role="search" provides the landmark.
    <div
      className="collection-search"
      role="search"
      aria-label={t('collectionSearchRegion')}
      data-active={active ? 'true' : 'false'}
    >
      <label className="collection-search-field">
        <span className="collection-search-label">{t('collectionSearchInput')}</span>
        <input
          type="search"
          className="collection-search-input"
          aria-label={t('collectionSearchInput')}
          placeholder={t('collectionSearchPlaceholder')}
          value={query}
          disabled={disabled}
          autoComplete="off"
          spellCheck={false}
          onChange={(event) => onQueryChange(event.target.value)}
        />
      </label>
      <label className="collection-search-field">
        <span className="collection-search-label">{t('collectionSearchMethod')}</span>
        <select
          className="collection-search-method"
          aria-label={t('collectionSearchMethod')}
          value={method}
          disabled={disabled}
          onChange={(event) => onMethodChange(event.target.value as CollectionSearchMethodFilter)}
        >
          <option value="all">{t('collectionSearchAllMethods')}</option>
          {COLLECTION_SEARCH_METHODS.map((item) => (
            <option key={item} value={item}>
              {item}
            </option>
          ))}
        </select>
      </label>
      {active ? (
        <div className="collection-search-meta">
          <output className="collection-search-count" aria-live="polite">
            {`${t('collectionSearchCount')} ${resultCount}/${totalCount}`}
          </output>
          <button
            type="button"
            className="outline-button small-button collection-search-clear"
            onClick={onClear}
          >
            {t('collectionSearchClear')}
          </button>
        </div>
      ) : null}
    </div>
  );
}
