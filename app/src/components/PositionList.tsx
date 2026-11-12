import type { NamedValue } from "../bindings";
import { positionName } from "../lib/positionNames";
import { isTopRating, ratingBand } from "../lib/ratings";

/**
 * The positions a player is rated for, one per row: the code, the full name, and the 1-20 rating in its band
 * colour. `positions` are already the ones worth showing, highest rating first; the best one's name is in bold.
 */
export function PositionList({ positions, best }: { positions: NamedValue[]; best: string | null }) {
  if (positions.length === 0) return <p className="muted position-none">none rated 10 or more</p>;
  return (
    <ul className="position-list">
      {positions.map((x) => (
        <li key={x.name} className={x.name === best ? "best" : undefined}>
          <span className="pos">{x.name}</span>
          <span className="position-name">{positionName(x.name)}</span>
          <strong className={`rated ${ratingBand(x.value)}${isTopRating(x.value) ? " top" : ""}`}>{x.value}</strong>
        </li>
      ))}
    </ul>
  );
}
