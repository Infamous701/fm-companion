// The player profile's Stats tab: a player's competitive season lines (league, cups) for the last and the current
// season, a line per club and kind of competition, and his detailed statistics as totals or per 90 minutes. Pure, so
// the sums, per-90 values and percentages are unit-tested.

import type { SeasonLine } from "../bindings";
import { seasonName } from "./overview";

/** "2030/31" for the season that starts in 2030; "2030" for a league that plays a calendar year. */
export function seasonLabel(season: number, calendar = false): string {
  return seasonName(season, calendar);
}

/** The game's kinds of competition, as the tab names them. */
export function kindLabel(kind: number): string {
  return kind === 1 ? "League" : kind === 2 ? "Cups" : "Other";
}

/**
 * The seasons the lines cover, by how many seasons ago they are (0 this season, 1 last season), this season first. A
 * line's season is its own league's: in March a calendar-year league is in 2031 while a European one is in 2030/31,
 * and both are this season.
 */
export function agesIn(lines: SeasonLine[]): number[] {
  return [...new Set(lines.map((l) => l.ago))].sort((a, b) => a - b);
}

/** The season the tab opens on: this season once he has played in it, else last season. `null` without lines. */
export function defaultAgo(lines: SeasonLine[]): number | null {
  return agesIn(lines)[0] ?? null;
}

/** The name of the season `ago` seasons ago for these lines: "2030/31", "2031", or both for a player who moved between such leagues ("2031 · 2030/31"). */
export function agoLabel(lines: SeasonLine[], ago: number): string {
  const names = lines.filter((l) => l.ago === ago).map((l) => seasonLabel(l.season, l.calendar));
  return [...new Set(names)].join(" · ");
}

/** The average match rating, two decimals as the game shows it; `null` without a rated appearance. */
export function averageRating(l: { rated_apps: number; rating_sum: number }): number | null {
  if (l.rated_apps <= 0) return null;
  // rating_sum is the sum of ratings x 10: rounded half up to hundredths
  return Math.round((l.rating_sum * 10) / l.rated_apps) / 100;
}

/** Every number on a line by name: the line's own counts plus the detailed statistics, when read. */
export type StatRecord = Record<string, number>;

const BASE_KEYS = ["starts", "subs", "goals", "assists", "player_of_match", "yellows", "reds", "rated_apps", "rating_sum", "fouls", "fouls_against"] as const;

/** One line as a record; `hasDetail` is false when the scan did not read the detailed statistics. */
export function recordOf(l: SeasonLine): { record: StatRecord; hasDetail: boolean } {
  const record: StatRecord = {};
  for (const k of BASE_KEYS) record[k] = l[k];
  for (const [k, v] of Object.entries(l.detail ?? {})) record[k] = v;
  return { record, hasDetail: l.detail != null };
}

/** The sum of several lines (one season: every club and kind). The detail counts only when every line has it. */
export function totalOf(lines: SeasonLine[]): { record: StatRecord; hasDetail: boolean } {
  const record: StatRecord = {};
  let hasDetail = lines.length > 0;
  for (const l of lines) {
    const r = recordOf(l);
    hasDetail &&= r.hasDetail;
    for (const [k, v] of Object.entries(r.record)) record[k] = (record[k] ?? 0) + v;
  }
  return { record, hasDetail };
}

/** Totals or per 90 minutes. */
export type StatMode = "total" | "per90";
export const STAT_MODE_KEY = "profile.stats.mode";
export const isStatMode = (v: unknown): v is StatMode => v === "total" || v === "per90";

/** Below this many minutes per-90 values say little, so the tab shows totals. */
export const MIN_PER90_MINUTES = 90;

/** Whether per-90 values can be shown for a record. */
export const canPer90 = (r: StatRecord): boolean => (r.minutes ?? 0) >= MIN_PER90_MINUTES;

/** How a statistic is worked out from a record. */
export type StatDef =
  /** `totalOnly`: a count that means nothing per 90 minutes (clean sheets) */
  | { label: string; kind: "count"; key: string; title?: string; totalOnly?: boolean }
  /** a value kept in hundredths (xG) */
  | { label: string; kind: "xg"; key: string; title?: string }
  /** a share of two counts, the same in either mode */
  | { label: string; kind: "pct"; num: string; den: string; title?: string }
  /** distance, kept in units of 10 m */
  | { label: string; kind: "km"; key: string; title?: string }
  /** several counts added up */
  | { label: string; kind: "sum"; keys: string[]; title?: string }
  /** expected goals on target faced minus goals conceded (hundredths minus whole goals) */
  | { label: string; kind: "prevented"; title?: string };

export type StatGroup = { title: string; stats: StatDef[] };

const SAVES = ["saves_held", "saves_parried", "saves_tipped"];

/** The outfield groups, in the order the tab shows them. */
export const OUTFIELD_GROUPS: StatGroup[] = [
  {
    title: "Attacking",
    stats: [
      { label: "Goals", kind: "count", key: "goals" },
      { label: "xG", kind: "xg", key: "xg", title: "Expected goals" },
      { label: "Shots", kind: "count", key: "shots" },
      { label: "On target", kind: "pct", num: "shots_on_target", den: "shots", title: "Shots on target" },
      { label: "Dribbles", kind: "count", key: "dribbles" },
      { label: "Offsides", kind: "count", key: "offsides" },
    ],
  },
  {
    title: "Passing",
    stats: [
      { label: "Assists", kind: "count", key: "assists" },
      { label: "xA", kind: "xg", key: "xa", title: "Expected assists" },
      { label: "Passes completed", kind: "count", key: "passes_completed" },
      { label: "Pass completion", kind: "pct", num: "passes_completed", den: "passes_attempted" },
      { label: "Key passes", kind: "count", key: "key_passes" },
      { label: "Chances created", kind: "count", key: "chances_created" },
      { label: "Progressive passes", kind: "count", key: "progressive_passes" },
      { label: "Crosses completed", kind: "count", key: "crosses_completed" },
      { label: "Cross completion", kind: "pct", num: "crosses_completed", den: "crosses_attempted" },
    ],
  },
  {
    title: "Defending",
    stats: [
      { label: "Tackles won", kind: "count", key: "tackles_won" },
      { label: "Tackle success", kind: "pct", num: "tackles_won", den: "tackles_attempted" },
      { label: "Key tackles", kind: "count", key: "key_tackles" },
      { label: "Interceptions", kind: "count", key: "interceptions" },
      { label: "Headers won", kind: "count", key: "headers_won" },
      { label: "Header success", kind: "pct", num: "headers_won", den: "headers_attempted" },
      { label: "Key headers", kind: "count", key: "key_headers" },
      { label: "Shots blocked", kind: "count", key: "shots_blocked" },
      { label: "Clearances", kind: "count", key: "clearances" },
    ],
  },
  {
    title: "Possession and physical",
    stats: [
      { label: "Possession won", kind: "count", key: "possession_won" },
      { label: "Possession lost", kind: "count", key: "possession_lost" },
      { label: "Sprints", kind: "count", key: "sprints" },
      { label: "Distance", kind: "km", key: "distance" },
      { label: "Fouls", kind: "count", key: "fouls" },
      { label: "Fouled", kind: "count", key: "fouls_against", title: "Fouls against him" },
    ],
  },
];

/** The goalkeeping group, first for a goalkeeper. */
export const GOALKEEPING_GROUP: StatGroup = {
  title: "Goalkeeping",
  stats: [
    { label: "Conceded", kind: "count", key: "goals_conceded" },
    { label: "Clean sheets", kind: "count", key: "clean_sheets", totalOnly: true, title: "For the season, in either view" },
    { label: "Saves", kind: "sum", keys: SAVES, title: "Held, parried and tipped" },
    { label: "Save rate", kind: "pct", num: "saves", den: "shots_faced", title: "Saves out of shots on target faced (saves and goals conceded)" },
    { label: "xG prevented", kind: "prevented", title: "Expected goals on target faced, minus goals conceded" },
    { label: "Passes completed", kind: "count", key: "passes_completed" },
    { label: "Pass completion", kind: "pct", num: "passes_completed", den: "passes_attempted" },
  ],
};

/** Whether a record is a goalkeeper's: he has goals conceded, a clean sheet or a save. */
export function isGoalkeeping(r: StatRecord): boolean {
  return (r.goals_conceded ?? 0) > 0 || (r.clean_sheets ?? 0) > 0 || SAVES.some((k) => (r[k] ?? 0) > 0) || (r.xgot_faced ?? 0) > 0;
}

/**
 * The groups to show: for a goalkeeper (by his best position or his record) goalkeeping, then possession and physical
 * (the file keeps a goalkeeper's saves where an outfield player's headers and tackles are, so those read 0 for him);
 * for anyone else the outfield groups.
 */
export function groupsFor(r: StatRecord, bestPosition: string | null): StatGroup[] {
  const keeper = bestPosition === "GK" || isGoalkeeping(r);
  return keeper ? [GOALKEEPING_GROUP, OUTFIELD_GROUPS[OUTFIELD_GROUPS.length - 1]] : OUTFIELD_GROUPS;
}

/** Values derived from several keys, available to `pct` like any count. */
function withDerived(r: StatRecord): StatRecord {
  const saves = SAVES.reduce((s, k) => s + (r[k] ?? 0), 0);
  return { ...r, saves, shots_faced: saves + (r.goals_conceded ?? 0) };
}

/** A statistic shown: its text, and the number behind it for a tooltip or comparison (`null` for none). */
export type StatValue = { text: string; value: number | null };

const per = (v: number, minutes: number, mode: StatMode): number => (mode === "per90" ? (v * 90) / minutes : v);

/** One statistic for a record, as totals or per 90 minutes (shares are the same in either). */
export function statValue(def: StatDef, rec: StatRecord, mode: StatMode): StatValue {
  const r = withDerived(rec);
  const minutes = r.minutes ?? 0;
  const totalOnly = def.kind === "count" && def.totalOnly === true;
  const m: StatMode = mode === "per90" && minutes >= MIN_PER90_MINUTES && !totalOnly ? "per90" : "total";
  const count = (v: number): StatValue => {
    const x = per(v, minutes, m);
    return { text: m === "per90" ? x.toFixed(2) : String(Math.round(x)), value: x };
  };
  switch (def.kind) {
    case "count":
      return count(r[def.key] ?? 0);
    case "sum":
      return count(def.keys.reduce((s, k) => s + (r[k] ?? 0), 0));
    case "xg": {
      const x = per((r[def.key] ?? 0) / 100, minutes, m);
      return { text: x.toFixed(2), value: x };
    }
    case "km": {
      // units of 10 m: 100 of them are a kilometre
      const x = per((r[def.key] ?? 0) / 100, minutes, m);
      return { text: `${x.toFixed(1)} km`, value: x };
    }
    case "pct": {
      const den = r[def.den] ?? 0;
      if (den <= 0) return { text: "–", value: null };
      const x = ((r[def.num] ?? 0) * 100) / den;
      return { text: `${Math.round(x)}%`, value: x };
    }
    case "prevented": {
      const x = per((r.xgot_faced ?? 0) / 100 - (r.goals_conceded ?? 0), minutes, m);
      const t = x.toFixed(2);
      return { text: x > 0 ? `+${t}` : t === "-0.00" ? "0.00" : t, value: x };
    }
  }
}

/** Minutes as "2,975 min". */
export function minutesText(minutes: number | undefined): string {
  return minutes == null ? "–" : `${minutes.toLocaleString("en-GB")} min`;
}
