// Comparing two to five people side by side: which rows the sheet has, what each cell shows, who is best in a row, and
// which rows are the same for everyone. Built from the profiles the app already reads, so there is nothing new to ask
// the database. Pure; unit-tested.

import type { NamedValue, PlayerProfile, StaffProfile } from "../bindings";
import type { AttrView } from "./atPa";
import { preferredFoot } from "./foot";
import { formatDate } from "./format";
import { formatHeight } from "./height";
import { attributeLabel, PLAYER_GROUPS, STAFF_GROUPS, type Group } from "./groups";
import { preferredJobName, staffJobLabel } from "./jobs";
import { POSITION_ORDER } from "./panel";
import { formatScore, rolesFor, topRoles } from "./roles";
import { jobsFor, topJobs } from "./staffJobs";
import { TRAIT_KEYS, traitLabel } from "./traits";
import { valueKind, valueText } from "./valueEstimate";

/** How many of each player's best roles the sheet lists. */
const TOP_ROLES_COMPARED = 3;

/** The fewest and most people one comparison holds (a sixth column would be too narrow to read). */
export const MIN_COMPARE = 2;
export const MAX_COMPARE = 5;
/** A position is compared when someone is rated at least this well there (as the roles are listed). */
const MIN_POSITION_RATING = 12;

/** How a number's colour is chosen: ability is on a 0-200 scale, a rating on 1-20. */
export type Scale = "ability" | "rating" | null;

/** One row of the sheet: a value for each person (null when there is none), and how it is shown and judged. */
export interface CompareRow {
  key: string;
  label: string;
  /** The number behind each cell, for judging who is best; null for a cell with none. */
  values: (number | null)[];
  /** What each cell shows. */
  text: (string | null)[];
  /** Whether the highest number is highlighted (not for age, value or wage, where higher is not simply better). */
  judge: boolean;
  scale: Scale;
  /** Who is highlighted when it is decided across rows rather than within this one (the role scores). */
  bestAt?: number[];
  /** The number the gaps are measured to, when it is decided across rows (the best role score of all). */
  top?: number | null;
  /** A yes/no row (a trait): a check where `text` is not null, nothing where it is. */
  check?: boolean;
  /** Everyone compared has it (a trait they share): the row is picked out. */
  shared?: boolean;
}

/** The indexes of the people who are worst in a row. Only with three or more numbers: with two, the worst is just "not the best". */
export function worstIndexes(values: readonly (number | null)[]): number[] {
  const known = values.filter((v): v is number => v !== null);
  if (known.length < 3) return [];
  const low = Math.min(...known);
  if (known.every((v) => v === low)) return [];
  return values.flatMap((v, i) => (v === low ? [i] : []));
}

/** Moves `uid` to index 0 while preserving the relative order of the remaining ids. */
export function moveToFirst(uids: readonly number[], uid: number): number[] {
  if (!uids.includes(uid)) return [...uids];
  return [uid, ...uids.filter((id) => id !== uid)];
}

/** Signed difference between `value` and Column 1's `baseline` ("+3", "−0.7"); null when equal or either is missing. */
export function baselineDiff(
  value: number | null,
  baseline: number | null,
): { text: string; sign: "up" | "down" } | null {
  if (value === null || baseline === null) return null;
  const delta = value - baseline;
  if (Math.abs(delta) < 1e-9) return null;
  const decimals = Number.isInteger(value) && Number.isInteger(baseline) ? 0 : 1;
  const mag = Math.abs(delta).toFixed(decimals);
  if (Number(mag) === 0) return null;
  return delta > 0 ? { text: `+${mag}`, sign: "up" } : { text: `−${mag}`, sign: "down" };
}

/** Which way a row orders the people: highest first, or lowest first. */
export type SortDir = "desc" | "asc";
export interface RowSort {
  key: string;
  dir: SortDir;
}

/** Whether a click on the row's label can order the people (it has numbers). */
export const isSortable = (row: CompareRow): boolean => row.values.some((v) => v !== null);

/** What a click on a row's label does: highest first, then lowest first, then the original order again. */
export function nextSort(current: RowSort | null, key: string): RowSort | null {
  if (current?.key !== key) return { key, dir: "desc" };
  return current.dir === "desc" ? { key, dir: "asc" } : null;
}

/** The indexes of the people in the order a row puts them: by its numbers, a person with none last, ties as they were. */
export function orderBy(values: readonly (number | null)[], dir: SortDir): number[] {
  const sign = dir === "desc" ? -1 : 1;
  return values
    .map((v, i) => ({ v, i }))
    .sort((a, b) => (a.v === null ? (b.v === null ? 0 : 1) : b.v === null ? -1 : sign * (a.v - b.v)) || a.i - b.i)
    .map((x) => x.i);
}

export interface CompareSection {
  title: string;
  rows: CompareRow[];
  /** Starts folded away (the sections that are not on FM's own attribute screens). */
  collapsed?: boolean;
}

/** The ways money is written, given by the screen (it depends on the currency setting). */
export interface Formatters {
  money: (pounds: number) => string;
  wage: (weeklyPounds: number) => string;
}

/** The indexes of the people who are best in a row: the highest number, when the numbers are not all the same. */
export function bestIndexes(values: readonly (number | null)[]): number[] {
  const known = values.filter((v): v is number => v !== null);
  if (known.length < 2) return [];
  const top = Math.max(...known);
  if (known.every((v) => v === top)) return [];
  return values.flatMap((v, i) => (v === top ? [i] : []));
}

/** A row of numbers, shown as they are unless `show` says otherwise. */
function numeric(
  key: string,
  label: string,
  values: (number | null)[],
  opts: { judge?: boolean; scale?: Scale; show?: (n: number) => string } = {},
): CompareRow {
  const show = opts.show ?? ((n: number) => String(n));
  return { key, label, values, text: values.map((v) => (v === null ? null : show(v))), judge: opts.judge ?? false, scale: opts.scale ?? null };
}

/** A numeric row that shows other words than its number (and sorts by the number). */
function withText(row: CompareRow, text: (string | null)[]): CompareRow {
  return { ...row, text };
}

/** A row of words, which is never judged. */
function words(key: string, label: string, text: (string | null)[]): CompareRow {
  return { key, label, values: text.map(() => null), text, judge: false, scale: null };
}

const named = (list: readonly NamedValue[]) => new Map(list.map((n) => [n.name, n.value] as const));

/** The rows of the attribute groups: those with a value for someone, in the groups' order. */
function attributeSections(groups: readonly Group[], values: readonly Map<string, number>[], skip: (g: Group) => boolean): CompareSection[] {
  return groups
    .filter((g) => !g.hiddenInGame && !skip(g))
    .map((g) => ({
      title: g.title,
      rows: g.keys
        .filter((k) => values.some((m) => m.has(k)))
        .map((k) => numeric(k, attributeLabel(k), values.map((m) => m.get(k) ?? null), { judge: true, scale: "rating" })),
    }))
    .filter((s) => s.rows.length > 0);
}

/**
 * A section of values that are not better when higher (personality, the hidden group): shown side by side with 1-20
 * rating colors (matching the player profile), never judged as best/worst, and folded away until opened. A key nobody
 * has a value for is left out.
 */
function plainSection(title: string, keys: readonly string[], values: readonly Map<string, number>[]): CompareSection[] {
  const rows = keys
    .filter((k) => values.some((m) => m.has(k)))
    .map((k) => numeric(`${title.toLowerCase()}.${k}`, attributeLabel(k), values.map((m) => m.get(k) ?? null), { scale: "rating" }));
  return rows.length === 0 ? [] : [{ title, rows, collapsed: true }];
}

/** Personality: the keys of the first person who has any, then any others, in the game's order. */
function personalitySection(people: readonly { personality?: readonly NamedValue[] }[]): CompareSection[] {
  const lists = people.map((p) => p.personality ?? []);
  const keys = [...new Set(lists.flatMap((l) => l.map((n) => n.name)))];
  return plainSection("Personality", keys, lists.map(named));
}

const rep = (key: string, label: string, v: (number | null)[]) => numeric(key, label, v, { judge: true, scale: "ability", show: (n) => String(n) });

/** A contract's end without the day ("Jun 2029"), which is all that is needed to tell two contracts apart. */
const monthYear = (iso: string | null | undefined) => (iso ? formatDate(iso).replace(/^\d{1,2}\s+/, "") : null);

/**
 * The sections to compare players: summary, best roles, attributes (goalkeeping only with a goalkeeper), positions.
 * With `view` = `"forecast"` or `"pa"` (or `true` for `"pa"`), the attributes and roles are the projected ones for
 * anyone who has a projection; everyone else, and the summary, stay as they are today.
 */
export function playerSections(profiles: readonly PlayerProfile[], fmt: Formatters, view: AttrView | boolean = "now"): CompareSection[] {
  const mode: AttrView = typeof view === "boolean" ? (view ? "pa" : "now") : view;
  const per = <T,>(f: (p: PlayerProfile) => T) => profiles.map(f);
  const c = (p: PlayerProfile) => p.person.contract;
  const rolesOf = (p: PlayerProfile) =>
    mode === "forecast" ? p.at_forecast?.roles ?? p.roles : rolesFor(p, mode === "pa");
  const attributesOf = (p: PlayerProfile) => {
    const m = named(p.attributes);
    const list = mode === "forecast" ? p.at_forecast?.attributes : mode === "pa" ? p.at_pa?.attributes : undefined;
    for (const a of list ?? []) m.set(a.name, a.value);
    return m;
  };
  const summary: CompareRow[] = [
    numeric("age", "Age", per((p) => p.person.age ?? null)),
    words("position", "Position", per((p) => p.best_position ?? null)),
    numeric("ca", "Current ability", per((p) => p.ca), { judge: true, scale: "ability" }),
    ...(profiles.some((p) => p.at_forecast != null)
      ? [numeric("forecast_ca", "3-yr forecast", per((p) => p.at_forecast?.target ?? null), { judge: true, scale: "ability" })]
      : []),
    numeric("pa", "Potential ability", per((p) => p.pa), { judge: true, scale: "ability" }),
    withText(
      numeric("value", "Value", per((p) => p.value ?? null), { show: fmt.money }),
      per((p) => {
        if (p.value == null) return c(p)?.not_for_sale ? "Not for sale" : null;
        // not for sale: the last value the game gave him, or the app's estimate as a range
        if (c(p)?.not_for_sale) return `Not for sale · ${valueText(valueKind(p), p.value, p.ca, fmt.money)}`;
        return fmt.money(p.value);
      }),
    ),
    numeric("wage", "Wage", per((p) => (c(p)?.wage ?? null) as number | null), { show: fmt.wage }),
    words("expires", "Contract ends", per((p) => monthYear(c(p)?.expires))),
    ...(profiles.some((p) => c(p)?.loan_from != null || c(p)?.loan_until != null)
      ? [
          words(
            "loan",
            "On loan",
            per((p) => {
              const from = c(p)?.loan_from;
              const until = monthYear(c(p)?.loan_until);
              if (!from && !until) return null;
              return [from ? `From ${from}` : null, until ? `until ${until}` : null].filter(Boolean).join(" · ");
            }),
          ),
        ]
      : []),
    rep("world_reputation", "World rep.", per((p) => p.world_reputation)),
    rep("current_reputation", "Current rep.", per((p) => p.current_reputation)),
    rep("home_reputation", "Home rep.", per((p) => p.home_reputation)),
    words("build", "Height · foot", per((p) => [p.height_cm == null ? null : formatHeight(p.height_cm), preferredFoot(p.left_foot, p.right_foot)].filter(Boolean).join(" · ") || null)),
  ];
  const sections: CompareSection[] = [{ title: "Summary", rows: summary }];

  if (profiles.some((p) => rolesOf(p))) {
    // each one's top three role-and-position pairs, best first (the best role is the first even when no list is held)
    const tops = per((p) => {
      const roles = rolesOf(p);
      const list = topRoles(roles, TOP_ROLES_COMPARED).map((t) => ({ name: t.role.name, position: t.position, score: t.role.score }));
      return list.length > 0 || !roles ? list : [roles.best];
    });
    const rows: CompareRow[] = [];
    for (let i = 0; i < TOP_ROLES_COMPARED; i++) {
      const at = tops.map((t) => t[i] ?? null);
      if (i > 0 && at.every((r) => r === null)) break;
      const row = numeric(i === 0 ? "best_role" : `role_${i + 1}`, i === 0 ? "Best role" : `Role ${i + 1}`, at.map((r) => r?.score ?? null), { judge: true, show: formatScore });
      row.text = at.map((r) => (r ? `${r.name} (${r.position}) ${formatScore(r.score)}` : null));
      rows.push(row);
    }
    // only the single best score of all the role rows is highlighted (not the best of each row)
    const all = rows.flatMap((r) => r.values).filter((v): v is number => v !== null);
    const top = all.length > 0 ? Math.max(...all) : null;
    for (const r of rows) {
      r.judge = false;
      r.top = top;
      r.bestAt = top !== null && all.some((v) => v !== top) ? r.values.flatMap((v, i) => (v === top ? [i] : [])) : [];
    }
    sections.push({ title: "Roles", rows });
  }

  const attrs = per(attributesOf);
  const anyKeeper = profiles.some((p) => p.best_position === "GK");
  sections.push(...attributeSections(PLAYER_GROUPS, attrs, (g) => g.title === "Goalkeeping" && !anyKeeper));
  // personality and the hidden group are on the profile but not on FM's attribute screens (the feet are in the summary)
  sections.push(...personalitySection(profiles.map((p) => p.person)));
  const hidden = PLAYER_GROUPS.find((g) => g.hiddenInGame)?.keys.filter((k) => k !== "left_foot" && k !== "right_foot") ?? [];
  sections.push(...plainSection("Hidden", hidden, attrs));

  sections.push(...traitsSection(profiles));

  const ratings = per((p) => named(p.positions));
  const positions = POSITION_ORDER.filter((pos) => ratings.some((m) => (m.get(pos) ?? 0) >= MIN_POSITION_RATING));
  if (positions.length > 0) {
    sections.push({
      title: "Positions",
      rows: positions.map((pos) => numeric(`pos.${pos}`, pos, ratings.map((m) => m.get(pos) ?? null), { judge: true, scale: "rating" })),
    });
  }
  return sections;
}

/**
 * Traits: a row for every trait anyone compared has, with a check under those who have it. Traits everyone shares
 * come first and are picked out, then those most of them have, each in the picker's order. Not judged or sortable.
 */
export function traitsSection(profiles: readonly { traits?: readonly string[] }[]): CompareSection[] {
  const held = profiles.map((p) => new Set(p.traits ?? []));
  const order = (k: string) => (TRAIT_KEYS.includes(k) ? TRAIT_KEYS.indexOf(k) : TRAIT_KEYS.length);
  const count = (k: string) => held.filter((h) => h.has(k)).length;
  const keys = [...new Set(profiles.flatMap((p) => p.traits ?? []))].sort((a, b) => count(b) - count(a) || order(a) - order(b));
  if (keys.length === 0) return [];
  const rows: CompareRow[] = keys.map((k) => ({
    key: `trait.${k}`,
    label: traitLabel(k),
    values: held.map(() => null),
    text: held.map((h) => (h.has(k) ? "✓" : null)),
    judge: false,
    scale: null,
    check: true,
    shared: profiles.length > 1 && count(k) === profiles.length,
  }));
  return [{ title: "Traits", rows }];
}

/** The sections to compare staff: summary, top jobs, and the staff attribute groups. */
export function staffSections(profiles: readonly StaffProfile[], fmt: Formatters, atPa = false): CompareSection[] {
  const per = <T,>(f: (p: StaffProfile) => T) => profiles.map(f);
  const c = (p: StaffProfile) => p.person.contract;
  const jobsOf = (p: StaffProfile) => jobsFor({ jobs: p.jobs ?? [], jobs_at_pa: p.jobs_at_pa ?? [] }, atPa);
  const attributesOf = (p: StaffProfile) => {
    const m = named(p.attributes);
    if (atPa) for (const a of p.at_pa ?? []) m.set(a.name, a.value);
    return m;
  };
  const summary: CompareRow[] = [
    numeric("age", "Age", per((p) => p.person.age)),
    words("job", "Job", per((p) => (c(p)?.job_type == null ? null : staffJobLabel(c(p)!.job_type)))),
    words("preferred_job", "Preferred job", per((p) => preferredJobName(p.preferred_job) ?? null)),
    numeric("ca", "Current ability", per((p) => p.ca), { judge: true, scale: "ability" }),
    numeric("pa", "Potential ability", per((p) => p.pa), { judge: true, scale: "ability" }),
    numeric("wage", "Wage", per((p) => (c(p)?.wage ?? null) as number | null), { show: fmt.wage }),
    words("expires", "Contract ends", per((p) => monthYear(c(p)?.expires))),
    rep("world_reputation", "World rep.", per((p) => p.world_reputation)),
    rep("current_reputation", "Current rep.", per((p) => p.current_reputation)),
    rep("home_reputation", "Home rep.", per((p) => p.home_reputation)),
  ];
  const sections: CompareSection[] = [{ title: "Summary", rows: summary }];

  if (profiles.some((p) => jobsOf(p).length > 0)) {
    const tops = per((p) => topJobs(jobsOf(p), TOP_ROLES_COMPARED));
    const rows: CompareRow[] = [];
    for (let i = 0; i < TOP_ROLES_COMPARED; i++) {
      const at = tops.map((t) => t[i] ?? null);
      if (i > 0 && at.every((r) => r === null)) break;
      const row = numeric(i === 0 ? "best_job" : `job_${i + 1}`, i === 0 ? "Best job" : `Job ${i + 1}`, at.map((r) => r?.score ?? null), { judge: true, show: formatScore });
      row.text = at.map((r) => (r ? `${r.name} ${formatScore(r.score)}` : null));
      rows.push(row);
    }
    const all = rows.flatMap((r) => r.values).filter((v): v is number => v !== null);
    const top = all.length > 0 ? Math.max(...all) : null;
    for (const r of rows) {
      r.judge = false;
      r.top = top;
      r.bestAt = top !== null && all.some((v) => v !== top) ? r.values.flatMap((v, i) => (v === top ? [i] : [])) : [];
    }
    sections.push({ title: "Jobs", rows });
  }

  const attrs = per(attributesOf);
  return [...sections, ...attributeSections(STAFF_GROUPS, attrs, () => false), ...personalitySection(profiles.map((p) => p.person))];
}
