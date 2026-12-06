import { describe, expect, it } from "vitest";
import type { FormationFit, FormationSlot, PlayerConcerns, SquadConcern } from "../bindings";
import {
  concernCounts,
  filterConcerns,
  filterPlayerConcerns,
  formatFormationDelta,
  formatTop11Fit,
  formatWeakestDiff,
  formationLineAverages,
} from "./squadAnalysis";

const mkConcern = (id: string, category: SquadConcern["category"], severity: SquadConcern["severity"]): SquadConcern => ({
  id,
  category,
  severity,
  title: id,
  detail: "",
  players: [],
});

const mkFormation = (over: Partial<FormationFit> = {}): FormationFit => ({
  name: "4-3-3 DM Wide",
  positions: [],
  is_current: false,
  is_asymmetric: false,
  xi_avg: 15.2,
  xi_total: 167.2,
  delta_vs_current: 0.4,
  fit_score: 15.2,
  filled_slots: 11,
  covered_slots: 8,
  thin_slots: 2,
  uncovered_slots: 1,
  top11_fit: 11,
  dropped_top_players: [],
  weakest_position: "DR",
  weakest_score: 13.8,
  slots: [],
  ...over,
});

describe("squadAnalysis helpers", () => {
  it("filters and counts squad concerns by category", () => {
    const list = [
      mkConcern("a", "tactic_fit", "high"),
      mkConcern("b", "depth", "high"),
      mkConcern("c", "depth", "medium"),
      mkConcern("d", "lifecycle", "low"),
    ];
    expect(concernCounts(list)).toEqual({
      all: 4,
      tactic_fit: 1,
      depth: 2,
      lifecycle: 1,
      profile: 0,
      player: 0,
    });
    expect(filterConcerns(list, "all")).toHaveLength(4);
    expect(filterConcerns(list, "depth").map((c) => c.id)).toEqual(["b", "c"]);
  });

  it("filters per-player concerns by starters and high severity", () => {
    const players: PlayerConcerns[] = [
      {
        uid: 1,
        name: "Starter High",
        short_name: "Starter",
        position: "DC",
        age: 31,
        ability: 150,
        nation_uid: null,
        first_team: true,
        starter_slot: 2,
        starter_position: "DC",
        starter_role: "Centre-Back",
        items: [{ severity: "high", category: "tactic_fit", label: "Slow", detail: "" }],
      },
      {
        uid: 2,
        name: "Backup Med",
        short_name: "Backup",
        position: "MC",
        age: 24,
        ability: 135,
        nation_uid: null,
        first_team: true,
        starter_slot: null,
        starter_position: null,
        starter_role: null,
        items: [{ severity: "medium", category: "player", label: "Inconsistent", detail: "" }],
      },
    ];
    expect(filterPlayerConcerns(players, "all")).toHaveLength(2);
    expect(filterPlayerConcerns(players, "starters").map((p) => p.uid)).toEqual([1]);
    expect(filterPlayerConcerns(players, "high").map((p) => p.uid)).toEqual([1]);
  });

  it("formats formation deltas and top-11 fit summaries", () => {
    expect(formatFormationDelta(mkFormation({ is_current: true, delta_vs_current: 0 }))).toBe("Current");
    expect(formatFormationDelta(mkFormation({ delta_vs_current: 0.42 }))).toBe("+0.42");
    expect(formatFormationDelta(mkFormation({ delta_vs_current: -0.35 }))).toBe("−0.35");
    expect(formatFormationDelta(mkFormation({ delta_vs_current: 0.001 }))).toBe("0");
    expect(formatFormationDelta(mkFormation({ delta_vs_current: null }))).toBe("—");
    expect(formatTop11Fit(mkFormation({ top11_fit: 11, dropped_top_players: [] }))).toEqual({
      badge: "11/11",
      dropped: null,
      tooltip: "All 11 of your highest-rated players start in this formation",
    });
    expect(formatTop11Fit(mkFormation({ top11_fit: 9, dropped_top_players: ["Mendes", "Neves"] }))).toEqual({
      badge: "9/11",
      dropped: "Out: Mendes, Neves",
      tooltip: "9 of your 11 highest-rated players start. Left out: Mendes, Neves",
    });
    expect(formatWeakestDiff(13.8, 15.2)).toBe("−1.4");
    expect(formatWeakestDiff(15.2, 15.2)).toBe("0");
    expect(formatWeakestDiff(15.5, 15.2)).toBe("+0.3");
  });

  it("computes DEF / MID / ATT line averages excluding GK", () => {
    const mkSlot = (position: string, score: number | null): FormationSlot => ({
      index: 0,
      position,
      uid: score !== null ? 1 : null,
      name: "P",
      short_name: "P",
      role: null,
      score,
      ability: null,
      cover: "Covered",
      injury: null,
      injury_name: null,
      injury_return: null,
      injury_fit: null,
      injury_days: null,
    });
    const avg = formationLineAverages([
      mkSlot("GK", 18.0),
      mkSlot("DL", 12.0),
      mkSlot("DC", 14.0),
      mkSlot("DM", 13.0),
      mkSlot("MC", 15.0),
      mkSlot("AML", 16.0),
      mkSlot("ST", 14.0),
      mkSlot("DR", null),
    ]);
    expect(avg.def).toBeCloseTo(13.0);
    expect(avg.mid).toBeCloseTo(14.0);
    expect(avg.att).toBeCloseTo(15.0);
  });
});
