import { ratingSpots } from "../lib/positionRatings";
import { isTopRating } from "../lib/ratings";
import { SHIRT_PATH, SHIRT_VIEWBOX } from "../lib/shirt";

/**
 * A player's position ratings as a heat-map on the pitch: each position is a shirt coloured by its rating, with the
 * position's code inside (the rating is in the tooltip, and in the list beside the pitch). Positions under 10 are
 * faded, the best position is ringed, and a 20 glows. `ratings` maps a position ("ST") to its 1-20 rating.
 */
export function PositionRatings({
  ratings,
  best,
  picked,
}: {
  ratings: ReadonlyMap<string, number>;
  best: string | null;
  /** The position of the role picked in the roles list, lit up on the pitch. */
  picked?: string;
}) {
  const spots = ratingSpots(ratings, best);
  return (
    <div className="rating-pitch-wrap">
      <div className="pitch" role="img" aria-label="Position ratings on a pitch">
        <svg className="pitch-lines" viewBox="0 0 100 110" preserveAspectRatio="none" aria-hidden="true">
          <rect x="1.5" y="1.5" width="97" height="107" rx="2" />
          <path d="M1.5 55h97" />
          <circle cx="50" cy="55" r="9.5" />
          <rect x="22" y="1.5" width="56" height="16" />
          <rect x="37" y="1.5" width="26" height="6.5" />
          <rect x="22" y="92.5" width="56" height="16" />
          <rect x="37" y="102" width="26" height="6.5" />
        </svg>
        {spots.map((s) => (
          <div
            key={s.position}
            className={[
              "rating-spot",
              s.band ?? "none",
              s.faded ? "faded" : "",
              s.best ? "best" : "",
              s.rating != null && isTopRating(s.rating) ? "top" : "",
              s.position === picked ? "picked" : "",
            ]
              .filter(Boolean)
              .join(" ")}
            style={{ left: `${s.x}%`, top: `${s.y}%` }}
            title={`${s.position}: ${s.rating ?? "not rated"}${s.best ? " (best position)" : ""}${s.position === picked ? " (the picked role)" : ""}`}
          >
            <svg viewBox={SHIRT_VIEWBOX} aria-hidden="true">
              <path d={SHIRT_PATH} />
            </svg>
            <span>{s.position}</span>
          </div>
        ))}
      </div>
    </div>
  );
}
