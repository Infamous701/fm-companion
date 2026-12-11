import { useApp } from "../lib/context";
import { formatMoney } from "../lib/money";
import { valueFigure, valueKind, valueNote, valueTooltip } from "../lib/valueEstimate";

/**
 * A player's value, the same on every screen: the game's value as it is; for a player who is not for sale (the game
 * gives none) "NFS" and the app's estimate after a "~", its range in the tooltip; "Not for sale" when there is no
 * figure. `note` adds "estimate" after the figure (the profile, which has room). `ca` sets the range's width.
 */
export function PlayerValue({
  value,
  estimate,
  ca,
  notForSale = estimate,
  note = false,
}: {
  value: number | null;
  estimate: boolean;
  ca: number | null;
  notForSale?: boolean;
  note?: boolean;
}) {
  const { money } = useApp();
  const fmt = (pounds: number) => formatMoney(pounds, money);
  const kind = valueKind({ value, value_estimate: estimate });
  if (value == null) return notForSale ? <span className="nfs" title={valueTooltip("none", null, null, fmt)}>Not for sale</span> : null;
  if (kind === "game") return <>{fmt(value)}</>;
  const extra = note ? valueNote(kind) : null;
  return (
    <span className="pv-nfs" title={valueTooltip(kind, value, ca, fmt)}>
      <span className="nfs">NFS</span> <span className="pv-fig">{valueFigure(kind, value, fmt)}</span>
      {extra && <span className="muted"> {extra}</span>}
    </span>
  );
}
