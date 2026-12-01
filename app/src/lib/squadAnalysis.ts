import type {
  ConcernCategory,
  ConcernSeverity,
  FormationFit,
  FormationSlot,
  PlayerConcerns,
  SquadConcern,
} from "../bindings";
import { formatScore } from "./roles";

export type ConcernFilter = "all" | ConcernCategory;
export type PlayerConcernFilter = "all" | "starters" | "high";

export const CONCERN_CATEGORY_LABELS: Record<ConcernCategory, string> = {
  tactic_fit: "Formation",
  depth: "Depth & Roles",
  lifecycle: "Lifecycle",
  profile: "Squad Profile",
  player: "Player Risk",
};

export const SEVERITY_LABELS: Record<ConcernSeverity, string> = {
  high: "High",
  medium: "Medium",
  low: "Note",
};

/** Filter squad-level concerns by category. */
export function filterConcerns(concerns: SquadConcern[], category: ConcernFilter): SquadConcern[] {
  if (category === "all") return concerns;
  return concerns.filter((c) => c.category === category);
}

/** Count concerns per category for filter pill badges. */
export function concernCounts(concerns: SquadConcern[]): Record<ConcernFilter, number> {
  const counts: Record<ConcernFilter, number> = {
    all: concerns.length,
    tactic_fit: 0,
    depth: 0,
    lifecycle: 0,
    profile: 0,
    player: 0,
  };
  for (const c of concerns) {
    counts[c.category] += 1;
  }
  return counts;
}

/** Filter per-player concerns by scope (all flagged, starting XI only, or high-severity only). */
export function filterPlayerConcerns(
  players: PlayerConcerns[],
  filter: PlayerConcernFilter,
): PlayerConcerns[] {
  if (filter === "starters") return players.filter((p) => p.starter_slot !== null);
  if (filter === "high") return players.filter((p) => p.items.some((i) => i.severity === "high"));
  return players;
}

/** Format a formation's delta against the user's current tactic ("+0.12", "−0.05", "Current", or "—"). */
export function formatFormationDelta(f: FormationFit): string {
  if (f.is_current) return "Current";
  if (f.delta_vs_current === null) return "—";
  if (Math.abs(f.delta_vs_current) < 0.005) return "0";
  return f.delta_vs_current > 0
    ? `+${formatScore(f.delta_vs_current)}`
    : `−${formatScore(Math.abs(f.delta_vs_current))}`;
}

/** Format how many of the club's 11 highest-rated players fit into the formation. */
export function formatTop11Fit(f: FormationFit): { badge: string; dropped: string | null; tooltip: string } {
  const badge = `${f.top11_fit}/11`;
  if (f.dropped_top_players.length === 0) {
    return {
      badge,
      dropped: null,
      tooltip: "All 11 of your highest-rated players start in this formation",
    };
  }
  const shown = f.dropped_top_players.slice(0, 2).join(", ");
  const extra = f.dropped_top_players.length > 2 ? ` +${f.dropped_top_players.length - 2}` : "";
  return {
    badge,
    dropped: `Out: ${shown}${extra}`,
    tooltip: `${f.top11_fit} of your 11 highest-rated players start. Left out: ${f.dropped_top_players.join(", ")}`,
  };
}

/** Format how far a formation's weakest starter sits below its XI average (e.g. "−1.40" or "0.00"). */
export function formatWeakestDiff(weakestScore: number, xiAvg: number): string {
  const diff = weakestScore - xiAvg;
  if (Math.abs(diff) < 0.005) return "0";
  return diff > 0 ? `+${formatScore(diff)}` : `−${formatScore(Math.abs(diff))}`;
}

const DEF_POSITIONS = new Set(["DL", "DC", "DR", "WBL", "WBR", "SW"]);
const MID_POSITIONS = new Set(["DM", "ML", "MC", "MR"]);
const ATT_POSITIONS = new Set(["AML", "AMC", "AMR", "ST"]);

/** Average starter rating per outfield line (DEF / MID / ATT), excluding GK and unfilled slots. */
export function formationLineAverages(slots: FormationSlot[]): {
  def: number | null;
  mid: number | null;
  att: number | null;
} {
  let defSum = 0;
  let defN = 0;
  let midSum = 0;
  let midN = 0;
  let attSum = 0;
  let attN = 0;
  for (const s of slots) {
    if (s.score === null) continue;
    if (DEF_POSITIONS.has(s.position)) {
      defSum += s.score;
      defN += 1;
    } else if (MID_POSITIONS.has(s.position)) {
      midSum += s.score;
      midN += 1;
    } else if (ATT_POSITIONS.has(s.position)) {
      attSum += s.score;
      attN += 1;
    }
  }
  return {
    def: defN > 0 ? defSum / defN : null,
    mid: midN > 0 ? midSum / midN : null,
    att: attN > 0 ? attSum / attN : null,
  };
}
