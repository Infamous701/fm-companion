import { useEffect, useState } from "react";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { emptyListText } from "../lib/emptyList";
import { formatNumber } from "../lib/format";
import { GENDERS, type Gender } from "../lib/gender";

/**
 * The message for a list with no rows. When the global Gender setting hides matches, it says so and offers to
 * show both: the same filters are counted again without the gender condition (`countAll`, one small query).
 * On an empty database (nothing read from the game yet) it says how to fill it, with the Update button.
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
  const { scan, rescan, dataVersion } = useApp();
  const [hidden, setHidden] = useState<number | null>(null);
  // whether anything has been read from the game (null until known); asked again after each scan
  const [scanned, setScanned] = useState<boolean | null>(null);
  useEffect(() => {
    let cancelled = false;
    api
      .summary()
      .then((s) => !cancelled && setScanned(s.summary.latest_scan != null))
      .catch(() => !cancelled && setScanned(null));
    return () => {
      cancelled = true;
    };
  }, [dataVersion]);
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
      {emptyListText(noun, scanned)}
      {scanned === false && (
        <p className="empty-hint">
          <button className="btn" onClick={rescan} disabled={scan?.running === true}>
            Update from the game
          </button>
        </p>
      )}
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
