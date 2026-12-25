import type { RefObject } from 'react';
import type {
  AuthConfig,
  EndpointDto,
  EffectiveEndpointDto,
  RequestDraft,
} from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { RequestAuthControl } from '../auth/RequestAuthControl';
import { injectedHeaderName } from '../auth/authModel';
import { endpointAuthSummary } from './endpointPlaceholderModel';

interface Props {
  draft: RequestDraft;
  savedEndpoint: EndpointDto | null;
  effective: EffectiveEndpointDto | null;
  configs: AuthConfig[];
  panelOpen: boolean;
  manageButtonRef: RefObject<HTMLButtonElement | null>;
  onTogglePanel: (trigger: HTMLElement) => void;
  disabled: boolean;
  t: (key: MessageKey) => string;
  onChange: (draft: RequestDraft) => void;
}

function sourceLabel(
  source: 'request' | 'folder' | 'collection' | 'none',
  t: (key: MessageKey) => string,
) {
  if (source === 'request') return t('endpointAuthSourceEndpoint');
  if (source === 'folder') return t('endpointAuthSourceFolder');
  if (source === 'collection') return t('endpointAuthSourceCollection');
  return t('endpointAuthNone');
}

/** Auth selection via the shared RequestAuthControl plus endpoint effective-source status. */
export function EndpointAuthPanel({
  draft,
  savedEndpoint,
  effective,
  configs,
  panelOpen,
  manageButtonRef,
  onTogglePanel,
  disabled,
  t,
  onChange,
}: Props) {
  const summary =
    savedEndpoint !== null && effective !== null
      ? endpointAuthSummary(savedEndpoint, effective, configs)
      : null;
  const sourceText =
    summary === null
      ? t('endpointLoading')
      : summary.authId === null
        ? summary.source === 'none'
          ? t('endpointAuthNone')
          : `${sourceLabel(summary.source, t)} · ${t('endpointAuthNone')}`
        : summary.authName !== null
          ? `${sourceLabel(summary.source, t)} · ${summary.authName} (${summary.authId})`
          : `${sourceLabel(summary.source, t)} · ${summary.authId}`;
  const draftMode = draft.authMode ?? 'inherit';
  const missingDraftConfig =
    draftMode === 'config' &&
    (draft.authRef === null || !configs.some((config) => config.id === draft.authRef));
  const effectiveConfig =
    summary?.authId !== null && summary?.authId !== undefined
      ? (configs.find((config) => config.id === summary.authId) ?? null)
      : null;
  const conflictHeader = injectedHeaderName(effectiveConfig);
  const hasHeaderConflict =
    conflictHeader !== null &&
    draft.headers.some(
      (header) => header.enabled && header.key.toLowerCase() === conflictHeader.toLowerCase(),
    );

  return (
    <div className="endpoint-auth-panel">
      <RequestAuthControl
        t={t}
        desktopReady={!disabled}
        draft={draft}
        configs={configs}
        panelOpen={panelOpen}
        manageButtonRef={manageButtonRef}
        onTogglePanel={onTogglePanel}
        onChange={(patch) =>
          onChange({
            ...draft,
            ...(patch.authMode !== undefined ? { authMode: patch.authMode } : {}),
            ...(patch.authRef !== undefined ? { authRef: patch.authRef } : {}),
          })
        }
      />
      <section
        className="request-auth-status endpoint-auth-status"
        aria-live="polite"
        aria-label={t('authEffectiveSource')}
      >
        <span className="request-auth-effective-label">{t('authEffectiveSource')}</span>
        <span className="request-auth-effective-value">{sourceText}</span>
        {missingDraftConfig ? (
          <span className="request-auth-warning" data-auth-warning="missing">
            {t('authMissingConfig')}
          </span>
        ) : null}
        {hasHeaderConflict ? (
          <span
            className="request-auth-warning"
            data-auth-warning="conflict"
            title={t('authHeaderConflictDesc')}
          >
            {t('authHeaderConflict')}
          </span>
        ) : null}
      </section>
      <p className="endpoint-panel-hint">{t('endpointAuthInheritHint')}</p>
    </div>
  );
}
