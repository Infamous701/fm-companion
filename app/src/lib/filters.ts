// The filter builder's logic, kept free of React so it is unit-tested. A row is what the user is
// editing (text boxes); `toFilter` turns it into the typed filter the backend accepts, or says what
// is wrong. The backend checks everything again, so this only exists to give good messages early.

import type { FieldDef, FieldKind, Filter, Op, Value } from "../bindings";
import { wordsCover } from "./clubLevels";
import { isJobField, jobOfFilter } from "./jobs";
import { formatDate, isValidIsoDate } from "./format";
import { formatHeight, HEIGHT_FIELD, parseHeight } from "./height";
import { describeListing, listingValues } from "./listing";
import { describeInjury, durationWords, OUT_FIELD, parseDuration } from "./injury";
import { describeTraits, traitChips, TRAITS_FIELD } from "./traits";
import { WAGE_PERIODS, formatMoney, formatWage, unitsPerPound, type MoneySetting } from "./money";

export interface FilterRow {
  /** Identity for React; not sent. */
  id: number;
  field: string;
  op: Op;
  /** The first (or only) value as typed. For `in`, a comma-separated list. */
  a: string;
  /** The second value of `between`. */
  b: string;
}

export const OP_LABELS: Record<Op, string> = {
  eq: "is",
  ne: "is not",
  gte: "at least",
  lte: "at most",
  between: "between",
  in: "is one of",
  contains: "contains",
};

const OPS: Record<FieldKind, Op[]> = {
  number: ["gte", "lte", "between", "eq", "ne", "in"],
  date: ["gte", "lte", "between", "eq"],
  text: ["eq", "contains", "in", "ne"],
  bool: ["eq"],
};

export const opsFor = (kind: FieldKind): Op[] => OPS[kind];

/** Fields whose stored value is pounds; the user types them in the chosen currency. */
const MONEY_FIELDS = new Set(["value", "wage", "balance"]);
/** Money fields that can legitimately be negative (clubs in debt). */
const SIGNED_MONEY_FIELDS = new Set(["balance"]);
export const isMoneyField = (key: string): boolean => MONEY_FIELDS.has(key);

/** "5m" -> 5_000_000, "350k" -> 350_000, "1,200" -> 1200, "-5m" -> -5_000_000 (when `allowNegative`). `null` if not a number. */
export function parseAmount(text: string, allowNegative = false): number | null {
  let t = text.trim().toLowerCase().replace(/[,\s_]/g, "");
  let sign = 1;
  if (t.startsWith("-")) {
    if (!allowNegative) return null;
    sign = -1;
    t = t.slice(1);
  }
  t = t.replace(/^(mx\$|a\$|r\$|chf|sar|[£€$¥₺])/, "");
  if (t.startsWith("-")) {
    if (!allowNegative || sign === -1) return null;
    sign = -1;
    t = t.slice(1);
  }
  const m = /^(\d+(?:\.\d+)?|\.\d+)([kmb]?)$/.exec(t);
  if (!m) return null;
  const mult = { "": 1, k: 1e3, m: 1e6, b: 1e9 }[m[2] as "" | "k" | "m" | "b"];
  const value = sign * Number(m[1]) * mult;
  return Object.is(value, -0) ? 0 : value;
}

const ISO_DATE = /^\d{4}-\d{2}-\d{2}$/;

/** A new row for `field`, with the first operator that suits it. */
export function newRow(id: number, def: FieldDef): FilterRow {
  return { id, field: def.key, op: opsFor(def.kind)[0], a: def.kind === "bool" ? "true" : "", b: "" };
}

/** Keeps a row valid when its field changes: the operator must suit the new kind. */
export function withField(row: FilterRow, def: FieldDef): FilterRow {
  const ops = opsFor(def.kind);
  return { ...row, field: def.key, op: ops.includes(row.op) ? row.op : ops[0], a: def.kind === "bool" ? "true" : "", b: "" };
}

export type Built = { ok: true; filter: Filter } | { ok: false; why: string };

/**
 * One row as a filter. Money fields are typed in the chosen currency and sent as pounds, rounded to
 * whole pounds. A row with nothing typed yet is reported as incomplete (the caller skips it).
 */
/**
 * One typed value as the kind of the field, or why it is not one. Money is typed in the chosen
 * currency and comes back as whole pounds.
 */
export function parseValue(def: FieldDef, text: string, money: MoneySetting): { v: Value } | { err: string } {
  switch (def.kind) {
    case "number": {
      if (def.key === OUT_FIELD) {
        const days = parseDuration(text);
        return days === null ? { err: "enter weeks or months, like 3w or 2m" } : { v: days };
      }
      if (def.key === HEIGHT_FIELD) {
        const cm = parseHeight(text);
        return cm === null ? { err: "enter a height like 6'2 or 185" } : { v: cm };
      }
      if (isMoneyField(def.key)) {
        const signed = SIGNED_MONEY_FIELDS.has(def.key);
        const n = parseAmount(text, signed);
        return n === null
          ? { err: signed ? "enter an amount like -5M, 500K or 5M" : "enter an amount like 500K or 5M" }
          : { v: Math.round(n / unitsPerPound(def.key, money)) };
      }
      const n = Number(text.trim().replace(",", "."));
      return text.trim() !== "" && Number.isFinite(n) ? { v: n } : { err: "enter a number" };
    }
    case "date": {
      const t = text.trim();
      if (!ISO_DATE.test(t)) return { err: "enter a date like 2030-06-21" };
      return isValidIsoDate(t) ? { v: t } : { err: "not a valid calendar date" };
    }
    case "bool": {
      const t = text.trim().toLowerCase();
      if (t === "true" || t === "yes") return { v: true };
      if (t === "false" || t === "no") return { v: false };
      return { err: "choose yes or no" };
    }
    case "text":
      return text.trim() === "" ? { err: "enter some text" } : { v: text.trim() };
  }
}

export function toFilter(row: FilterRow, def: FieldDef, money: MoneySetting): Built {
  const bad = (why: string): Built => ({ ok: false, why: `${def.label}: ${why}` });
  const one = (text: string) => parseValue(def, text, money);

  const many = (texts: string[]): { vs: Value[] } | { err: string } => {
    const vs: Value[] = [];
    for (const t of texts) {
      const r = one(t);
      if ("err" in r) return r;
      vs.push(r.v);
    }
    return { vs };
  };

  if (row.op === "in") {
    const parts = row.a.split(",").map((p) => p.trim()).filter((p) => p !== "");
    if (parts.length === 0) return bad("enter one or more values separated by commas");
    const r = many(parts);
    return "err" in r ? bad(r.err) : { ok: true, filter: { field: def.key, op: "in", value: r.vs } };
  }
  if (row.op === "between") {
    const r = many([row.a, row.b]);
    if ("err" in r) return bad(r.err);
    const [lo, hi] = r.vs;
    if (typeof lo === "number" && typeof hi === "number" && lo > hi) return bad("the first value is above the second");
    if (def.kind === "date" && typeof lo === "string" && typeof hi === "string" && lo > hi) {
      return bad("the start date is after the end date");
    }
    return { ok: true, filter: { field: def.key, op: "between", value: r.vs } };
  }
  const r = one(row.a);
  return "err" in r ? bad(r.err) : { ok: true, filter: { field: def.key, op: row.op, value: r.v } };
}

/** A row the user has not filled in yet: skipped silently instead of reported as an error. */
export function isBlank(row: FilterRow, def: FieldDef): boolean {
  if (def.kind === "bool") return false;
  return row.op === "between" ? row.a.trim() === "" && row.b.trim() === "" : row.a.trim() === "";
}

export interface BuiltFilters {
  filters: Filter[];
  /** What is wrong with a row, by row id. */
  errors: Map<number, string>;
}

/** All rows as filters. Blank rows are skipped; incomplete or invalid ones are reported. */
export function buildFilters(rows: FilterRow[], defs: Map<string, FieldDef>, money: MoneySetting): BuiltFilters {
  const filters: Filter[] = [];
  const errors = new Map<number, string>();
  for (const r of rows) {
    const def = defs.get(r.field);
    if (!def) {
      errors.set(r.id, `unknown field '${r.field}'`);
      continue;
    }
    if (isBlank(r, def)) continue;
    const b = toFilter(r, def, money);
    if (b.ok) filters.push(b.filter);
    else errors.set(r.id, b.why);
  }
  return { filters, errors };
}

// ---- chips: a filter as a short phrase, and back into a row for editing ----

const SYMBOL: Partial<Record<Op, string>> = { gte: "≥", lte: "≤", eq: "=", ne: "≠" };

/**
 * A field's name for a chip or a list, first letter capitalised ("pace" -> "Pace"). "(unverified)" and
 * "(hidden)" are notes about how far a value has been checked and are dropped; so is ", pounds", because money is typed
 * and shown in the chosen currency. Units such as "(cm)" stay.
 */
export const fieldLabel = (label: string): string => {
  const t = label.replace(/\s*\((unverified|hidden)\)\s*$/, "").replace(/, pounds$/, "");
  return t.charAt(0).toUpperCase() + t.slice(1);
};

/** Chips say CA, PA and Wage, the way scouts write them. */
const CHIP_NAMES: Record<string, string> = { ca: "CA", pa: "PA", wage: "Wage" };

/** A label's unit, if it has one: "Height (cm)" -> "cm". */
export const unitOf = (label: string): string | null => /\((cm)\)\s*$/.exec(label)?.[1] ?? null;

function showValue(v: Value, def: FieldDef, money: MoneySetting): string {
  if (typeof v === "boolean") return v ? "yes" : "no";
  if (typeof v === "number" && def.key === "wage") return formatWage(v, money);
  if (typeof v === "number" && isMoneyField(def.key)) return formatMoney(v, money);
  if (typeof v === "number" && def.key === OUT_FIELD) return durationWords(v);
  if (typeof v === "number" && def.key === HEIGHT_FIELD) return formatHeight(v);
  if (typeof v === "string" && def.kind === "date") return formatDate(v);
  return String(v);
}

/** A filter as the text on its chip: "Potential ability ≥ 160", "Value ≤ €5M", "Club contains “Ars”". */
/** The manager’s club, so a filter on it reads "My team: Arsenal" and not an internal club id. */
export interface MyClub {
  uid: number;
  name: string | null;
}

export function describeFilter(f: Filter, def: FieldDef, money: MoneySetting, myClub: MyClub | null = null): string {
  if (def.key === "club_uid" && f.op === "eq" && myClub && f.value === myClub.uid) return myClub.name ? `My team: ${myClub.name}` : "My team";
  // the club's players wherever they play (Best Youth's "See all")
  if (def.key === "contracted_to_uid" && f.op === "eq" && myClub && f.value === myClub.uid) {
    return myClub.name ? `My team, incl. out on loan: ${myClub.name}` : "My team, incl. out on loan";
  }
  if (def.key === "club_uid" && f.op === "ne" && myClub && f.value === myClub.uid) {
    return myClub.name ? `Exclude my team: ${myClub.name}` : "Exclude my team";
  }
  // team type 0 is the first team (the Versus tab's "Show all" asks for it)
  if (f.field === "team_type" && f.op === "eq" && f.value === 0) return "First team only";
  // the search box's "uncapped" and "!uncapped"
  if (f.field === "caps" && f.op === "lte" && f.value === 0) return "Uncapped";
  if (f.field === "caps" && f.op === "gte" && f.value === 1) return "Capped";
  const injury = describeInjury(f);
  if (injury) return injury;
  if (f.field === OUT_FIELD && f.op === "gte" && typeof f.value === "number") return `Out for ${durationWords(f.value)} or more`;
  if (f.field === TRAITS_FIELD) return describeTraits(f);
  if (f.field === "realistic_for") {
    return myClub?.name && f.value === myClub.uid ? `Realistic for ${myClub.name}` : "Realistic";
  }
  if (f.field === "value_max_or_null" && typeof f.value === "number") {
    return `Value ≤ ${formatMoney(f.value, money)} (or unknown)`;
  }
  if (f.field === "wage_max_or_null" && typeof f.value === "number") {
    return `Wage ≤ ${formatWage(f.value, money)}${WAGE_PERIODS[money.period].suffix} (or none)`;
  }
  const roleAny = parseRoleAnyField(f.field);
  if (roleAny) {
    const modeTag = roleAny.mode === "pa" ? " PA" : roleAny.mode === "forecast" ? " 3Y" : "";
    const roleDesc = roleAny.roles.length === 0 ? "Any role" : roleAny.roles.join(" / ");
    const label = roleAny.position
      ? `${roleAny.position} (${roleDesc}${modeTag})`
      : modeTag
      ? `${roleDesc} (${modeTag.trim()})`
      : roleDesc;
    if (f.op === "between" && Array.isArray(f.value)) {
      return `${label} ${showValue(f.value[0], def, money)}–${showValue(f.value[1], def, money)}`;
    }
    return `${label} ${SYMBOL[f.op] ?? f.op} ${showValue(f.value, def, money)}`;
  }
  const listed = listingValues(f);
  if (listed) return describeListing(listed);
  const unit = def.key === HEIGHT_FIELD ? null : unitOf(def.label);
  const name = CHIP_NAMES[def.key] ?? fieldLabel(def.label.replace(/\s*\(cm\)\s*$/, ""));
  const u = def.key === "wage" ? WAGE_PERIODS[money.period].suffix : unit ? ` ${unit}` : "";
  const v = f.value;
  if (def.key === "female" && f.op === "eq" && typeof v === "boolean") return v ? "Gender: Female" : "Gender: Male";
  if (def.key === "has_head_coach" && f.op === "eq" && typeof v === "boolean") return v ? "Has head coach" : "No head coach";
  if (def.key === "balance" && f.op === "lte" && v === -1) return `Balance < ${formatMoney(0, money)}`;
  if (isJobField(def.key) && (f.op === "eq" || f.op === "in")) {
    const job = jobOfFilter(def.key, v);
    if (job) return `${def.key === "job_type" ? "Job" : "Preferred job"}: ${job.name}`;
  }
  if (def.kind === "bool" && f.op === "eq" && typeof v === "boolean") return v ? name : `Not: ${name}`;
  // a club level filtered by the game's words reads as those words, as its column does; typed numbers that cut a
  // word in two keep the numbers and say which words they reach
  const words = wordsCover(def.key, [f]);
  if (words) {
    if (words.exact) return `${name}: ${words.text}`;
    const plain = f.op === "between" && Array.isArray(v) ? `${name} ${String(v[0])}–${String(v[1])}` : `${name} ${SYMBOL[f.op] ?? f.op} ${Array.isArray(v) ? v.join(", ") : String(v)}`;
    return `${plain} (${words.text})`;
  }
  if (f.op === "between" && Array.isArray(v)) return `${name} ${showValue(v[0], def, money)}–${showValue(v[1], def, money)}${u}`;
  if (f.op === "in" && Array.isArray(v)) return `${name} in ${v.map((x) => showValue(x, def, money)).join(", ")}`;
  if (f.op === "contains" && Array.isArray(v)) return `${name} contains ${v.map((x) => `“${String(x)}”`).join(" or ")}`;
  if (f.op === "contains") return `${name} contains “${String(v)}”`;
  return `${name} ${SYMBOL[f.op] ?? f.op} ${showValue(v, def, money)}${u}`;
}

/** The text a user would type to get `v` back (money in the chosen currency, whole units). */
function typed(v: Value, def: FieldDef, money: MoneySetting): string {
  if (typeof v === "number" && def.key === HEIGHT_FIELD) return formatHeight(v);
  if (typeof v === "number" && isMoneyField(def.key)) return String(Math.round(v * unitsPerPound(def.key, money)));
  return String(v);
}

/** A row to edit an existing filter in. */
export function rowFromFilter(id: number, f: Filter, def: FieldDef, money: MoneySetting): FilterRow {
  const v = f.value;
  if (Array.isArray(v)) {
    return f.op === "between"
      ? { id, field: f.field, op: f.op, a: typed(v[0], def, money), b: typed(v[1], def, money) }
      : { id, field: f.field, op: f.op, a: v.map((x) => typed(x, def, money)).join(", "), b: "" };
  }
  return { id, field: f.field, op: f.op, a: typed(v, def, money), b: "" };
}

/** Narrows an unknown (stored) value to a list of filters, dropping anything malformed. */
export function isFilterList(v: unknown): v is Filter[] {
  return (
    Array.isArray(v) &&
    v.every(
      (f) =>
        typeof f === "object" &&
        f !== null &&
        typeof (f as Filter).field === "string" &&
        typeof (f as Filter).op === "string" &&
        "value" in f,
    )
  );
}

/** One chip: one filter, or a field's min and max shown together ("Age 16–21"). */
export interface Chip {
  key: string;
  field: string;
  text: string;
  /** Positions in the filter list that this chip stands for (removed together). */
  indexes: number[];
  /** What takes the filter's place when the chip is removed (one trait of a traits filter); absent: it just goes. */
  without?: Filter | null;
  /** A "not" chip (a ruled-out trait), drawn in red. */
  out?: boolean;
}

const INTERNAL_DEFS: Record<string, FieldDef> = {
  value_max_or_null: { key: "value_max_or_null", label: "Value", group: "Contract", kind: "number" },
  wage_max_or_null: { key: "wage_max_or_null", label: "Wage", group: "Contract", kind: "number" },
  realistic_for: { key: "realistic_for", label: "Realistic", group: "Reputation", kind: "number" },
};

export type RoleAnyMode = "now" | "pa" | "forecast";

export interface ParsedRoleAny {
  mode: RoleAnyMode;
  position: string | null;
  roles: string[];
}

export function buildRoleAnyField(mode: RoleAnyMode, position: string | null, roles: readonly string[]): string {
  const prefix = mode === "forecast" ? "role_any_forecast." : mode === "pa" ? "role_any_pa." : "role_any.";
  if (position && roles.length > 0) return `${prefix}${position}.${roles.join("|")}`;
  if (position) return `${prefix}${position}`;
  return `${prefix}${roles.join("|")}`;
}

export function parseRoleAnyField(field: string): ParsedRoleAny | null {
  let mode: RoleAnyMode;
  let rest: string;
  if (field.startsWith("role_any.")) {
    mode = "now";
    rest = field.slice("role_any.".length);
  } else if (field.startsWith("role_any_pa.")) {
    mode = "pa";
    rest = field.slice("role_any_pa.".length);
  } else if (field.startsWith("role_any_forecast.")) {
    mode = "forecast";
    rest = field.slice("role_any_forecast.".length);
  } else {
    return null;
  }
  if (!rest) return null;
  const dot = rest.indexOf(".");
  if (dot >= 0) {
    const position = rest.slice(0, dot);
    const roles = rest.slice(dot + 1).split("|").filter(Boolean);
    return position ? { mode, position, roles } : null;
  }
  if (rest.includes("|") || !/^[A-Z]{2,3}$/.test(rest)) {
    const roles = rest.split("|").filter(Boolean);
    return roles.length > 0 ? { mode, position: null, roles } : null;
  }
  return { mode, position: rest, roles: [] };
}

function internalDefFor(field: string): FieldDef | undefined {
  if (Object.prototype.hasOwnProperty.call(INTERNAL_DEFS, field)) return INTERNAL_DEFS[field];
  if (parseRoleAnyField(field)) return { key: field, label: field, group: "Roles", kind: "number" };
  return undefined;
}

/** Internal Transfer Targets filter fields accepted by `list_players` even though they are not in `field_catalogue`. */
export const isInternalField = (field: string): boolean => internalDefFor(field) !== undefined;

export function chipsFor(filters: Filter[], defs: Map<string, FieldDef>, money: MoneySetting, myClub: MyClub | null = null): Chip[] {
  const chips: Chip[] = [];
  const used = new Set<number>();
  filters.forEach((f, i) => {
    if (used.has(i)) return;
    const def = defs.get(f.field) ?? internalDefFor(f.field);
    if (!def) return;
    used.add(i);
    // a traits filter: a chip per trait
    if (f.field === TRAITS_FIELD) {
      for (const c of traitChips(f)) chips.push({ key: c.key, field: c.field, text: c.text, indexes: [i], without: c.without, out: c.out });
      return;
    }
    if (f.op === "gte" || f.op === "lte") {
      const other = f.op === "gte" ? "lte" : "gte";
      const j = filters.findIndex((g, k) => k !== i && !used.has(k) && g.field === f.field && g.op === other);
      if (j >= 0) {
        used.add(j);
        const [lo, hi] = f.op === "gte" ? [f, filters[j]] : [filters[j], f];
        chips.push({
          key: `${f.field}-range`,
          field: f.field,
          text: describeFilter({ field: f.field, op: "between", value: [lo.value, hi.value] }, def, money, myClub),
          indexes: [i, j],
        });
        return;
      }
    }
    chips.push({ key: `${f.field}-${f.op}-${i}`, field: f.field, text: describeFilter(f, def, money, myClub), indexes: [i] });
  });
  return chips;
}
