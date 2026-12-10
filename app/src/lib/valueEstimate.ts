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

/** Put before the money: "~" marks the app's estimate. */
export function valuePrefix(kind: ValueKind): string {
  return kind === "estimate" ? "~" : "";
}

/** The short note after the money in a profile or comparison: "estimate" or "last, Jul 2030". */
export function valueNote(kind: ValueKind, asOf: string | null): string | null {
  if (kind === "estimate") return "estimate";
  if (kind === "last" && asOf) return `last, ${formatMonthYear(asOf)}`;
  return null;
}

/** The tooltip that says where a not-for-sale player's figure comes from. */
export function valueTitle(kind: ValueKind, asOf: string | null): string | undefined {
  const lead = "Not for sale: the game shows no value for him.";
  if (kind === "last") return `${lead} This is the last value it gave him${asOf ? `, on ${formatDate(asOf)}` : ""}.`;
  if (kind === "estimate")
    return (
      `${lead} This is FM Companion's estimate from players with similar ability, age, wage, contract, club and ` +
      "recent games. A rough guide: it can be half or double what the game would say."
    );
  if (kind === "none") return `${lead}`;
  return undefined;
}
