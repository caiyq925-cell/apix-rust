import type { MessageKey } from '../../i18n';
import { NetworkCertificateControls } from './NetworkCertificateControls';
import { NetworkCookieList } from './NetworkCookieList';
import { NetworkSettingsFields } from './NetworkSettingsFields';
import type { NetworkController } from './useNetworkController';

interface Props {
  t: (key: MessageKey) => string;
  desktopReady: boolean;
  controller: NetworkController;
}

export function NetworkPanel({ t, desktopReady, controller }: Props) {
  const disabled = !desktopReady || controller.loading || controller.saving;
  return (
    <div
      id="network-panel"
      className="network-panel"
      role="dialog"
      aria-label={t('networkPanelTitle')}
      onKeyDown={controller.handlePanelKeyDown}
    >
      <div className="network-panel-header">
        <strong>{t('networkPanelTitle')}</strong>
        <button
          type="button"
          ref={controller.panelCloseRef}
          className="icon-button network-panel-close"
          aria-label={t('networkPanelClose')}
          title={t('networkPanelClose')}
          onClick={controller.requestClosePanel}
        >
          ×
        </button>
      </div>
      <div className="network-panel-toolbar">
        <div className="network-panel-status">
          <span
            className={
              controller.dirty
                ? 'dirty-badge is-dirty network-dirty-badge'
                : 'dirty-badge network-dirty-badge'
            }
          >
            {controller.dirty ? t('networkUnsaved') : t('networkSaved')}
          </span>
          {controller.conflict ? (
            <span className="network-conflict-hint">{t('networkSaveConflict')}</span>
          ) : null}
        </div>
        <div className="network-actions">
          <button
            type="button"
            className="outline-button small-button network-save-button"
            disabled={disabled || !controller.dirty}
            onClick={() => void controller.save()}
          >
            {controller.saving ? t('networkSaving') : t('networkSave')}
          </button>
          <button
            type="button"
            className="outline-button small-button network-revert-button"
            disabled={disabled || !controller.dirty}
            onClick={controller.revert}
          >
            {t('networkRevert')}
          </button>
          {controller.conflict ? (
            <button
              type="button"
              className="outline-button small-button network-reload-button"
              disabled={disabled}
              onClick={controller.reload}
            >
              {t('networkReload')}
            </button>
          ) : null}
        </div>
      </div>
      {controller.loading ? (
        <div className="network-loading">{t('loading')}</div>
      ) : (
        <div className="network-panel-body">
          <NetworkSettingsFields
            t={t}
            settings={controller.settings}
            disabled={disabled}
            onChange={controller.updateDraft}
          />
          <section className="network-section">
            <h3 className="network-section-title">{t('networkTlsSection')}</h3>
            <NetworkCertificateControls
              t={t}
              certificates={controller.certificates}
              disabled={disabled}
              onSet={controller.setCertificate}
              onClear={controller.clearCertificate}
            />
          </section>
          <NetworkCookieList
            t={t}
            cookies={controller.cookies}
            loading={controller.cookieLoading}
            disabled={!desktopReady || controller.saving}
            onRefresh={controller.refreshCookieList}
            onClearAll={() => void controller.clearCookies(null)}
            onClearDomain={(domain) => void controller.clearCookies(domain)}
          />
        </div>
      )}
    </div>
  );
}
