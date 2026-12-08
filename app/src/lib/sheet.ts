// The filter sheet edits the list of filters directly: a "min" box is a `gte` filter, a "max" box a
// `lte` filter, a text box a `contains` (or `eq`) filter, a yes/no box an `eq` filter. These functions
// read a box's value from the list and write a new value back. Pure, so they are unit-tested.

import type { FieldDef, Filter, Op, Value } from "../bindings";
import { isMoneyField } from "./filters";
import { formatHeight, HEIGHT_FIELD } from "./height";
import type { Group } from "./groups";
import { abbreviate, unitsPerPound, type MoneySetting } from "./money";

export type Bound = "min" | "max";
const BOUND_OP: Record<Bound, Op> = { min: "gte", max: "lte" };

/** The value of a min or max box, from a `gte`/`lte`, a `between`, or an exact `eq`. */
export function boundValue(filters: Filter[], field: string, bound: Bound): Value | undefined {
  for (const f of filters) {
    if (f.field !== field) continue;
    if (f.op === BOUND_OP[bound]) return f.value;
    if (f.op === "between" && Array.isArray(f.value)) return f.value[bound === "min" ? 0 : 1];
    if (f.op === "eq" && typeof f.value !== "boolean") return f.value;
  }
  return undefined;
}

/**
 * Sets (or with `null`, clears) one bound of a field. A `between` or exact `eq` on the field is split
 * so the other bound survives. A replaced filter keeps its place in the list; a new one goes last.
 */
export function withBound(filters: Filter[], field: string, bound: Bound, value: Value | null): Filter[] {
  const op = BOUND_OP[bound];
  const other: Op = bound === "min" ? "lte" : "gte";
  const out: Filter[] = [];
  let placed = false;
  const put = () => {
    if (value !== null && !placed) out.push({ field, op, value });
    placed = true;
  };
  for (const f of filters) {
    if (f.field !== field) {
      out.push(f);
    } else if (f.op === op) {
      put();
    } else if (f.op === "between" && Array.isArray(f.value)) {
      const lo = f.value[0];
      const hi = f.value[1];
      if (bound === "min") {
        put();
        out.push({ field, op: other, value: hi });
      } else {
        out.push({ field, op: other, value: lo });
        put();
      }
    } else if (f.op === "eq" && typeof f.value !== "boolean") {
      if (bound === "min") {
        put();
        out.push({ field, op: other, value: f.value });
      } else {
        out.push({ field, op: other, value: f.value });
        put();
      }
    } else {
      out.push(f);
    }
  }
  if (!placed && value !== null) out.push({ field, op, value });
  return out;
}

/** Replaces every filter on `field` with one filter (or none). For text, yes/no and list boxes. */
export function withOnly(filters: Filter[], field: string, filter: Filter | null): Filter[] {
  const at = filters.findIndex((f) => f.field === field);
  const rest = filters.filter((f) => f.field !== field);
  if (!filter) return rest;
  if (at < 0) return [...rest, filter];
  rest.splice(Math.min(at, rest.length), 0, filter);
  return rest;
}

/** The single filter on `field` with one of `ops`, if any. */
export function findFilter(filters: Filter[], field: string, ops: Op[]): Filter | undefined {
  return filters.find((f) => f.field === field && ops.includes(f.op));
}

/** A stored value as it is shown in a box: money in the chosen currency and wage period (5M, 350K), the rest as is. */
export function boxText(def: FieldDef, v: Value | undefined, money: MoneySetting): string {
  if (v === undefined || Array.isArray(v) || typeof v === "boolean") return "";
  if (typeof v === "number" && def.key === HEIGHT_FIELD) return formatHeight(v);
  if (typeof v === "number" && isMoneyField(def.key)) return abbreviate(v * unitsPerPound(def.key, money));
  return String(v);
}

const ONE_TO_TWENTY = new Set([
  "morale",
  "training_facilities",
  "youth_facilities",
  "academy_coaching",
  "youth_recruitment",
]);
const ONE_TO_200 = new Set(["ca", "forecast_ca", "pa", "first_team_avg_ca", "first_team_avg_pa"]);
const ZERO_TO_200 = new Set(["forecast_growth", "pa_gap"]);
const ZERO_TO_10000 = new Set(["home_reputation", "current_reputation", "world_reputation", "reputation"]);

/** Placeholder for a min/max box: fixed FM scales show their bounds (1–20, 1–200, 0–10000); dates show yyyy-mm-dd; open-ended numbers keep min/max. */
export function boundPlaceholder(def: FieldDef, bound: Bound): string {
  if (def.kind === "date") return "yyyy-mm-dd";
  if (def.key === HEIGHT_FIELD) return bound === "min" ? "5'10" : "6'4";
  if (
    /^(attr|pos|role|role_pa|role_forecast|role_any|role_any_pa|role_any_forecast|personality|job|job_pa|will)\./.test(def.key) ||
    ONE_TO_TWENTY.has(def.key)
  ) {
    return bound === "min" ? "1" : "20";
  }
  if (ONE_TO_200.has(def.key)) {
    return bound === "min" ? "1" : "200";
  }
  if (ZERO_TO_200.has(def.key)) {
    return bound === "min" ? "0" : "200";
  }
  if (ZERO_TO_10000.has(def.key)) {
    return bound === "min" ? "0" : "10000";
  }
  return bound;
}

/**
 * Fields that are not offered:
 * - the player's left and right foot as columns, which repeat the attributes of the same name (the
 *   values are identical for every player), so only the attribute is offered;
 * - the sweeper rating, which the game stores but is 1 for every player in FM27;
 * - the nation code (FRA, ENG), which repeats the nation filter;
 * - internal fields: the kind of record (player or player_staff), the club's id number, the club a loanee is from, and the
 *   team type (0 is the first team and 99.5% of players are on one), none of which answers a scouting question;
 * - the injury's name and its return and fully-fit dates: the Injured / Returning / Fit status is the filter (they stay
 *   as columns).
 * Filters already saved on them still work.
 */
/** An injury's name and dates: columns only. */
const INJURY_DETAIL = ["injury_name", "injury_return", "injury_fit"];

export const HIDDEN_FIELDS = new Set(["left_foot", "right_foot", "pos.SW", "nation_code", "kind", "club_uid", "loan_from_club_uid", "contracted_to_uid", "team_type", "female", ...INJURY_DETAIL]);

/** The fields to offer in the sheet and the command bar. */
export const selectableFields = (defs: FieldDef[]): FieldDef[] => defs.filter((d) => !HIDDEN_FIELDS.has(d.key));

/** Hidden from the sheet but fine as a column: gender (the top-bar setting filters by it; a column only shows it). */
export const COLUMN_ONLY_FIELDS: ReadonlySet<string> = new Set(["female", ...INJURY_DETAIL]);

/** The fields the Columns menu offers: the selectable ones, plus those that may be columns only. */
export const columnFields = (defs: FieldDef[]): FieldDef[] => defs.filter((d) => !HIDDEN_FIELDS.has(d.key) || COLUMN_ONLY_FIELDS.has(d.key));

/** The attributes the sheet shows in their own "Set Pieces" section, after Technical. */
export const SET_PIECE_KEYS = ["corners", "free_kicks", "long_throws", "penalty_taking"];

/**
 * The attribute sections of the sheet: FM's groups, with the set-piece attributes taken out of Technical
 * and shown as "Set Pieces" right after it. The profile keeps FM's own grouping.
 */
export function attributeSections(groups: Group[]): Group[] {
  const out: Group[] = [];
  for (const g of groups) {
    if (g.title !== "Technical") {
      out.push(g);
      continue;
    }
    const taken = SET_PIECE_KEYS.filter((k) => g.keys.includes(k));
    out.push({ ...g, keys: g.keys.filter((k) => !SET_PIECE_KEYS.includes(k)) });
    if (taken.length > 0) out.push({ title: "Set Pieces", keys: taken });
  }
  return out;
}
