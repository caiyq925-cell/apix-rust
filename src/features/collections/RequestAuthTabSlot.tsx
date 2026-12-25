import type { AuthMode, RequestDraft } from '../../contract/generated';
import type { MessageKey } from '../../i18n';
import type { AuthController } from '../auth/useAuthController';
import { RequestAuthControl } from '../auth/RequestAuthControl';

interface Props {
  hidden: boolean;
  draft: RequestDraft;
  desktopReady: boolean;
  auth: AuthController;
  t: (key: MessageKey) => string;
  onChange: (patch: { authMode?: AuthMode; authRef?: string | null }) => void;
}

/** Tab-strip request auth control slot; hidden while an endpoint tab owns the workspace. */
export function RequestAuthTabSlot({ hidden, draft, desktopReady, auth, t, onChange }: Props) {
  if (hidden) return null;
  return (
    <RequestAuthControl
      t={t}
      desktopReady={desktopReady}
      draft={draft}
      configs={auth.configs}
      panelOpen={auth.panelOpen}
      manageButtonRef={auth.manageButtonRef}
      onTogglePanel={(trigger) => auth.togglePanel(trigger)}
      onChange={onChange}
    />
  );
}
