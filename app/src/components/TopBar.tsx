import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { useTranslation } from "../i18n";
import type { ThemePrefs } from "../lib/theme";
import { useApp } from "../lib/context";
import { useGlobalLoading } from "../lib/loading";
import { hasBlockingModal } from "../lib/useFocusTrap";
import { describeScan } from "../lib/scanBar";
import type { SearchAsk } from "../lib/search";
import { SearchBar } from "./SearchBar";
import icon from "../assets/fmc-icon.png";
import { ClubChip } from "./ClubChip";
import { ClubsIcon, DatabaseIcon, PlayersIcon, RefreshIcon, SettingsIcon, SquadIcon, StaffIcon, StarIcon } from "./Icons";
import { SettingsDialog } from "./SettingsDialog";

export type View = "players" | "staff" | "clubs" | "squad" | "shortlists" | "summary";

/** The screens, in the order of their Alt+number keys; the Database screen is not one of the links (the club chip
 * at the right end opens it, or the Database button before the first scan), but keeps the last key. */
const LINKS: { view: View; labelKey: string; icon: ReactNode }[] = [
  { view: "players", labelKey: "nav.players", icon: <PlayersIcon /> },
  { view: "staff", labelKey: "nav.staff", icon: <StaffIcon /> },
  { view: "clubs", labelKey: "nav.clubs", icon: <ClubsIcon /> },
  { view: "squad", labelKey: "nav.squad", icon: <SquadIcon /> },
  { view: "shortlists", labelKey: "nav.shortlists", icon: <StarIcon size={18} /> },
  { view: "summary", labelKey: "nav.database", icon: <DatabaseIcon /> },
];


/** The brand, the links to every screen, the search, the club chip (your club and the in-game date; its card leads to
 * the Database screen, Alt+6), the connection to the game, and the settings (a gear, or Ctrl+,). */
export function TopBar({ view, onView, theme, onTheme, onRequest }: {
  view: View;
  onView: (v: View) => void;
  theme: ThemePrefs;
  onTheme: (t: ThemePrefs) => void;
  onRequest: (r: SearchAsk) => void;
}) {
  const { t } = useTranslation();
  const [settingsOpen, setSettingsOpen] = useState(false);
  const loading = useGlobalLoading();
  const navRef = useRef<HTMLElement>(null);
  const barRef = useRef<HTMLElement>(null);
  const [indicator, setIndicator] = useState<{ left: number; width: number; ready: boolean }>({ left: 0, width: 0, ready: false });

  useLayoutEffect(() => {
    const nav = navRef.current;
    if (!nav) return;
    const measure = () => {
      const active = nav.querySelector<HTMLButtonElement>(".top-link.active");
      // no link is lit on the Database screen (its button is at the right end): the underline goes
      if (!active) {
        setIndicator({ left: 0, width: 0, ready: false });
        return;
      }
      const left = active.offsetLeft + 10;
      const width = Math.max(0, active.offsetWidth - 20);
      setIndicator((prev) => ({ left, width, ready: prev.width > 0 }));
    };
    measure();
    const ro = typeof ResizeObserver === "function" ? new ResizeObserver(measure) : null;
    ro?.observe(nav);
    return () => ro?.disconnect();
  }, [view]);
  // both ends of the bar are kept as wide as the wider one (--end-w), so the search box is in the middle of the window
  useLayoutEffect(() => {
    const bar = barRef.current;
    const ends = bar ? [...bar.querySelectorAll<HTMLElement>(".top-left, .top-right")] : [];
    if (!bar || ends.length === 0) return;
    const measure = () => {
      const w = Math.ceil(Math.max(...ends.map((e) => e.offsetWidth)));
      if (bar.style.getPropertyValue("--end-w") !== `${w}px`) bar.style.setProperty("--end-w", `${w}px`);
    };
    measure();
    const ro = typeof ResizeObserver === "function" ? new ResizeObserver(measure) : null;
    for (const e of ends) ro?.observe(e);
    return () => ro?.disconnect();
  }, []);
  // Ctrl+, opens the settings; Alt+1..Alt+6 switches top-level screens (not behind Settings or StartScreen)
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (hasBlockingModal()) return;
      if (e.key === "," && (e.ctrlKey || e.metaKey) && !e.altKey) {
        e.preventDefault();
        setSettingsOpen(true);
      } else if (e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey && e.key >= "1" && e.key <= String(LINKS.length)) {
        const target = LINKS[Number(e.key) - 1];
        if (target) {
          e.preventDefault();
          onView(target.view);
        }
      }
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [onView]);
  return (
    <header className="topnav" ref={barRef}>
      <div className="top-left">
        <div className="brand">
          <img className="brand-mark" src={icon} alt="" width={36} height={36} />
          <div className="brand-name">
            FM
            <span>Companion</span>
          </div>
        </div>
        <nav className="top-links" aria-label={t("nav.main")} ref={navRef}>
          {LINKS.map((l, i) => {
            if (l.view === "summary") return null;
            const label = t(l.labelKey);
            return (
              <button
                key={l.view}
                className={view === l.view ? "top-link active" : "top-link"}
                aria-current={view === l.view ? "page" : undefined}
                title={`${label} (Alt+${i + 1})`}
                onClick={() => onView(l.view)}
              >
                {l.icon}
                <span className="top-link-label">{label}</span>
              </button>
            );
          })}
          {indicator.width > 0 && (
            <span
              className={indicator.ready ? "top-indicator ready" : "top-indicator"}
              aria-hidden="true"
              style={{ transform: `translateX(${indicator.left}px)`, width: `${indicator.width}px` }}
            />
          )}
        </nav>
      </div>
      <SearchBar onRequest={onRequest} view={view} />
      <div className="top-right">
        <ClubChip view={view} onView={onView} />
        <ScanPill />
        <button type="button" className="btn icon quiet" onClick={() => setSettingsOpen(true)} aria-label={t("nav.settings")} title={t("nav.settingsShortcut")}>
          <SettingsIcon />
        </button>
      </div>
      {settingsOpen && <SettingsDialog theme={theme} onTheme={onTheme} onClose={() => setSettingsOpen(false)} />}
      {loading && <div className="topnav-loader" role="progressbar" aria-label={t("nav.loading")} />}
    </header>
  );
}

/** The connection to the game, small: a light, a few words, and a button to refresh. */
function ScanPill() {
  const { t } = useTranslation();
  const { scan, rescan } = useApp();
  const v = describeScan(scan);
  if (!v) return null;
  return (
    <div
      className={`scan-pill ${v.tone}`}
      role="status"
      title={[v.text.replace(/\.$/, ""), v.detail].filter(Boolean).join(". ")}
    >
      <span className="scan-dot" aria-hidden="true" />
      <span className="scan-pill-text">{v.short}</span>
      <button
        type="button"
        className="btn icon quiet"
        onClick={rescan}
        disabled={!v.canUpdate}
        aria-label={v.tone === "busy" ? t("nav.updatingFromGame") : t("nav.updateFromGame")}
        title={v.tone === "busy" ? t("nav.updatingFromGameEllipsis") : t("nav.updateFromGame")}
      >
        <RefreshIcon />
      </button>
      {v.progress !== undefined && <progress value={v.progress} max={1} aria-label={t("nav.scanProgress")} />}
    </div>
  );
}
