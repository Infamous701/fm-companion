// Column sets: one click adds (or removes) a whole family of columns, such as every Technical attribute.
// Built from the profile's attribute groups (`groups.ts`) and the position ratings the database knows. Pure;
// unit-tested.

import type { FieldDef } from "../bindings";
import { GK_TECHNICAL_KEYS, PLAYER_GROUPS, STAFF_GROUPS } from "./groups";
import { attributeSections } from "./sheet";

export interface ColumnSet {
  id: string;
  label: string;
  /** Column keys, in the order they are added. */
  keys: string[];
}

/** The attribute groups that are sets, as FM's profile names them (not its "hidden" group). */
const ATTRIBUTE_SETS = ["Technical", "Set Pieces", "Mental", "Physical", "Goalkeeping"];

/** Passing, first touch and technique go with the goalkeeping attributes in the Goalkeeping set, as on a goalkeeper's profile. */
const withGoalkeeperTechnical = (title: string, keys: string[]) => (title === "Goalkeeping" ? [...keys, ...GK_TECHNICAL_KEYS] : keys);

/**
 * The sets for the players table. Only fields the database really has are included, and a set with none
 * left is dropped (an older database with no goalkeeping attributes shows no Goalkeeping set). Set Pieces are
 * their own set, taken out of Technical, as in the filter panel; Goalkeeping also holds passing, first touch and technique.
 */
export function playerSets(defs: FieldDef[]): ColumnSet[] {
  const known = new Set(defs.map((d) => d.key));
  const sections = attributeSections(PLAYER_GROUPS);
  const sets: ColumnSet[] = ATTRIBUTE_SETS.flatMap((title) => {
    const g = sections.find((x) => x.title === title);
    if (!g) return [];
    const keys = withGoalkeeperTechnical(title, g.keys).map((k) => `attr.${k}`).filter((k) => known.has(k));
    return [{ id: title.toLowerCase().replace(/ /g, "-"), label: title, keys }];
  });
  sets.push({ id: "personality", label: "Personality", keys: defs.filter((d) => d.group === "Personality").map((d) => d.key) });
  sets.push({ id: "positions", label: "Position ratings", keys: defs.filter((d) => d.key.startsWith("pos.")).map((d) => d.key) });
  return sets.filter((s) => s.keys.length > 0);
}

/**
 * The sets for the staff table, in the order of the staff filter panel: Coaching, Mental, Knowledge, Personality,
 * Medical, Scouting (not the hidden group). Only fields the database has; empty sets are dropped.
 */
export function staffSets(defs: FieldDef[]): ColumnSet[] {
  const known = new Set(defs.map((d) => d.key));
  const sets: ColumnSet[] = STAFF_GROUPS.filter((g) => !g.hiddenInGame).map((g) => ({
    id: g.title.toLowerCase().replace(/ /g, "-"),
    label: g.title,
    keys: g.keys.map((k) => `attr.${k}`).filter((k) => known.has(k)),
  }));
  const personality = { id: "personality", label: "Personality", keys: defs.filter((d) => d.group === "Personality").map((d) => d.key) };
  const medical = sets.findIndex((s) => s.label === "Medical");
  sets.splice(medical >= 0 ? medical : sets.length, 0, personality);
  return sets.filter((s) => s.keys.length > 0);
}

/** The club field groups that are sets: a group of one field is just a column. */
const CLUB_SET_GROUPS = ["Squad", "Facilities", "Finances"];

/**
 * The sets for the clubs table: the first team's figures (Squad), the facility levels (Facilities) and the money
 * (Finances: balance, transfer and wage budgets, payroll), as the club field list groups them. Only fields the database has; empty sets are dropped.
 */
export function clubSets(defs: FieldDef[]): ColumnSet[] {
  return CLUB_SET_GROUPS.map((group) => ({
    id: group.toLowerCase(),
    label: group,
    keys: defs.filter((d) => d.group === group).map((d) => d.key),
  })).filter((s) => s.keys.length > 0);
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
