import type { ReactNode } from "react";
import { useApp } from "../lib/context";
import { describeScan } from "../lib/scanBar";
import { DatabaseIcon, PitchMark, PlayersIcon, RefreshIcon, VerifyIcon } from "./Icons";

export type View = "players" | "verify" | "summary";

const ITEMS: { group: string; view: View; label: string; icon: ReactNode }[] = [
  { group: "Browse", view: "players", label: "Players", icon: <PlayersIcon /> },
  { group: "Tools", view: "verify", label: "Verify data", icon: <VerifyIcon /> },
  { group: "Tools", view: "summary", label: "Database", icon: <DatabaseIcon /> },
];

export function Sidebar({ view, onView }: { view: View; onView: (v: View) => void }) {
  return (
    <aside className="sidebar">
      <div className="brand">
        <PitchMark className="brand-mark" />
        <div className="brand-name">
          FM
          <span>Companion</span>
        </div>
      </div>
      <nav className="side-nav" aria-label="Main">
        {ITEMS.map((item, i) => (
          <div key={item.view}>
            {(i === 0 || ITEMS[i - 1].group !== item.group) && <div className="nav-label">{item.group}</div>}
            <button
              className={view === item.view ? "nav-item active" : "nav-item"}
              aria-current={view === item.view ? "page" : undefined}
              onClick={() => onView(item.view)}
            >
              {item.icon}
              {item.label}
            </button>
          </div>
        ))}
      </nav>
      <div className="side-spacer" />
      <ScanStatus />
    </aside>
  );
}

/** The connection to the game, small: a light, a short sentence, and a button to refresh. */
function ScanStatus() {
  const { scan, rescan } = useApp();
  const v = describeScan(scan);
  if (!v) return null;
  return (
    <div className={`scan-status ${v.tone}`} role={v.tone === "problem" ? "alert" : "status"}>
      <div className="row">
        <span className="scan-dot" aria-hidden="true" />
        <span className="scan-title">{v.short}</span>
        <button className="btn icon quiet" onClick={rescan} disabled={!v.canUpdate} aria-label="Update from the game" title="Update from the game">
          <RefreshIcon />
        </button>
      </div>
      {v.progress !== undefined && <progress value={v.progress} max={1} aria-label="Scan progress" />}
      {v.detail && <p className="scan-detail">{v.detail}</p>}
    </div>
  );
}
