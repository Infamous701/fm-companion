import type {
  ConcernCategory,
  ConcernSeverity,
  FormationFit,
  PlayerConcerns,
  SquadConcern,
} from "../bindings";

export type ConcernFilter = "all" | ConcernCategory;
export type PlayerConcernFilter = "all" | "starters" | "high";

export const CONCERN_CATEGORY_LABELS: Record<ConcernCategory, string> = {
  tactic_fit: "Tactic Fit",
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
  if (Math.abs(f.delta_vs_current) < 0.005) return "0.00";
  return f.delta_vs_current > 0
    ? `+${f.delta_vs_current.toFixed(2)}`
    : `−${Math.abs(f.delta_vs_current).toFixed(2)}`;
}

/** Format how many of the club's top 11 players fit into the formation. */
export function formatTop11Fit(f: FormationFit): { badge: string; dropped: string | null } {
  const badge = `${f.top11_fit}/11`;
  if (f.dropped_top_players.length === 0) return { badge, dropped: null };
  const shown = f.dropped_top_players.slice(0, 2).join(", ");
  const extra = f.dropped_top_players.length > 2 ? ` +${f.dropped_top_players.length - 2}` : "";
  return { badge, dropped: `Drops ${shown}${extra}` };
}
