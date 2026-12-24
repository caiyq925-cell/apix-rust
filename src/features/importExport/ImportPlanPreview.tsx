import { useMemo } from 'react';
import type { ImportConflictPolicy, ImportPlanResponse, KeyValue } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import {
  categoryLabelKey,
  type DiagnosticFilter,
  filterDiagnostics,
  MAPPING_CATEGORIES,
  SUMMARY_KEYS,
} from './importExportModel';

interface Props {
  t: (key: MessageKey) => string;
  plan: ImportPlanResponse;
  selectedIds: string[];
  onToggleItem: (itemId: string) => void;
  collectionName: string;
  onCollectionNameChange: (value: string) => void;
  conflictPolicy: ImportConflictPolicy;
  onConflictPolicyChange: (value: ImportConflictPolicy) => void;
  variables: KeyValue[];
  onVariableChange: (key: string, value: string) => void;
  diagnosticFilter: DiagnosticFilter;
  onDiagnosticFilterChange: (value: DiagnosticFilter) => void;
  applying: boolean;
  discarding: boolean;
  onApply: () => void;
  onDiscard: () => void;
}

function DiagnosticsList({
  t,
  diagnostics,
  emptyLabel,
}: {
  t: (key: MessageKey) => string;
  diagnostics: ImportPlanResponse['mappingReport']['entries'];
  emptyLabel: string;
}) {
  if (diagnostics.length === 0) {
    return <p className="import-export-muted">{emptyLabel}</p>;
  }
  return (
    <ul className="import-diagnostic-list">
      {diagnostics.map((diagnostic, index) => (
        <li
          key={`${diagnostic.sourcePath}-${diagnostic.category}-${index}`}
          className={`import-diagnostic import-diagnostic-${diagnostic.category}`}
          data-category={diagnostic.category}
        >
          <span className="import-diagnostic-category">
            {t(categoryLabelKey(diagnostic.category))}
          </span>
          <span className="import-diagnostic-source">{diagnostic.sourcePath}</span>
          <span className="import-diagnostic-message">
            {diagnostic.message}
            {diagnostic.preserved ? ` (${t('importPreserved')})` : ''}
          </span>
        </li>
      ))}
    </ul>
  );
}

function FilteredDiagnostics({
  t,
  diagnostics,
  filter,
}: {
  t: (key: MessageKey) => string;
  diagnostics: ImportPlanResponse['mappingReport']['entries'];
  filter: DiagnosticFilter;
}) {
  const filtered = useMemo(() => filterDiagnostics(diagnostics, filter), [diagnostics, filter]);
  return <DiagnosticsList t={t} diagnostics={filtered} emptyLabel={t('importNoDiagnostics')} />;
}

function SummaryGrid({ t, plan }: { t: (key: MessageKey) => string; plan: ImportPlanResponse }) {
  return (
    <div className="import-summary-grid">
      {SUMMARY_KEYS.map(({ key, label }) => (
        <div className="import-summary-cell" key={key} data-summary={key}>
          <span>{t(label)}</span>
          <strong>{plan.mappingReport.summary[key]}</strong>
        </div>
      ))}
    </div>
  );
}

export function ImportPlanPreview({
  t,
  plan,
  selectedIds,
  onToggleItem,
  collectionName,
  onCollectionNameChange,
  conflictPolicy,
  onConflictPolicyChange,
  variables,
  onVariableChange,
  diagnosticFilter,
  onDiagnosticFilterChange,
  applying,
  discarding,
  onApply,
  onDiscard,
}: Props) {
  const filteredReport = useMemo(
    () => filterDiagnostics(plan.mappingReport.entries, diagnosticFilter),
    [plan.mappingReport.entries, diagnosticFilter],
  );
  return (
    <section className="import-export-section import-preview" aria-label={t('importPreviewTitle')}>
      <div className="import-preview-meta">
        <strong>{t('importPreviewTitle')}</strong>
        <span>
          {t('importFormatLabel')}: {plan.format}
        </span>
        <span>
          {t('importVersionLabel')}: {plan.version}
        </span>
        <span className="import-preview-source" title={plan.sourceName}>
          {t('importSourceLabel')}: {plan.sourceName}
        </span>
      </div>
      <SummaryGrid t={t} plan={plan} />
      <div className="import-config-grid">
        <label className="import-field">
          <span>{t('importCollectionName')}</span>
          <input
            type="text"
            aria-label={t('importCollectionName')}
            value={collectionName}
            maxLength={128}
            disabled={applying}
            onChange={(event) => onCollectionNameChange(event.target.value)}
          />
        </label>
        <label className="import-field">
          <span>{t('importConflictPolicy')}</span>
          <select
            aria-label={t('importConflictPolicy')}
            value={conflictPolicy}
            disabled={applying}
            onChange={(event) => onConflictPolicyChange(event.target.value as ImportConflictPolicy)}
          >
            <option value="skip">{t('importConflictPolicySkip')}</option>
            <option value="keepBoth">{t('importConflictPolicyKeepBoth')}</option>
          </select>
        </label>
      </div>
      {plan.collectionNameExists ? (
        <p className="import-warning" role="note">
          {t('importCollectionNameExists')}
        </p>
      ) : null}
      {plan.conflicts.length > 0 ? (
        <div className="import-subsection">
          <h4>{`${t('importConflictSummary')} (${plan.conflicts.length})`}</h4>
          <ul className="import-conflict-list">
            {plan.conflicts.map((conflict) => (
              <li key={`${conflict.itemId}-${conflict.sourceKey}`}>
                <span>{conflict.sourcePath}</span>
                <span className="import-export-muted">
                  {t('importConflictExisting')}: {conflict.existingRequestId}
                </span>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
      <div className="import-subsection">
        <h4>{t('importVariablesTitle')}</h4>
        <p className="import-export-muted">{t('importVariablesHint')}</p>
        {plan.variablesToConfirm.length === 0 ? (
          <p className="import-export-muted">{t('importNoVariables')}</p>
        ) : (
          <div className="import-variable-list">
            {plan.variablesToConfirm.map((variable) => {
              const row = variables.find((item) => item.key === variable.key);
              const value = row !== undefined ? row.value : variable.suggestedValue;
              return (
                <label className="import-variable-row" key={variable.key}>
                  <span className="import-variable-name">{variable.key}</span>
                  <input
                    type="text"
                    aria-label={`${t('importVariablesTitle')} ${variable.key}`}
                    value={value}
                    disabled={applying}
                    onChange={(event) => onVariableChange(variable.key, event.target.value)}
                  />
                  <span className="import-variable-source" title={variable.sourcePath}>
                    {t('importVariableSource')}: {variable.sourcePath}
                  </span>
                </label>
              );
            })}
          </div>
        )}
      </div>
      <div className="import-subsection">
        <div className="import-subsection-heading">
          <h4>
            {t('importItemsTitle')} ({selectedIds.length}/{plan.items.length})
          </h4>
          <label className="import-filter">
            <span>{t('importDiagnosticsFilter')}</span>
            <select
              aria-label={t('importDiagnosticsFilter')}
              value={diagnosticFilter}
              onChange={(event) => onDiagnosticFilterChange(event.target.value as DiagnosticFilter)}
            >
              <option value="all">{t('importDiagnosticsAll')}</option>
              {MAPPING_CATEGORIES.map((category) => (
                <option key={category} value={category}>
                  {t(categoryLabelKey(category))}
                </option>
              ))}
            </select>
          </label>
        </div>
        <div className="import-item-list">
          {plan.items.map((item) => {
            const filtered = filterDiagnostics(item.diagnostics, diagnosticFilter);
            const unsupported = item.status === 'unsupported';
            return (
              <div
                className="import-item"
                key={item.itemId}
                data-item-id={item.itemId}
                data-status={item.status}
              >
                <div className="import-item-main">
                  <input
                    type="checkbox"
                    aria-label={`${t('importItemsTitle')} ${item.name}`}
                    checked={selectedIds.includes(item.itemId)}
                    disabled={unsupported || applying}
                    onChange={() => onToggleItem(item.itemId)}
                  />
                  <span className={`import-method-chip method-${item.method.toLowerCase()}`}>
                    {item.method || '—'}
                  </span>
                  <div className="import-item-text">
                    <strong title={item.name}>{item.name}</strong>
                    <span className="import-item-url" title={item.url}>
                      {item.url}
                    </span>
                    {item.folderPath.length > 0 ? (
                      <span className="import-item-folder">{item.folderPath.join(' / ')}</span>
                    ) : null}
                  </div>
                  <span
                    className={`import-status-chip import-status-${item.status}`}
                    data-category={item.status}
                  >
                    {t(categoryLabelKey(item.status))}
                  </span>
                </div>
                <details className="import-item-details">
                  <summary>{`${t('importDiagnosticCount')} (${item.diagnostics.length})`}</summary>
                  <DiagnosticsList
                    t={t}
                    diagnostics={filtered}
                    emptyLabel={t('importNoDiagnostics')}
                  />
                </details>
              </div>
            );
          })}
        </div>
      </div>
      <details className="import-subsection import-report-details">
        <summary>
          {t('importDiagnosticsReportTitle')} ({filteredReport.length}/
          {plan.mappingReport.entries.length})
        </summary>
        <FilteredDiagnostics
          t={t}
          diagnostics={plan.mappingReport.entries}
          filter={diagnosticFilter}
        />
      </details>
      <div className="import-actions">
        <button
          type="button"
          className="outline-button small-button import-apply-button"
          disabled={applying || discarding || selectedIds.length === 0}
          onClick={onApply}
        >
          {applying ? t('importApplying') : t('importApply')}
        </button>
        <button
          type="button"
          className="outline-button small-button import-discard-button"
          disabled={applying || discarding}
          onClick={onDiscard}
        >
          {discarding ? t('importDiscarding') : t('importDiscardPlan')}
        </button>
      </div>
    </section>
  );
}
