import type { RequestDraft } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { normalizeTimeoutInput } from '../../workbench';
import { NetworkRequestTab } from '../network/NetworkRequestTab';

interface Props {
  draft: RequestDraft;
  effectiveTimeoutMs: string | null;
  disabled: boolean;
  t: (key: MessageKey) => string;
  onChange: (draft: RequestDraft) => void;
}

/** Edits operation.execution timeout and network override using shared controls. */
export function EndpointExecutionPanel({
  draft,
  effectiveTimeoutMs,
  disabled,
  t,
  onChange,
}: Props) {
  return (
    <div className="endpoint-execution-panel">
      <div className="endpoint-execution-row">
        <label className="timeout-control">
          <span>{t('timeout')}</span>
          <input
            type="text"
            inputMode="numeric"
            className="timeout-input"
            aria-label={t('timeout')}
            value={draft.timeoutMs}
            disabled={disabled}
            onChange={(event) =>
              onChange({ ...draft, timeoutMs: normalizeTimeoutInput(event.target.value) })
            }
          />
        </label>
        {effectiveTimeoutMs !== null ? (
          <span className="endpoint-panel-hint">
            {t('endpointEffectiveTimeout')}: {effectiveTimeoutMs} ms
          </span>
        ) : null}
      </div>
      <NetworkRequestTab
        t={t}
        network={draft.network}
        globalSettings={null}
        disabled={disabled}
        onChange={(network) => onChange({ ...draft, network })}
      />
    </div>
  );
}
