import type { ImportApplyResponse } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { SUMMARY_KEYS } from './importExportModel';

interface Props {
  t: (key: MessageKey) => string;
  result: ImportApplyResponse;
}

export function ImportExportResult({ t, result }: Props) {
  return (
    <section className="import-export-section import-result" aria-label={t('importResultTitle')}>
      <strong>{t('importResultTitle')}</strong>
      <div className="import-result-meta">
        <span>
          {t('importResultCollection')}: <strong>{result.collectionName}</strong>
        </span>
        <span className="import-export-muted">{result.collectionId}</span>
      </div>
      <div className="import-summary-grid">
        {SUMMARY_KEYS.slice(1).map(({ key, label }) => (
          <div className="import-summary-cell" key={key} data-result-summary={key}>
            <span>{t(label)}</span>
            <strong>{result.mappingReport.summary[key]}</strong>
          </div>
        ))}
      </div>
      <div className="import-result-columns">
        <div className="import-result-block">
          <h4>{`${t('importResultCreated')} (${result.created.length})`}</h4>
          <ul className="import-result-list">
            {result.created.map((created) => (
              <li key={created.requestId}>
                <strong>{created.name}</strong>
                <span className="import-export-muted">{created.requestId}</span>
                <span className="import-export-muted">{created.sourcePath}</span>
              </li>
            ))}
          </ul>
        </div>
        <div className="import-result-block">
          <h4>{`${t('importResultSkipped')} (${result.skipped.length})`}</h4>
          {result.skipped.length === 0 ? (
            <p className="import-export-muted">{t('importResultNoSkipped')}</p>
          ) : (
            <ul className="import-result-list">
              {result.skipped.map((skipped) => (
                <li key={`${skipped.itemId}-${skipped.reason}`}>
                  <strong>{skipped.sourcePath}</strong>
                  <span className="import-export-muted">{skipped.reason}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
        <div className="import-result-block">
          <h4>{`${t('importResultConflicts')} (${result.conflicts.length})`}</h4>
          {result.conflicts.length === 0 ? (
            <p className="import-export-muted">{t('importResultNoConflicts')}</p>
          ) : (
            <ul className="import-result-list">
              {result.conflicts.map((conflict) => (
                <li key={`${conflict.itemId}-${conflict.action}`}>
                  <strong>{conflict.sourcePath}</strong>
                  <span className="import-export-muted">
                    {conflict.action} · {conflict.existingRequestId}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>
      </div>
    </section>
  );
}
