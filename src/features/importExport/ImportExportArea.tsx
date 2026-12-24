import type { MessageKey } from '../../i18n';
import { ImportExportPanel } from './ImportExportPanel';
import type { ImportExportController } from './useImportExportController';

interface Props {
  t: (key: MessageKey) => string;
  desktopReady: boolean;
  controller: ImportExportController;
}

export function ImportExportArea({ t, desktopReady, controller }: Props) {
  return (
    <div className="import-export-area">
      <button
        type="button"
        ref={controller.panelButtonRef}
        className="outline-button small-button import-export-toggle-button"
        disabled={!desktopReady}
        aria-expanded={controller.panelOpen}
        aria-controls="import-export-panel"
        aria-label={t('importExport')}
        title={t('importExport')}
        onClick={(event) => controller.togglePanel(event.currentTarget)}
      >
        {t('importExport')}
      </button>
      {controller.panelOpen ? (
        <ImportExportPanel t={t} desktopReady={desktopReady} controller={controller} />
      ) : null}
    </div>
  );
}
