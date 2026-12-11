import { MAX_COMPARE, MIN_COMPARE } from "../lib/compare";
import { useCompareTray } from "../lib/compareTray";
import { CloseIcon } from "./Icons";

/**
 * The compare tray, shown in list count rows and in the full-page profile's top bar while people are picked for a
 * comparison: their names (a cross takes one out), Compare once there are two, and Clear. Draws nothing while empty.
 */
export function CompareTrayBar() {
  const tray = useCompareTray();
  const n = tray.items.length;
  if (n === 0) return null;
  const noun = tray.items[0]?.kind === "staff" ? "staff" : "players";
  return (
    <div className="cmp-tray" role="region" aria-label="Compare tray">
      <strong className="cmp-tray-count">
        Compare {noun} {n}/{MAX_COMPARE}
      </strong>
      <ul className="cmp-tray-list">
        {tray.items.map((i) => (
          <li key={i.uid} className="cmp-tray-item">
            <span className="cmp-tray-name" title={i.name}>
              {i.name}
            </span>
            <button className="btn quiet icon" onClick={() => tray.remove(i.uid)} aria-label={`Take ${i.name} out of the compare tray`} title="Take out">
              <CloseIcon />
            </button>
          </li>
        ))}
      </ul>
      <button className="btn primary" disabled={n < MIN_COMPARE} onClick={() => tray.setOpen(true)} title={n < MIN_COMPARE ? "Add one more person to compare" : "Compare them side by side"}>
        Compare
      </button>
      <button className="btn quiet" onClick={tray.clear}>
        Clear
      </button>
    </div>
  );
}
