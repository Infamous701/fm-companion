import { reputationBand, reputationFill } from "../lib/reputation";
import { abilityBand } from "../lib/ratings";

/** An ability on the game's 1-200 scale: the number over a bar, coloured by band. */
export function Rating({ n }: { n: number }) {
  return (
    <span className={`rating ${abilityBand(n)}`}>
      <b>{n}</b>
      <i style={{ width: `${Math.min(100, (n / 200) * 100)}%` }} />
    </span>
  );
}

/** A reputation on the game's 0-10,000 scale: the same bar as a rating, on the square-root scale of the profile's bars. */
export function ReputationBar({ n }: { n: number }) {
  return (
    <span className={`rating ${reputationBand(n)}`}>
      <b>{n}</b>
      <i style={{ width: `${reputationFill(n) * 100}%` }} />
    </span>
  );
}
