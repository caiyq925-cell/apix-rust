import { useRef, useState } from 'react';
import type { NetworkCertificateKind, NetworkCertificateStatus } from '../../contract/generated';
import type { MessageKey } from '../../i18n';

interface Props {
  t: (key: MessageKey) => string;
  certificates: NetworkCertificateStatus;
  disabled: boolean;
  onSet: (kind: NetworkCertificateKind, pem: string) => Promise<boolean>;
  onClear: (kind: NetworkCertificateKind) => Promise<void>;
}

async function readPemFile(file: File): Promise<string> {
  if (typeof file.text === 'function') return file.text();
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result ?? ''));
    reader.onerror = () => reject(reader.error ?? new Error('read failed'));
    reader.readAsText(file);
  });
}

export function NetworkCertificateControls({ t, certificates, disabled, onSet, onClear }: Props) {
  const [readError, setReadError] = useState(false);
  const caInputRef = useRef<HTMLInputElement | null>(null);
  const clientInputRef = useRef<HTMLInputElement | null>(null);

  const handleFile = async (kind: NetworkCertificateKind, file: File | undefined) => {
    if (file === undefined) return;
    setReadError(false);
    try {
      const pem = await readPemFile(file);
      await onSet(kind, pem);
    } catch {
      setReadError(true);
    }
  };

  const rows: Array<{
    kind: NetworkCertificateKind;
    label: string;
    configured: boolean;
    inputRef: React.RefObject<HTMLInputElement | null>;
  }> = [
    {
      kind: 'ca',
      label: t('networkTlsCaLabel'),
      configured: certificates.caConfigured,
      inputRef: caInputRef,
    },
    {
      kind: 'clientIdentity',
      label: t('networkTlsClientIdentityLabel'),
      configured: certificates.clientIdentityConfigured,
      inputRef: clientInputRef,
    },
  ];

  return (
    <div className="network-certificates">
      {rows.map((row) => (
        <div className="network-certificate-row" key={row.kind}>
          <div className="network-certificate-heading">
            <span className="network-certificate-label">{row.label}</span>
            <span
              className={
                row.configured
                  ? 'network-certificate-status is-configured'
                  : 'network-certificate-status'
              }
            >
              {row.configured ? t('networkTlsConfigured') : t('networkTlsNotConfigured')}
            </span>
          </div>
          <div className="network-certificate-actions">
            <input
              ref={row.inputRef}
              type="file"
              accept=".pem,.crt,.cer,.key,text/plain"
              className="network-certificate-input"
              aria-label={`${t('networkTlsChooseFile')} ${row.label}`}
              disabled={disabled}
              onChange={(event) => {
                const file = event.target.files?.[0];
                void handleFile(row.kind, file).finally(() => {
                  if (row.inputRef.current !== null) row.inputRef.current.value = '';
                });
              }}
            />
            <button
              type="button"
              className="outline-button small-button network-certificate-clear"
              aria-label={`${t('networkTlsClear')} ${row.label}`}
              disabled={disabled || !row.configured}
              onClick={() => void onClear(row.kind)}
            >
              {t('networkTlsClear')}
            </button>
          </div>
        </div>
      ))}
      {readError ? <p className="network-risk-warning">{t('networkTlsReadFailed')}</p> : null}
      <p className="network-hint">{t('networkTlsSessionOnly')}</p>
    </div>
  );
}
