import { useCompareTray } from "../lib/compareTray";
import { trayBlock, trayTitle, type TrayKind } from "../lib/tray";
import { CompareIcon } from "./Icons";

/**
 * Puts a person in the compare tray (or takes them out). Looks and sits like the star: faint until hovered in a list,
 * in the accent colour while the person is in the tray, and disabled (with the reason as its tooltip) when the tray is
 * full or holds the other kind.
 */
export function CompareButton({ uid, name, kind, size }: { uid: number; name: string; kind: TrayKind; size?: number }) {
  const tray = useCompareTray();
  const inTray = tray.items.some((i) => i.uid === uid);
  const blocked = !inTray && trayBlock(tray.items, { uid, kind }) !== null;
  return (
    <button
      type="button"
      className={inTray ? "star cmp-add on" : blocked ? "star cmp-add blocked" : "star cmp-add"}
      aria-pressed={inTray}
      aria-disabled={blocked}
      aria-label={inTray ? `Take ${name} out of the compare tray` : `Add ${name} to the compare tray`}
      title={trayTitle(tray.items, { uid, kind }, name)}
      onClick={(e) => {
        e.stopPropagation();
        if (!blocked) tray.toggle({ uid, kind, name });
      }}
    >
      <CompareIcon size={size} />
    </button>
  );
}
