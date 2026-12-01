import { MAX_COMPARE, MIN_COMPARE } from "../lib/compare";
import { useCompareTray } from "../lib/compareTray";
import { CompareSheet } from "./CompareSheet";
import { CloseIcon } from "./Icons";
import { Drawer } from "./Drawer";

/**
 * The compare tray, in the count row of the Players, Staff and Clubs screens (between the count and the toolbar) while
 * people are picked for a comparison: their names (a cross takes one out), Compare once there are two, and Clear. It
 * draws nothing while the tray is empty.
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

/**
 * The tray's comparison, in its own wide drawer over whatever screen is showing (it belongs to the app, not to the
 * screen with the bar); a name in it opens that person's profile (`onOpen`).
 */
export function CompareTraySheet({ onOpen }: { onOpen: (kind: "player" | "staff", uid: number) => void }) {
  const tray = useCompareTray();
  if (!tray.open || tray.items.length < MIN_COMPARE) return null;
  const kind = tray.items[0].kind;
  return (
    <Drawer title={`Compare ${kind === "player" ? "players" : "staff"}`} wide closeLabel="Close the comparison" onClose={() => tray.setOpen(false)}>
      <CompareSheet
        kind={kind}
        uids={tray.items.map((i) => i.uid)}
        onClose={() => tray.setOpen(false)}
        onRemoved={tray.remove}
        onOpen={(uid) => {
          tray.setOpen(false);
          onOpen(kind, uid);
        }}
      />
    </Drawer>
  );
}
