// Column sets: one click adds (or removes) a whole family of columns, such as every Technical attribute.
// Built from the profile's attribute groups (`groups.ts`) and the position ratings the database knows. Pure;
// unit-tested.

import type { FieldDef } from "../bindings";
import { PLAYER_GROUPS } from "./groups";

export interface ColumnSet {
  id: string;
  label: string;
  /** Column keys, in the order they are added. */
  keys: string[];
}

/** The attribute groups that are sets, as FM's profile names them (not its "hidden" group). */
const ATTRIBUTE_SETS = ["Technical", "Mental", "Physical", "Goalkeeping"];

/**
 * The sets for the players table. Only fields the database really has are included, and a set with none
 * left is dropped (an older database with no goalkeeping attributes shows no Goalkeeping set).
 */
export function playerSets(defs: FieldDef[]): ColumnSet[] {
  const known = new Set(defs.map((d) => d.key));
  const sets: ColumnSet[] = ATTRIBUTE_SETS.flatMap((title) => {
    const g = PLAYER_GROUPS.find((x) => x.title === title);
    return g ? [{ id: title.toLowerCase(), label: title, keys: g.keys.map((k) => `attr.${k}`).filter((k) => known.has(k)) }] : [];
  });
  sets.push({ id: "positions", label: "Position ratings", keys: defs.filter((d) => d.key.startsWith("pos.")).map((d) => d.key) });
  return sets.filter((s) => s.keys.length > 0);
}

/** How much of a set is shown. */
export function setState(shown: readonly string[], set: ColumnSet): "all" | "some" | "none" {
  const n = set.keys.filter((k) => shown.includes(k)).length;
  return n === 0 ? "none" : n === set.keys.length ? "all" : "some";
}

/**
 * Clicking a set: when all of it is shown it is taken away (and only it: other columns stay), else the
 * missing columns are added after the ones already shown.
 */
export function toggleSet(shown: string[], set: ColumnSet): string[] {
  if (setState(shown, set) === "all") return shown.filter((k) => !set.keys.includes(k));
  return [...shown, ...set.keys.filter((k) => !shown.includes(k))];
}
