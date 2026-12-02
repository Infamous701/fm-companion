import { MIN_COMPARE } from "../lib/compare";
import { useCompareTray } from "../lib/compareTray";
import { CompareSheet } from "./CompareSheet";
import { Drawer } from "./Drawer";

export { CompareTrayBar } from "./CompareTrayBar";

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
