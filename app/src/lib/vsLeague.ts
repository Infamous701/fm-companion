// The Versus tab's Overall card: the order of its summary rows and the league ladder's rows.

import type { Filter, LadderEntry, LeagueMetric, PlayerVsLeague, Sort } from "../bindings";

/** The Overall card's two columns: ability (CA, its forecast, PA) on the left; the role, age, wage and world reputation on the right
 *  (anything else after them). */
const LEFT = ["ca", "forecast", "pa"];
const RIGHT = ["best_role", "age", "wage", "world_rep"];

export function summaryColumns(metrics: readonly LeagueMetric[]): [LeagueMetric[], LeagueMetric[]] {
  const at = (order: string[], k: string) => {
    const i = order.indexOf(k);
    return i < 0 ? order.length : i;
  };
  const left = metrics.filter((m) => LEFT.includes(m.key)).sort((a, b) => at(LEFT, a.key) - at(LEFT, b.key));
  const right = metrics.filter((m) => !LEFT.includes(m.key)).sort((a, b) => at(RIGHT, a.key) - at(RIGHT, b.key));
  return [left, right];
}

export interface MetricColumn {
  title: string;
  tag?: "key" | "pref" | "hidden";
  items: LeagueMetric[];
}

/** Splits role attributes into Key (left) and Preferable (right) columns; falls back to two balanced columns when unlabelled. */
export function attributeColumns(metrics: readonly LeagueMetric[]): MetricColumn[] {
  const key = metrics.filter((m) => m.emphasis === "key");
  const pref = metrics.filter((m) => m.emphasis === "preferable");
  const other = metrics.filter((m) => m.emphasis !== "key" && m.emphasis !== "preferable");
  if (key.length > 0 && pref.length > 0) {
    return [
      { title: "Key", tag: "key", items: key },
      { title: "Preferable", tag: "pref", items: [...pref, ...other] },
    ];
  }
  const mid = Math.ceil(metrics.length / 2);
  const cols: MetricColumn[] = [
    { title: key.length > 0 ? "Key" : "", tag: key.length > 0 ? "key" : undefined, items: metrics.slice(0, mid) },
  ];
  if (metrics.length > mid) cols.push({ title: "", items: metrics.slice(mid) });
  return cols;
}

/** Splits Personality & Hidden metrics into Personality (left) and Hidden (right) columns. */
export function personalityColumns(metrics: readonly LeagueMetric[]): MetricColumn[] {
  const personality = metrics.filter((m) => m.emphasis !== "hidden");
  const hidden = metrics.filter((m) => m.emphasis === "hidden");
  const cols: MetricColumn[] = [];
  if (personality.length > 0) cols.push({ title: "Personality", items: personality });
  if (hidden.length > 0) cols.push({ title: "Hidden", tag: "hidden", items: hidden });
  return cols;
}

/** Half-width scale (in attribute points) for diverging delta bars in a card: at least 6 so small deltas aren't exaggerated. */
export function divergingScale(metrics: readonly LeagueMetric[]): number {
  let maxAbs = 6;
  for (const m of metrics) {
    const a = Math.abs(m.delta);
    if (a > maxAbs) maxAbs = a;
  }
  return maxAbs;
}

export type VsMode = "now" | "forecast" | "pa";

/** The mode an ability row picks when clicked (CA: now, 3Y Forecast CA: forecast, PA: PA), or null when the row
 *  picks nothing (another row, or a projection this player does not have). */
export function rowMode(key: string, has: { has_forecast: boolean; has_pa: boolean }): VsMode | null {
  if (key === "ca") return "now";
  if (key === "forecast") return has.has_forecast ? "forecast" : null;
  if (key === "pa") return has.has_pa ? "pa" : null;
  return null;
}

export type LadderRow = { kind: "entry"; entry: LadderEntry } | { kind: "gap"; key: string };

/** The ladder's rows with a gap row wherever the ranking skips players. */
export function ladderRows(entries: readonly LadderEntry[]): LadderRow[] {
  const out: LadderRow[] = [];
  entries.forEach((e, i) => {
    const prev = entries[i - 1];
    if (prev && e.place > prev.place + 1) out.push({ kind: "gap", key: `gap-${prev.place}` });
    out.push({ kind: "entry", entry: e });
  });
  return out;
}

/** An age in whole years ("25"), as the profile shows it. */
export function ageYears(years: number): string {
  return String(Math.floor(years));
}

/** An age difference from the average: "+1.4 yrs", "−2.0 yrs", "avg" when within a month or so. */
export function ageDelta(delta: number): string {
  if (Math.abs(delta) < 0.1) return "avg";
  return `${delta > 0 ? "+" : "−"}${Math.abs(delta).toFixed(1)} yrs`;
}

/**
 * The full ranking behind the ladder, as a Players list: the same peers (first-team players of the player's gender at
 * the cohort's best positions, in the league or the user's squad) with the role's score as a column, best first. The
 * score is the one the tab is showing (today, the 3-year forecast or at PA). Null without a role to rank by.
 */
export function fullRankingAsk(
  d: Pick<
    PlayerVsLeague,
    "role_name" | "role_position" | "is_my_squad" | "competition_name" | "leagues" | "cohort_positions" | "is_female"
  >,
  mode: VsMode,
): { filters: Filter[]; columns: string[]; sort: Sort } | null {
  if (!d.role_name || !d.role_position) return null;
  const filters: Filter[] = [];
  if (d.is_my_squad) {
    const club = d.leagues.find((l) => l.is_my_squad)?.club_uid;
    if (club == null) return null;
    filters.push({ field: "club_uid", op: "eq", value: club });
  } else {
    filters.push({ field: "division", op: "eq", value: d.competition_name });
  }
  filters.push({ field: "team_type", op: "eq", value: 0 });
  filters.push({ field: "female", op: "eq", value: d.is_female });
  if (d.cohort_positions.length === 1) {
    filters.push({ field: "best_position", op: "eq", value: d.cohort_positions[0] });
  } else if (d.cohort_positions.length > 1) {
    filters.push({ field: "best_position", op: "in", value: d.cohort_positions });
  }
  const prefix = mode === "forecast" ? "role_forecast" : mode === "pa" ? "role_pa" : "role";
  const column = `${prefix}.${d.role_position}.${d.role_name}`;
  return { filters, columns: [column], sort: { field: column, desc: true } };
}
