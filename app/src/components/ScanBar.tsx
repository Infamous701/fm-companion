import { useApp } from "../lib/context";
import { describeScan } from "../lib/scanBar";

/** One line under the header: the state of the connection to the game, with an Update button. */
export function ScanBar() {
  const { scan, rescan } = useApp();
  const view = describeScan(scan);
  if (!view) return null;
  return (
    <div className={`scanbar ${view.tone}`} role={view.tone === "problem" ? "alert" : "status"}>
      <div className="scanbar-inner">
        <span className="scanbar-text">
          <strong>{view.text}</strong>
          {view.detail ? <span className="muted small"> {view.detail}</span> : null}
        </span>
        {view.progress !== undefined && (
          <progress className="scanbar-progress" value={view.progress} max={1} aria-label="Scan progress" />
        )}
        <button className="btn" onClick={rescan} disabled={!view.canUpdate}>
          Update from the game
        </button>
      </div>
    </div>
  );
}
