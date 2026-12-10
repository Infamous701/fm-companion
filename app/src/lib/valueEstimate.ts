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

/** An estimate is shown as a range, from the estimate divided by this to the estimate times this. About two in three
 * players like the not-for-sale ones (first team, 29+) at clubs the model never saw land inside it
 * (`research/value/fit.js`, docs/value.md). */
export const VALUE_RANGE = 1.6;

/** The range an estimate is shown as, low and high, in pounds. */
export function valueRange(pounds: number): [number, number] {
  return [pounds / VALUE_RANGE, pounds * VALUE_RANGE];
}

/** The figure to show for a value, in the given money format: a range for the app's estimate ("€130M – €340M"),
 * else the one figure. */
export function valueText(kind: ValueKind, pounds: number, money: (pounds: number) => string, compact = false): string {
  if (kind !== "estimate") return money(pounds);
  const [lo, hi] = valueRange(pounds).map(money);
  if (compact) {
    // "€118M" and "€301M" share the symbol and the unit: "€118–301M", to fit a list column
    const a = /^(\D*)([\d.,]+)(\D*)$/.exec(lo);
    const b = /^(\D*)([\d.,]+)(\D*)$/.exec(hi);
    if (a && b && a[1] === b[1] && a[3] === b[3]) return `${a[1]}${a[2]}–${b[2]}${a[3]}`;
    return `${lo}–${hi}`;
  }
  return `${lo} – ${hi}`;
}

/** The short note after the money in a profile: "estimate" or "last, Jul 2030". */
export function valueNote(kind: ValueKind, asOf: string | null): string | null {
  if (kind === "estimate") return "estimate";
  if (kind === "last" && asOf) return `last, ${formatMonthYear(asOf)}`;
  return null;
}

/** The tooltip that says where a not-for-sale player's figure comes from; `middle` is the estimate itself, formatted. */
export function valueTitle(kind: ValueKind, asOf: string | null, middle?: string): string | undefined {
  const lead = "Not for sale: the game shows no value for him.";
  if (kind === "last") return `${lead} This is the last value it gave him${asOf ? `, on ${formatDate(asOf)}` : ""}.`;
  if (kind === "estimate")
    return (
      `${lead} This is FM Companion's estimate, from players with similar ability, age, wage, contract and recent ` +
      "games, and from how the game values his club's other players. About two in three such estimates land in " +
      `this range${middle ? `; the best guess is ${middle}` : ""}.`
    );
  if (kind === "none") return `${lead}`;
  return undefined;
}
