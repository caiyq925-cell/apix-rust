import { type ChangeEvent, useEffect, useRef, useState } from 'react';
import type { ImportKind } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { categoryLabelKey, type DiagnosticFilter } from './importExportModel';
import { ImportExportResult } from './ImportExportResult';
import { ImportPlanPreview } from './ImportPlanPreview';
import type { ImportExportController } from './useImportExportController';

interface Props {
  t: (key: MessageKey) => string;
  desktopReady: boolean;
  controller: ImportExportController;
}

const KINDS: Array<{ value: ImportKind; label: MessageKey }> = [
  { value: 'auto', label: 'importKindAuto' },
  { value: 'curl', label: 'importKindCurl' },
  { value: 'har', label: 'importKindHar' },
  { value: 'postmanV21', label: 'importKindPostmanV21' },
  { value: 'postmanV3', label: 'importKindPostmanV3' },
  { value: 'openapi', label: 'importKindOpenapi' },
];

export function ImportExportPanel({ t, desktopReady, controller }: Props) {
  const directoryInputRef = useRef<HTMLInputElement | null>(null);
  const [diagnosticFilter, setDiagnosticFilter] = useState<DiagnosticFilter>('all');

  useEffect(() => {
    directoryInputRef.current?.setAttribute('webkitdirectory', '');
    directoryInputRef.current?.setAttribute('directory', '');
  }, []);

  const disabled =
    !desktopReady || controller.parsing || controller.applying || controller.discarding;
  const fileSummary =
    controller.files.length === 0
      ? t('importNoFiles')
      : controller.files.length === 1
        ? controller.files[0].path
        : `${t('importFilesSelected')}: ${controller.files.length} · ${controller.files[0].path}`;

  const handleDirectoryChange = (event: ChangeEvent<HTMLInputElement>) => {
    void controller.handleFilesSelected(event, true);
  };

  return (
    <div
      id="import-export-panel"
      className="import-export-panel"
      role="dialog"
      aria-label={t('importPanelTitle')}
      onKeyDown={controller.handlePanelKeyDown}
    >
      <div className="import-export-panel-header">
        <strong>{t('importPanelTitle')}</strong>
        <button
          type="button"
          ref={controller.panelCloseRef}
          className="icon-button import-export-panel-close"
          aria-label={t('importPanelClose')}
          title={t('importPanelClose')}
          onClick={controller.requestClosePanel}
        >
          ×
        </button>
      </div>
      <div className="import-export-panel-body">
        <section className="import-export-section" aria-label={t('importSourceTitle')}>
          <div className="import-source-grid">
            <label className="import-field">
              <span>{t('importKind')}</span>
              <select
                aria-label={t('importKind')}
                value={controller.expectedKind}
                disabled={disabled}
                onChange={(event) => controller.setExpectedKind(event.target.value as ImportKind)}
              >
                {KINDS.map((kind) => (
                  <option key={kind.value} value={kind.value}>
                    {t(kind.label)}
                  </option>
                ))}
              </select>
            </label>
            <label className="import-field">
              <span>{t('importDisplayName')}</span>
              <input
                type="text"
                aria-label={t('importDisplayName')}
                placeholder={t('importDisplayNamePlaceholder')}
                value={controller.displayName}
                maxLength={128}
                disabled={disabled}
                onChange={(event) => controller.setDisplayName(event.target.value)}
              />
            </label>
          </div>
          <label className="import-field">
            <span>{t('importTextLabel')}</span>
            <textarea
              className="import-textarea"
              aria-label={t('importTextLabel')}
              placeholder={t('importTextPlaceholder')}
              value={controller.text}
              rows={4}
              spellCheck={false}
              disabled={disabled}
              onChange={(event) => controller.handleTextChange(event.target.value)}
            />
          </label>
          <div className="import-file-row">
            <label className="outline-button small-button import-file-picker">
              <span>{t('importChooseFile')}</span>
              <input
                type="file"
                className="import-file-input"
                aria-label={t('importChooseFile')}
                accept=".json,.yaml,.yml,.har,.txt,.sh"
                disabled={disabled}
                onChange={(event) => void controller.handleFilesSelected(event, false)}
              />
            </label>
            <label className="outline-button small-button import-file-picker">
              <span>{t('importChooseDirectory')}</span>
              <input
                ref={directoryInputRef}
                type="file"
                className="import-file-input"
                aria-label={t('importChooseDirectory')}
                disabled={disabled}
                onChange={handleDirectoryChange}
              />
            </label>
            <span className="import-file-summary" title={fileSummary}>
              {fileSummary}
            </span>
          </div>
          <div className="import-actions">
            <button
              type="button"
              className="outline-button small-button import-parse-button"
              disabled={disabled}
              onClick={() => void controller.parsePreview()}
            >
              {controller.parsing ? t('importParsing') : t('importParse')}
            </button>
            <button
              type="button"
              className="outline-button small-button import-clear-button"
              disabled={disabled}
              onClick={controller.clearInput}
            >
              {t('importClearInput')}
            </button>
          </div>
        </section>

        {controller.plan !== null ? (
          <ImportPlanPreview
            t={t}
            plan={controller.plan}
            selectedIds={controller.selectedIds}
            onToggleItem={controller.toggleItem}
            collectionName={controller.collectionName}
            onCollectionNameChange={controller.setCollectionName}
            conflictPolicy={controller.conflictPolicy}
            onConflictPolicyChange={controller.setConflictPolicy}
            variables={controller.variables}
            onVariableChange={controller.changeVariable}
            diagnosticFilter={diagnosticFilter}
            onDiagnosticFilterChange={setDiagnosticFilter}
            applying={controller.applying}
            discarding={controller.discarding}
            onApply={() => void controller.applyImport()}
            onDiscard={() => void controller.discardPlan()}
          />
        ) : null}

        {controller.result !== null ? (
          <ImportExportResult t={t} result={controller.result} />
        ) : null}

        <section
          className="import-export-section import-export-export"
          aria-label={t('exportTitle')}
        >
          <div className="import-subsection-heading">
            <strong>{t('exportTitle')}</strong>
            <div className="import-actions">
              <button
                type="button"
                className="outline-button small-button export-copy-curl-button"
                disabled={!desktopReady || controller.exporting}
                onClick={() => void controller.fetchCurl(false)}
              >
                {controller.exporting ? t('exportExporting') : t('exportCopyCurl')}
              </button>
              <button
                type="button"
                className="outline-button small-button export-download-sh-button"
                disabled={!desktopReady || controller.exporting}
                onClick={() => void controller.fetchCurl(true)}
              >
                {controller.exporting ? t('exportExporting') : t('exportDownloadSh')}
              </button>
            </div>
          </div>
          <p className="import-export-muted">{t('exportHint')}</p>
          {controller.curlResult !== null ? (
            <div className="export-result">
              {controller.curlResult.authNotExported ? (
                <p className="import-warning" role="note">
                  {t('exportAuthNotExported')}
                </p>
              ) : null}
              <label className="import-field">
                <span>{t('exportCurlLabel')}</span>
                <textarea
                  className="export-curl-text"
                  aria-label={t('exportCurlLabel')}
                  value={controller.curlResult.curl}
                  rows={5}
                  readOnly
                />
              </label>
              <div className="export-detail">
                <h4>{t('exportRedactedTitle')}</h4>
                {controller.curlResult.redactedFields.length === 0 ? (
                  <p className="import-export-muted">{t('exportNoRedacted')}</p>
                ) : (
                  <ul className="export-redacted-list">
                    {controller.curlResult.redactedFields.map((field) => (
                      <li key={field}>{field}</li>
                    ))}
                  </ul>
                )}
              </div>
              {controller.curlResult.diagnostics.length > 0 ? (
                <div className="export-detail">
                  <h4>{`${t('exportDiagnosticsTitle')} (${controller.curlResult.diagnostics.length})`}</h4>
                  <ul className="import-diagnostic-list">
                    {controller.curlResult.diagnostics.map((diagnostic, index) => (
                      <li
                        key={`${diagnostic.sourcePath}-${index}`}
                        className="import-diagnostic"
                        data-category={diagnostic.category}
                      >
                        <span className="import-diagnostic-category">
                          {t(categoryLabelKey(diagnostic.category))}
                        </span>
                        <span className="import-diagnostic-source">{diagnostic.sourcePath}</span>
                        <span className="import-diagnostic-message">{diagnostic.message}</span>
                      </li>
                    ))}
                  </ul>
                </div>
              ) : null}
            </div>
          ) : null}
        </section>
      </div>
    </div>
  );
}
