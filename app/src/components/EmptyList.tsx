import { useEffect, useState } from "react";
import { formatNumber } from "../lib/format";
import { GENDERS, type Gender } from "../lib/gender";

/**
 * The message for a list with no rows. When the global Gender setting hides matches, it says so and offers to
 * show both: the same filters are counted again without the gender condition (`countAll`, one small query).
 */
export function EmptyList({
  noun,
  gender,
  queryKey,
  countAll,
  onShowBoth,
}: {
  /** "players", "staff", "clubs" */
  noun: string;
  gender: Gender;
  /** Changes whenever the filters change, so the count is redone. */
  queryKey: string;
  /** How many rows the filters match with gender "both". */
  countAll: () => Promise<number>;
  onShowBoth: () => void;
}) {
  const [hidden, setHidden] = useState<number | null>(null);
  useEffect(() => {
    setHidden(null);
    if (gender === "both") return;
    let cancelled = false;
    countAll()
      .then((n) => !cancelled && setHidden(n))
      .catch(() => !cancelled && setHidden(null));
    return () => {
      cancelled = true;
    };
    // countAll is a new function on every render; the query it runs is described by queryKey
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [gender, queryKey]);

  return (
    <div className="empty">
      No {noun} match these filters.
      {hidden != null && hidden > 0 && (
        <p className="empty-hint">
          {formatNumber(hidden)} {hidden === 1 ? "matches" : "match"} with Gender set to Both (it is set to {GENDERS[gender]}).{" "}
          <button className="btn quiet" onClick={onShowBoth}>
            Show both
          </button>
        </p>
      )}
    </div>
  );
}
