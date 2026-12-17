import { useCallback, useEffect, useState } from "react";
import type { ScanInfo } from "../bindings";
import { useTranslation } from "../i18n";
import { api } from "../lib/api";
import { cardRows, chipText, chipTitle } from "../lib/clubChip";
import { useApp } from "../lib/context";
import { describeScan } from "../lib/scanBar";
import { Badge } from "./Badge";
import { DatabaseIcon, RefreshIcon, SquadIcon } from "./Icons";
import { Popover } from "./Popover";
import type { View } from "./TopBar";

/**
 * Which career the app is showing, at the right of the top bar: the club's badge and name (or the manager's, between
 * jobs) and the in-game date. A click opens a card with the manager, the save, the game and the last scan, and buttons
 * to the Squad screen, a new scan and the Database screen (Alt+6). Escape or a click outside closes it. Before the
 * first scan the plain Database button stands in for it.
 */
export function ClubChip({ view, onView }: { view: View; onView: (v: View) => void }) {
  const { t } = useTranslation();
  const { dataVersion, scan: status, rescan } = useApp();
  const [scan, setScan] = useState<ScanInfo | null | undefined>(undefined);
  const [open, setOpen] = useState(false);
  const close = useCallback(() => setOpen(false), []);

  useEffect(() => {
    let cancelled = false;
    api
      .latestScan()
      .then((s) => !cancelled && setScan(s))
      .catch(() => !cancelled && setScan(null));
    return () => {
      cancelled = true;
    };
  }, [dataVersion]);

  const text = chipText(scan);
  if (!scan || !text) {
    if (scan === undefined) return null;
    return (
      <button
        type="button"
        className="btn icon quiet top-db"
        aria-current={view === "summary" ? "page" : undefined}
        onClick={() => onView("summary")}
        aria-label={t("nav.database")}
        title={t("clubChip.databaseTitle")}
      >
        <DatabaseIcon />
      </button>
    );
  }

  const canUpdate = describeScan(status)?.canUpdate ?? false;
  const go = (v: View) => {
    setOpen(false);
    onView(v);
  };
  return (
    <div className="anchor club-chip-anchor">
      <button
        type="button"
        className={open || view === "summary" ? "club-chip on" : "club-chip"}
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-current={view === "summary" ? "page" : undefined}
        title={chipTitle(text)}
        onClick={() => setOpen((o) => !o)}
      >
        {text.hasClub ? <Badge kind="club" uid={scan.my_club_uid} name={text.title} className="club-chip-badge" /> : null}
        <span className="club-chip-name">{text.title}</span>
        {text.detail && <span className="club-chip-detail">{text.detail}</span>}
      </button>
      {open && (
        <Popover onClose={close} align="right" label={t("clubChip.yourSave")}>
          <div className="club-card">
            <div className="club-card-head">
              {text.hasClub && <Badge kind="club" uid={scan.my_club_uid} name={text.title} className="club-card-badge" />}
              <div>
                <div className="club-card-title">{text.hasClub ? text.title : t("clubChip.noClub")}</div>
                {text.hasClub && scan.my_club_league && <div className="club-card-sub">{scan.my_club_league}</div>}
                {!text.hasClub && <div className="club-card-sub">{t("clubChip.noClubSub")}</div>}
              </div>
            </div>
            <dl className="club-card-facts">
              {cardRows(scan).map((r) => (
                <div key={r.label} className="club-card-row">
                  <dt>{r.label}</dt>
                  <dd>
                    {r.value}
                    {r.note && <span className={r.tone ? `club-card-note ${r.tone}` : "club-card-note"}> · {r.note}</span>}
                  </dd>
                </div>
              ))}
            </dl>
            <div className="club-card-actions">
              {text.hasClub && (
                <button type="button" className="btn primary" onClick={() => go("squad")}>
                  <SquadIcon /> {t("clubChip.openSquad")}
                </button>
              )}
              <button
                type="button"
                className="btn"
                disabled={!canUpdate}
                onClick={() => {
                  setOpen(false);
                  rescan();
                }}
              >
                <RefreshIcon /> {t("clubChip.updateNow")}
              </button>
              <button type="button" className="btn" onClick={() => go("summary")}>
                <DatabaseIcon /> {t("clubChip.databaseDetails")}
              </button>
            </div>
          </div>
        </Popover>
      )}
    </div>
  );
}
