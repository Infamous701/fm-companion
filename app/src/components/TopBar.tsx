import { useEffect, useState, type ReactNode } from "react";
import type { Theme } from "../lib/theme";
import { useApp } from "../lib/context";
import { describeScan } from "../lib/scanBar";
import type { SearchAsk } from "../lib/search";
import { SearchBar } from "./SearchBar";
import icon from "../assets/fmc-icon.png";
import { ClubsIcon, DatabaseIcon, PlayersIcon, RefreshIcon, SettingsIcon, StaffIcon, StarIcon, VerifyIcon } from "./Icons";
import { SettingsDialog } from "./SettingsDialog";

export type View = "players" | "staff" | "clubs" | "shortlists" | "verify" | "summary";

const LINKS: { view: View; label: string; icon: ReactNode }[] = [
  { view: "players", label: "Players", icon: <PlayersIcon /> },
  { view: "staff", label: "Staff", icon: <StaffIcon /> },
  { view: "clubs", label: "Clubs", icon: <ClubsIcon /> },
  { view: "shortlists", label: "Shortlists", icon: <StarIcon size={18} /> },
  { view: "verify", label: "Verify data", icon: <VerifyIcon /> },
  { view: "summary", label: "Database", icon: <DatabaseIcon /> },
];

/** The brand, the links to every screen, the search, the connection to the game, and the settings (a gear, or Ctrl+,). */
export function TopBar({ view, onView, theme, onTheme, onRequest }: {
  view: View;
  onView: (v: View) => void;
  theme: Theme;
  onTheme: (t: Theme) => void;
  onRequest: (r: SearchAsk) => void;
}) {
  const [settingsOpen, setSettingsOpen] = useState(false);
  // Ctrl+, opens the settings, as in most desktop apps
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "," && (e.ctrlKey || e.metaKey) && !e.altKey) {
        e.preventDefault();
        setSettingsOpen(true);
      }
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, []);
  return (
    <header className="topnav">
      <div className="top-left">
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
      </div>
      <SearchBar onRequest={onRequest} view={view} />
      <div className="top-right">
        <ScanPill />
        <button className="btn icon quiet" onClick={() => setSettingsOpen(true)} aria-label="Settings" title="Settings (Ctrl+,)">
          <SettingsIcon />
        </button>
      </div>
      {settingsOpen && <SettingsDialog theme={theme} onTheme={onTheme} onClose={() => setSettingsOpen(false)} />}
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
      title={[v.text.replace(/\.$/, ""), v.detail].filter(Boolean).join(". ")}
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
