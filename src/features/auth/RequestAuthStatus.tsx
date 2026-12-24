import type { AuthConfig, RequestDraft, WorkspaceOpenResponse } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import { type PendingRequestPlacement, resolveRequestAuthView, sourceLabelKey } from './authModel';

interface Props {
  t: (key: MessageKey) => string;
  draft: RequestDraft;
  configs: AuthConfig[];
  workspace: WorkspaceOpenResponse | null;
  activeCollectionId: string | null;
  pendingPlacement: PendingRequestPlacement | null;
}

/** Persistent status bar in the request pane flow: effective source, missing config, conflicts. */
export function RequestAuthStatus({
  t,
  draft,
  configs,
  workspace,
  activeCollectionId,
  pendingPlacement,
}: Props) {
  const view = resolveRequestAuthView(
    draft,
    configs,
    workspace,
    activeCollectionId,
    pendingPlacement,
  );
  const { summary } = view;
  const sourceText =
    summary.source === 'none'
      ? t('authSourceNone')
      : `${t(sourceLabelKey(summary.source))} · ${summary.authName ?? summary.authId ?? ''}`;

  return (
    <section
      className="request-auth-status"
      aria-live="polite"
      aria-label={t('authEffectiveSource')}
    >
      <span className="request-auth-effective-label">{t('authEffectiveSource')}</span>
      <span className="request-auth-effective-value">{sourceText}</span>
      {summary.missing ? (
        <span className="request-auth-warning" data-auth-warning="missing">
          {t('authMissingConfig')}
        </span>
      ) : null}
      {view.hasHeaderConflict ? (
        <span
          className="request-auth-warning"
          data-auth-warning="conflict"
          title={t('authHeaderConflictDesc')}
        >
          {t('authHeaderConflict')}
        </span>
      ) : null}
    </section>
  );
}
