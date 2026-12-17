import { ExternalLink, X } from "lucide-react";
import type { UpdateInfo } from "../bindings";
import { useTranslation } from "../i18n";
import { api } from "../lib/api";
import { Modal } from "./Modal";

/**
 * Focused popup showing the highlights for an available app update, with a link to the full
 * changelog on the website and a one-click Update now action.
 */
export function ReleaseNotesModal({
  info,
  notes,
  onClose,
  onUpdate,
}: {
  info: UpdateInfo;
  notes: string[];
  onClose: () => void;
  onUpdate: () => void;
}) {
  const { t } = useTranslation();
  return (
    <Modal
      onClose={onClose}
      backdropClassName="release-notes-backdrop"
      className="release-notes-modal"
      ariaLabelledBy="release-notes-title"
    >
      {(close) => (
        <>
          <div className="release-notes-head">
            <div className="release-notes-heading">
              <h2 id="release-notes-title">{t("banners.update.modalTitle", { version: info.version })}</h2>
              <span className="release-notes-versions">
                {info.current_version} &rarr; {info.version}
              </span>
            </div>
            <button type="button" className="icon-btn" aria-label={t("common.close")} onClick={close}>
              <X size={16} />
            </button>
          </div>
          <div className="release-notes-body">
            <ul className="release-notes-list">
              {notes.map((line, i) => (
                <li key={i}>{line}</li>
              ))}
            </ul>
          </div>
          <div className="release-notes-foot">
            <button type="button" className="btn quiet release-notes-changelog" onClick={() => void api.openChangelog()}>
              <span>{t("banners.update.fullChangelog")}</span>
              <ExternalLink size={13} aria-hidden="true" />
            </button>
            <div className="release-notes-actions">
              <button type="button" className="btn" onClick={close}>
                {t("common.close")}
              </button>
              <button
                type="button"
                className="btn primary"
                onClick={() => {
                  close();
                  onUpdate();
                }}
              >
                {t("banners.update.updateNow")}
              </button>
            </div>
          </div>
        </>
      )}
    </Modal>
  );
}
