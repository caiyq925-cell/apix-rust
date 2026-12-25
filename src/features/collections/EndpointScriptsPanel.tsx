import type { RequestDraft } from '../../contract/generated';
import type { MessageKey } from '../../i18n';

interface Props {
  draft: RequestDraft;
  disabled: boolean;
  t: (key: MessageKey) => string;
  onChange: (draft: RequestDraft) => void;
}

/** Edits operation.scripts (pre-request and post-response text slots). */
export function EndpointScriptsPanel({ draft, disabled, t, onChange }: Props) {
  return (
    <div className="endpoint-scripts-panel">
      <p className="endpoint-panel-hint">{t('endpointScriptsHint')}</p>
      <label className="endpoint-script-field">
        <span>{t('endpointScriptPre')}</span>
        <textarea
          data-field="preRequestScript"
          aria-label={t('endpointScriptPre')}
          className="body-textarea endpoint-script-textarea"
          value={draft.preRequestScript ?? ''}
          disabled={disabled}
          spellCheck={false}
          placeholder={t('endpointScriptPlaceholder')}
          onChange={(event) =>
            onChange({
              ...draft,
              preRequestScript: event.target.value === '' ? null : event.target.value,
            })
          }
        />
      </label>
      <label className="endpoint-script-field">
        <span>{t('endpointScriptPost')}</span>
        <textarea
          data-field="postResponseScript"
          aria-label={t('endpointScriptPost')}
          className="body-textarea endpoint-script-textarea"
          value={draft.postResponseScript ?? ''}
          disabled={disabled}
          spellCheck={false}
          placeholder={t('endpointScriptPlaceholder')}
          onChange={(event) =>
            onChange({
              ...draft,
              postResponseScript: event.target.value === '' ? null : event.target.value,
            })
          }
        />
      </label>
    </div>
  );
}
