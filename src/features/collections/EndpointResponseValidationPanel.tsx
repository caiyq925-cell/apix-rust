import { useEffect, useRef, useState } from 'react';
import { desktopClient } from '../../contract/client';
import type {
  ApiError,
  ResponseMapValidateResponse,
  ResponseValidationTarget,
} from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { toApiError } from '../../workbench';
import { invalidStatusResult, parseValidationStatus } from './responseValidationModel';

interface Props {
  collectionId: string;
  endpointId: string;
  initialStatusCode: number;
  disabled: boolean;
  desktopReady: boolean;
  t: (key: MessageKey) => string;
}

const TARGET_KEYS: Record<ResponseValidationTarget, MessageKey> = {
  status: 'responseValidateTargetStatus',
  headers: 'responseValidateTargetHeaders',
  body: 'responseValidateTargetBody',
  contract: 'responseValidateTargetContract',
};

/** Read-only validation of one manual response against the persisted ResponseMap entry. */
export function EndpointResponseValidationPanel({
  collectionId,
  endpointId,
  initialStatusCode,
  disabled,
  desktopReady,
  t,
}: Props) {
  const [statusText, setStatusText] = useState(String(initialStatusCode));
  const [headersText, setHeadersText] = useState('{}');
  const [bodyText, setBodyText] = useState('{}');
  const [running, setRunning] = useState(false);
  const [result, setResult] = useState<ResponseMapValidateResponse | null>(null);
  const [error, setError] = useState<ApiError | null>(null);
  const requestSeq = useRef(0);

  useEffect(() => {
    if (!disabled) return;
    requestSeq.current += 1;
    setRunning(false);
    setResult(null);
    setError(null);
  }, [disabled]);

  useEffect(
    () => () => {
      requestSeq.current += 1;
    },
    [],
  );

  const submit = async () => {
    if (disabled || !desktopReady || running) return;
    const statusCode = parseValidationStatus(statusText);
    if (statusCode === null) {
      setError(null);
      setResult(invalidStatusResult(t('responseValidateStatusInvalid')));
      return;
    }
    const seq = ++requestSeq.current;
    setRunning(true);
    setResult(null);
    setError(null);
    try {
      const next = await desktopClient.responseMapValidate({
        collectionId,
        endpointId,
        statusCode,
        headersJson: headersText,
        bodyJson: bodyText,
      });
      if (seq !== requestSeq.current) return;
      setResult(next);
    } catch (caught: unknown) {
      if (seq !== requestSeq.current) return;
      setError(toApiError(caught));
    } finally {
      if (seq === requestSeq.current) setRunning(false);
    }
  };

  const state = disabled
    ? 'disabled'
    : running
      ? 'running'
      : result !== null
        ? result.passed
          ? 'passed'
          : 'failed'
        : 'idle';

  return (
    <section
      className="response-validation"
      data-response-validation={state}
      aria-label={t('responseValidateTitle')}
    >
      <div className="response-validation-header">
        <strong>{t('responseValidateTitle')}</strong>
        <span className="response-validation-hint">
          {disabled ? t('responseValidateSaveFirst') : t('responseValidateHint')}
        </span>
      </div>
      <div className="response-validation-fields">
        <label className="response-validation-field response-validation-status">
          <span>{t('responseValidateStatus')}</span>
          <input
            type="text"
            inputMode="numeric"
            aria-label={t('responseValidateStatus')}
            value={statusText}
            disabled={disabled || running}
            onChange={(event) => setStatusText(event.target.value)}
          />
        </label>
        <label className="response-validation-field response-validation-headers">
          <span>{t('responseValidateHeaders')}</span>
          <textarea
            aria-label={t('responseValidateHeaders')}
            value={headersText}
            disabled={disabled || running}
            spellCheck={false}
            onChange={(event) => setHeadersText(event.target.value)}
          />
        </label>
        <label className="response-validation-field response-validation-body">
          <span>{t('responseValidateBody')}</span>
          <textarea
            aria-label={t('responseValidateBody')}
            value={bodyText}
            disabled={disabled || running}
            spellCheck={false}
            onChange={(event) => setBodyText(event.target.value)}
          />
        </label>
      </div>
      <div className="response-validation-actions">
        <button
          type="button"
          className="outline-button small-button response-validation-submit"
          disabled={disabled || !desktopReady || running}
          onClick={() => void submit()}
        >
          {running ? t('responseValidateRunning') : t('responseValidateSubmit')}
        </button>
      </div>
      {error !== null ? (
        <div
          className="response-validation-result is-error"
          role="alert"
          data-validation-result="error"
        >
          {error.message.length > 0 ? error.message : t('responseValidateRequestFailed')}
        </div>
      ) : null}
      {result !== null ? (
        <div
          className={
            result.passed
              ? 'response-validation-result is-passed'
              : 'response-validation-result is-failed'
          }
          role={result.passed ? 'status' : 'alert'}
          data-validation-result={result.passed ? 'passed' : 'failed'}
        >
          <div className="response-validation-summary">
            <strong>
              {result.passed ? t('responseValidatePassed') : t('responseValidateFailed')}
            </strong>
            {result.passed ? <span>HTTP {result.statusCode}</span> : null}
          </div>
          {!result.passed && result.issues.length > 0 ? (
            <ul className="response-validation-issues">
              {result.issues.map((issue, index) => (
                <li
                  key={`${issue.target}-${issue.path}-${index}`}
                  data-issue-target={issue.target}
                  data-issue-path={issue.path}
                >
                  <span className="response-validation-target">{t(TARGET_KEYS[issue.target])}</span>
                  <code>{issue.path}</code>
                  <span>{issue.message}</span>
                </li>
              ))}
            </ul>
          ) : null}
        </div>
      ) : null}
    </section>
  );
}
