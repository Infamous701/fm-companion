import { formatDate, formatMonthYear } from "./format";

/** What a player's stored value is. The game gives none to a player who is not for sale, so for him the scan stores
 * the last value the game gave him in the save (`last`) or the app's estimate (`estimate`); `docs/value.md`. */
export type ValueKind = "game" | "last" | "estimate" | "none";

type Valued = {
  value: number | null;
  value_estimate: boolean;
  value_as_of: string | null;
};

export function valueKind(p: Valued): ValueKind {
  if (p.value == null) return "none";
  if (!p.value_estimate) return "game";
  return p.value_as_of ? "last" : "estimate";
}

/** An estimate is shown as a range, from the estimate divided by a factor to the estimate times it. The factor holds
 * about two in three first-team players at clubs the model never saw, in two saves; the estimate is a little closer
 * from CA 100 up: x1.56 below, x1.4-1.5 above (`research/value/fit.js`, "range width by ability"; docs/value.md). */
export function rangeFactor(ca: number): number {
  return ca >= 100 ? 1.5 : 1.6;
}

/** The range an estimate is shown as, low and high, in pounds, for a player of current ability `ca`. */
export function valueRange(pounds: number, ca: number): [number, number] {
  const f = rangeFactor(ca);
  return [pounds / f, pounds * f];
}

/** The figure to show for a value, in the given money format: a range for the app's estimate ("€130M – €340M"), or
 * in a list (`compact`) the estimate itself after a "~" ("~€210M"), else the one figure. `ca` is the player's
 * current ability, which sets the range's width. */
export function valueText(
  kind: ValueKind,
  pounds: number,
  ca: number,
  money: (pounds: number) => string,
  compact = false,
): string {
  if (kind !== "estimate") return money(pounds);
  // a list shows one figure, the range is in its tooltip (`valueTitle`)
  if (compact) return `~${money(pounds)}`;
  const [lo, hi] = valueRange(pounds, ca).map(money);
  return `${lo} – ${hi}`;
}

/** The short note after the money in a profile: "estimate" or "last, Jul 2030". */
export function valueNote(kind: ValueKind, asOf: string | null): string | null {
  if (kind === "estimate") return "estimate";
  if (kind === "last" && asOf) return `last, ${formatMonthYear(asOf)}`;
  return null;
}

/** The tooltip that says where a not-for-sale player's figure comes from; `middle` is the estimate itself, formatted,
 * and `range` (in a list, which shows only the estimate) the range it is shown as elsewhere. */
export function valueTitle(kind: ValueKind, asOf: string | null, middle?: string, range?: string): string | undefined {
  const lead = "Not for sale: the game shows no value for him.";
  if (kind === "last") return `${lead} This is the last value it gave him${asOf ? `, on ${formatDate(asOf)}` : ""}.`;
  if (kind === "estimate")
    return (
      `${lead} This is FM Companion's estimate, from players with similar ability, age, wage, contract and recent ` +
      "games, and from how the game values his club's other players. About two in three such estimates land " +
      (range ? `within ${range}.` : `in this range${middle ? `; the best guess is ${middle}` : ""}.`)
    );
  if (kind === "none") return `${lead}`;
  return undefined;
}
