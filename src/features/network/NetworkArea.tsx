import type { MessageKey } from '../../i18n';
import { NetworkPanel } from './NetworkPanel';
import type { NetworkController } from './useNetworkController';

interface Props {
  t: (key: MessageKey) => string;
  desktopReady: boolean;
  controller: NetworkController;
}

export function NetworkArea({ t, desktopReady, controller }: Props) {
  return (
    <div className="network-area">
      <button
        type="button"
        ref={controller.panelButtonRef}
        className={
          controller.dirty
            ? 'outline-button small-button network-toggle-button is-dirty'
            : 'outline-button small-button network-toggle-button'
        }
        disabled={!desktopReady}
        aria-expanded={controller.panelOpen}
        aria-controls="network-panel"
        aria-label={t('network')}
        title={t('network')}
        onClick={(event) => controller.togglePanel(event.currentTarget)}
      >
        {t('network')}
      </button>
      {controller.panelOpen ? (
        <NetworkPanel t={t} desktopReady={desktopReady} controller={controller} />
      ) : null}
    </div>
  );
}
