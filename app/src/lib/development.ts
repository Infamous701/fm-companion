// Pure helpers for the Squad Development cards: scope filtering, riser/faller ranking, summary KPIs, and sorting.

import type { DevelopmentRange, SquadMoverRow } from "../bindings";

export const DEVELOPMENT_RANGES: { key: DevelopmentRange; label: string }[] = [
  { key: "3m", label: "3m" },
  { key: "6m", label: "6m" },
  { key: "1y", label: "1y" },
  { key: "all", label: "All" },
];

export type DevelopmentScope = "all" | "first_team" | "youth" | "loan";

export const DEVELOPMENT_SCOPES: { key: DevelopmentScope; label: string }[] = [
  { key: "all", label: "All" },
  { key: "first_team", label: "First team" },
  { key: "youth", label: "Youth" },
  { key: "loan", label: "Out on loan" },
];

export type DevelopmentSortKey =
  | "ca_delta"
  | "attr_net"
  | "value"
  | "value_delta"
  | "ca"
  | "pa"
  | "forecast_ca"
  | "age"
  | "name";

/** Filters club players by team scope: first team (team_type === 0, not loaned out), youth (team_type > 0, not loaned out), or out on loan. */
export function filterByScope(players: SquadMoverRow[], scope: DevelopmentScope): SquadMoverRow[] {
  switch (scope) {
    case "all":
      return players;
    case "first_team":
      return players.filter((p) => !p.on_loan && p.team_type === 0);
    case "youth":
      return players.filter((p) => !p.on_loan && p.team_type !== null && p.team_type > 0);
    case "loan":
      return players.filter((p) => p.on_loan);
  }
}

export interface DevelopmentSummary {
  total: number;
  risers: number;
  fallers: number;
  unchanged: number;
  biggestGain: SquadMoverRow | null;
  biggestDrop: SquadMoverRow | null;
  biggestValueGain: SquadMoverRow | null;
  biggestValueDrop: SquadMoverRow | null;
  totalValueDelta: number | null;
  totalAttrNet: number;
  playersWithAttrChanges: number;
}

/** Headline counts and biggest movers for the currently scoped list. */
export function summarizeDevelopment(players: SquadMoverRow[]): DevelopmentSummary {
  let risers = 0;
  let fallers = 0;
  let unchanged = 0;
  let biggestGain: SquadMoverRow | null = null;
  let biggestDrop: SquadMoverRow | null = null;
  let biggestValueGain: SquadMoverRow | null = null;
  let biggestValueDrop: SquadMoverRow | null = null;
  let totalValueDelta = 0;
  let hasValueDelta = false;
  let totalAttrNet = 0;
  let playersWithAttrChanges = 0;

  for (const p of players) {
    totalAttrNet += p.attr_net;
    if (p.top_attr_changes.length > 0) playersWithAttrChanges++;
    if (p.value_delta != null) {
      totalValueDelta += p.value_delta;
      hasValueDelta = true;
      if (
        p.value_delta > 0 &&
        (biggestValueGain === null || p.value_delta > (biggestValueGain.value_delta ?? 0))
      ) {
        biggestValueGain = p;
      }
      if (
        p.value_delta < 0 &&
        (biggestValueDrop === null || p.value_delta < (biggestValueDrop.value_delta ?? 0))
      ) {
        biggestValueDrop = p;
      }
    }
    if (p.ca_delta > 0 || (p.ca_delta === 0 && p.attr_net > 0)) {
      risers++;
    } else if (p.ca_delta < 0 || (p.ca_delta === 0 && p.attr_net < 0)) {
      fallers++;
    } else {
      unchanged++;
    }
    if (
      p.ca_delta > 0 &&
      (biggestGain === null ||
        p.ca_delta > biggestGain.ca_delta ||
        (p.ca_delta === biggestGain.ca_delta && p.attr_net > biggestGain.attr_net))
    ) {
      biggestGain = p;
    }
    if (
      p.ca_delta < 0 &&
      (biggestDrop === null ||
        p.ca_delta < biggestDrop.ca_delta ||
        (p.ca_delta === biggestDrop.ca_delta && p.attr_net < biggestDrop.attr_net))
    ) {
      biggestDrop = p;
    }
  }

  return {
    total: players.length,
    risers,
    fallers,
    unchanged,
    biggestGain,
    biggestDrop,
    biggestValueGain,
    biggestValueDrop,
    totalValueDelta: hasValueDelta ? totalValueDelta : null,
    totalAttrNet,
    playersWithAttrChanges,
  };
}

/** Percentage of PA reached (0..100). */
export function paPercent(ca: number, pa: number): number {
  if (pa <= 0) return 0;
  return Math.max(0, Math.min(100, Math.round((ca / pa) * 100)));
}

/** Splits players into all risers (positive movement) and all fallers (negative movement) in impact order. */
export function splitMovers(
  players: SquadMoverRow[],
  limit?: number,
): { risers: SquadMoverRow[]; fallers: SquadMoverRow[] } {
  const risers = players
    .filter((p) => p.ca_delta > 0 || (p.ca_delta === 0 && p.attr_net > 0))
    .sort((a, b) => b.ca_delta - a.ca_delta || b.attr_net - a.attr_net || b.ca - a.ca);

  const fallers = players
    .filter((p) => p.ca_delta < 0 || (p.ca_delta === 0 && p.attr_net < 0))
    .sort((a, b) => a.ca_delta - b.ca_delta || a.attr_net - b.attr_net || b.ca - a.ca);

  return {
    risers: limit === undefined ? risers : risers.slice(0, limit),
    fallers: limit === undefined ? fallers : fallers.slice(0, limit),
  };
}

/** Sorts a copy of `players` by `key` and direction (`desc`). Nulls always sort last. */
export function sortMovers(
  players: SquadMoverRow[],
  key: DevelopmentSortKey,
  desc: boolean,
): SquadMoverRow[] {
  const dir = desc ? -1 : 1;
  return [...players].sort((a, b) => {
    if (key === "name") {
      return dir * a.name.localeCompare(b.name);
    }
    const av = a[key];
    const bv = b[key];
    if (av == null && bv == null) return a.name.localeCompare(b.name);
    if (av == null) return 1;
    if (bv == null) return -1;
    if (av !== bv) return dir * (av - bv);
    return b.ca_delta - a.ca_delta || b.ca - a.ca || a.name.localeCompare(b.name);
  });
}

/** Short pill label for an attribute key (e.g. "first_touch" -> "First Touch", "off_the_ball" -> "Off The Ball"). */
export function formatAttrName(key: string): string {
  return key
    .split("_")
    .filter(Boolean)
    .map((w) => w[0].toUpperCase() + w.slice(1))
    .join(" ");
}

/** Compact 3-4 char label for tight attribute change pills. */
const SHORT_ATTR: Record<string, string> = {
  acceleration: "Acc",
  aerial_reach: "Aer",
  aggression: "Agg",
  agility: "Agi",
  anticipation: "Ant",
  balance: "Bal",
  bravery: "Bra",
  command_of_area: "Cmd",
  communication: "Com",
  composure: "Cmp",
  concentration: "Cnt",
  corners: "Cor",
  crossing: "Cro",
  decisions: "Dec",
  determination: "Det",
  dribbling: "Dri",
  eccentricity: "Ecc",
  finishing: "Fin",
  first_touch: "Fir",
  flair: "Fla",
  free_kick_taking: "Fre",
  handling: "Han",
  heading: "Hea",
  jumping_reach: "Jum",
  kicking: "Kic",
  leadership: "Ldr",
  long_shots: "Lon",
  long_throws: "LTh",
  marking: "Mar",
  natural_fitness: "Nat",
  off_the_ball: "OtB",
  one_on_ones: "1v1",
  pace: "Pac",
  passing: "Pas",
  penalty_taking: "Pen",
  positioning: "Pos",
  punching: "Pun",
  reflexes: "Ref",
  rushing_out: "Rus",
  stamina: "Sta",
  strength: "Str",
  tackling: "Tck",
  teamwork: "Tea",
  technique: "Tec",
  throwing: "Thr",
  vision: "Vis",
  work_rate: "Wor",
};

export function shortAttrName(key: string): string {
  return SHORT_ATTR[key] ?? formatAttrName(key).slice(0, 4);
}
