import { useTranslation } from "../i18n";
import { useApp } from "../lib/context";
import { describeScan } from "../lib/scanBar";
import { NO_CLUB_TEXT, NO_CLUB_TITLE, noClubScanButton } from "../lib/squad";
import { ClubsIcon, NoClubIcon, RefreshIcon } from "./Icons";

/**
 * The Squad screen when the manager has no club in the save: what is missing and why, a Scan again button (the
 * scan pill's Update) and, when the screen can switch views, Browse clubs.
 */
export function NoClubState({ onBrowseClubs }: { onBrowseClubs?: () => void }) {
  const { t } = useTranslation("screens");
  const { scan, rescan } = useApp();
  const button = noClubScanButton(scan, describeScan(scan)?.canUpdate ?? true);
  return (
    <section className="no-club" aria-labelledby="no-club-title">
      <span className="no-club-icon">
        <NoClubIcon />
      </span>
      <h2 id="no-club-title">{NO_CLUB_TITLE}</h2>
      <p>{NO_CLUB_TEXT}</p>
      <div className="no-club-actions">
        <button type="button" className="btn primary" onClick={rescan} disabled={button.disabled}>
          <RefreshIcon />
          {button.label}
        </button>
        {onBrowseClubs && (
          <button type="button" className="btn" onClick={onBrowseClubs}>
            <ClubsIcon />
            {t("noClub.browseClubs")}
          </button>
        )}
      </div>
    </section>
  );
}
