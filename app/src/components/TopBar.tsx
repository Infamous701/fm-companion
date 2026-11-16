import type { ReactNode } from "react";
import type { Theme } from "../lib/theme";
import { useApp } from "../lib/context";
import { describeScan } from "../lib/scanBar";
import type { SearchAsk } from "../lib/search";
import { CurrencyPicker } from "./CurrencyPicker";
import { SearchBar } from "./SearchBar";
import icon from "../assets/fmc-icon.png";
import { ClubsIcon, DatabaseIcon, PlayersIcon, RefreshIcon, StaffIcon, VerifyIcon } from "./Icons";
import { ThemePicker } from "./ThemePicker";

export type View = "players" | "staff" | "clubs" | "verify" | "summary";

const LINKS: { view: View; label: string; icon: ReactNode }[] = [
  { view: "players", label: "Players", icon: <PlayersIcon /> },
  { view: "staff", label: "Staff", icon: <StaffIcon /> },
  { view: "clubs", label: "Clubs", icon: <ClubsIcon /> },
  { view: "verify", label: "Verify data", icon: <VerifyIcon /> },
  { view: "summary", label: "Database", icon: <DatabaseIcon /> },
];

/** The brand, the links to every screen, the money setting, the theme and the connection to the game. */
export function TopBar({ view, onView, theme, onTheme, onRequest }: {
  view: View;
  onView: (v: View) => void;
  theme: Theme;
  onTheme: (t: Theme) => void;
  onRequest: (r: SearchAsk) => void;
}) {
  return (
    <header className="topnav">
      <div className="brand">
        <img className="brand-mark" src={icon} alt="" width={36} height={36} />
        <div className="brand-name">
          FM
          <span>Companion</span>
        </div>
      </div>
      <nav className="top-links" aria-label="Main">
        {LINKS.map((l) => (
          <button
            key={l.view}
            className={view === l.view ? "top-link active" : "top-link"}
            aria-current={view === l.view ? "page" : undefined}
            onClick={() => onView(l.view)}
          >
            {l.icon}
            {l.label}
          </button>
        ))}
      </nav>
      <SearchBar onRequest={onRequest} view={view} />
      <CurrencyPicker />
      <ThemePicker theme={theme} onChange={onTheme} />
      <ScanPill />
    </header>
  );
}

/** The connection to the game, small: a light, a few words, and a button to refresh. */
function ScanPill() {
  const { scan, rescan } = useApp();
  const v = describeScan(scan);
  if (!v) return null;
  return (
    <div
      className={`scan-pill ${v.tone}`}
      role={v.tone === "problem" ? "alert" : "status"}
      title={[v.text, v.detail].filter(Boolean).join(". ")}
    >
      <span className="scan-dot" aria-hidden="true" />
      <span className="scan-pill-text">{v.short}</span>
      <button className="btn icon quiet" onClick={rescan} disabled={!v.canUpdate} aria-label="Update from the game" title="Update from the game">
        <RefreshIcon />
      </button>
      {v.progress !== undefined && <progress value={v.progress} max={1} aria-label="Scan progress" />}
    </div>
  );
}
