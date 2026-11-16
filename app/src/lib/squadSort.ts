// Sorting the club profile's Players and Staff tables, in the app (a club has at most a few hundred people).
// One column at a time. Pure; unit-tested.
import { POSITION_ORDER } from "./panel";

export type SquadSort = { key: string; desc: boolean };

/** Best first: the order the tables open in. */
export const DEFAULT_SORT: SquadSort = { key: "ca", desc: true };

/** Columns whose first click sorts high to low (abilities); the rest start low to high (names, age, position). */
const FIRST_DESC = new Set(["ca", "pa"]);

/** The sort after clicking `key`: the same column flips, a new column starts in its natural direction. */
export function clickSquadSort(current: SquadSort, key: string): SquadSort {
  return current.key === key ? { key, desc: !current.desc } : { key, desc: FIRST_DESC.has(key) };
}

/** Position in pitch order (GK first, ST last); unknown positions last. */
export const positionRank = (p: string | null | undefined): number => {
  const i = p ? POSITION_ORDER.indexOf(p) : -1;
  return i < 0 ? POSITION_ORDER.length : i;
};

type Value = string | number | null | undefined;

/** A sorted copy. Empty values go last in either direction; ties fall back to CA (best first), then name. */
export function sortSquad<R extends { name: string; ca: number }>(rows: R[], sort: SquadSort, value: (r: R, key: string) => Value): R[] {
  const dir = sort.desc ? -1 : 1;
  const cmp = (a: Value, b: Value): number => {
    const ea = a == null || a === "";
    const eb = b == null || b === "";
    if (ea || eb) return ea === eb ? 0 : ea ? 1 : -1;
    if (typeof a === "number" && typeof b === "number") return (a - b) * dir;
    return String(a).localeCompare(String(b), undefined, { sensitivity: "base" }) * dir;
  };
  return [...rows].sort((a, b) => cmp(value(a, sort.key), value(b, sort.key)) || b.ca - a.ca || a.name.localeCompare(b.name));
}
