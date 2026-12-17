import { useState } from "react";
import { useTranslation } from "../i18n";
import { updates } from "../lib/appUpdates";
import { bannerShows, parseReleaseNotes, percent, useUpdateState } from "../lib/updates";
import { ReleaseNotesModal } from "./ReleaseNotesModal";

/**
 * The banner over the screens when a newer version is on the website: Update now (downloads, checks and installs it;
 * the app closes and the new version starts), What's new (when release notes are included), or Later (hidden for that
 * version until the app restarts; Settings > Help & About still offers it). While installing it shows the download's
 * progress; a failed install says why.
 */
export function UpdateBanner() {
  const { t } = useTranslation();
  const { state, dismissed } = useUpdateState(updates);
  const [notesOpen, setNotesOpen] = useState(false);
  if (!bannerShows(state, dismissed)) return null;

  if (state.kind === "installing") {
    const pct = percent(state.progress);
    return (
      <div className="banner info" role="status" aria-live="polite">
        <span>
          <strong>{t("banners.update.updatingHeading", { version: state.info.version })}</strong>{" "}
          {pct === null ? t("banners.update.downloading") : t("banners.update.downloadingPct", { pct })}{" "}
          {t("banners.update.restartNote")}
        </span>
        {pct !== null && (
          <span className="update-meter" aria-hidden="true">
            <span style={{ width: `${pct}%` }} />
          </span>
        )}
      </div>
    );
  }

  if (state.kind === "error") {
    return (
      <div className="banner warn" role="alert">
        <span>
          <strong>{t("banners.update.errorHeading")}</strong> {t("banners.update.errorBody")}
        </span>
        <span className="banner-actions">
          <button type="button" className="btn quiet" onClick={() => updates.dismiss()}>
            {t("common.later")}
          </button>
          <button type="button" className="btn" onClick={() => void updates.install()}>
            {t("common.retry")}
          </button>
        </span>
      </div>
    );
  }

  if (state.kind !== "available") return null;
  const notes = parseReleaseNotes(state.info.notes);
  return (
    <>
      <div className="banner info" role="status">
        <span>
          <strong>{t("banners.update.availableHeading", { version: state.info.version })}</strong>{" "}
          {t("banners.update.availableBody", { current: state.info.current_version })}
        </span>
        <span className="banner-actions">
          {notes.length > 0 && (
            <button type="button" className="btn quiet" onClick={() => setNotesOpen(true)}>
              {t("banners.update.whatsNew")}
            </button>
          )}
          <button type="button" className="btn quiet" onClick={() => updates.dismiss()}>
            {t("common.later")}
          </button>
          <button type="button" className="btn" onClick={() => void updates.install()}>
            {t("banners.update.updateNow")}
          </button>
        </span>
      </div>
      {notesOpen && notes.length > 0 && (
        <ReleaseNotesModal
          info={state.info}
          notes={notes}
          onClose={() => setNotesOpen(false)}
          onUpdate={() => void updates.install()}
        />
      )}
    </>
  );
}
