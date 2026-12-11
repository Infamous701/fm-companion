import { describe, expect, it } from "vitest";
import type { LadderEntry, LeagueMetric } from "../bindings";
import { ageDelta, ageYears, fullRankingAsk, ladderRows, rowMode, summaryColumns } from "./vsLeague";

const metric = (key: string): LeagueMetric => ({
  key,
  label: key,
  kind: "ability",
  emphasis: "summary",
  value: 0,
  league_avg: 0,
  delta: 0,
  top_pct: 50,
  rank: 1,
  total: 1,
  max_scale: 200,
});

const entry = (place: number, rank = place): LadderEntry => ({
  person_uid: place,
  name: `P${place}`,
  club_uid: null,
  club_name: null,
  score: 20 - place / 10,
  age: 25,
  value: null,
  value_estimate: false,
  ca: 150,
  forecast_ca: 155,
  pa: 160,
  contract_end: "2028-06-30",
  rank,
  place,
  is_player: place === 12,
});

describe("summaryColumns", () => {
  const keys = (cols: [LeagueMetric[], LeagueMetric[]]) => cols.map((c) => c.map((m) => m.key));

  it("puts CA, forecast and PA on the left; role, age, wage and reputation on the right", () => {
    const cols = summaryColumns(["wage", "world_rep", "best_role", "pa", "ca", "age", "forecast"].map(metric));
    expect(keys(cols)).toEqual([
      ["ca", "forecast", "pa"],
      ["best_role", "age", "wage", "world_rep"],
    ]);
  });

  it("keeps a missing row missing and unknown rows last on the right", () => {
    expect(keys(summaryColumns(["x", "pa", "ca", "wage"].map(metric)))).toEqual([["ca", "pa"], ["wage", "x"]]);
  });
});

describe("ladderRows", () => {
  it("puts a gap where the ranking skips players", () => {
    const rows = ladderRows([1, 2, 3, 10, 11, 12, 13, 14].map((p) => entry(p)));
    expect(rows.map((r) => (r.kind === "gap" ? "…" : r.entry.place))).toEqual([1, 2, 3, "…", 10, 11, 12, 13, 14]);
  });

  it("uses places, not shared ranks, so ties do not look like gaps", () => {
    const rows = ladderRows([entry(1, 1), entry(2, 1), entry(3, 3)]);
    expect(rows.every((r) => r.kind === "entry")).toBe(true);
  });
});

describe("age", () => {
  it("shows whole years and the difference in years", () => {
    expect(ageYears(25.9)).toBe("25");
    expect(ageDelta(1.44)).toBe("+1.4 yrs");
    expect(ageDelta(-2)).toBe("−2.0 yrs");
    expect(ageDelta(0.04)).toBe("avg");
  });
});

describe("rowMode", () => {
  it("maps the ability rows to the tab's modes, only where the player has that projection", () => {
    const both = { has_forecast: true, has_pa: true };
    expect(rowMode("ca", both)).toBe("now");
    expect(rowMode("forecast", both)).toBe("forecast");
    expect(rowMode("pa", both)).toBe("pa");
    expect(rowMode("pa", { has_forecast: true, has_pa: false })).toBeNull();
    expect(rowMode("forecast", { has_forecast: false, has_pa: true })).toBeNull();
    expect(rowMode("age", both)).toBeNull();
  });
});

describe("fullRankingAsk", () => {
  const base = {
    role_name: "Poacher",
    role_position: "ST",
    is_my_squad: false,
    competition_name: "Premier League",
    leagues: [],
    cohort_positions: ["ST"],
    is_female: false,
  };

  it("lists the same peers by the role's score, best first", () => {
    expect(fullRankingAsk(base, "now")).toEqual({
      filters: [
        { field: "division", op: "eq", value: "Premier League" },
        { field: "team_type", op: "eq", value: 0 },
        { field: "female", op: "eq", value: false },
        { field: "best_position", op: "eq", value: "ST" },
      ],
      columns: ["role.ST.Poacher"],
      sort: { field: "role.ST.Poacher", desc: true },
    });
  });

  it("uses the score the tab shows, a position group, or the user's squad", () => {
    expect(fullRankingAsk(base, "forecast")?.sort.field).toBe("role_forecast.ST.Poacher");
    expect(fullRankingAsk(base, "pa")?.columns).toEqual(["role_pa.ST.Poacher"]);
    const group = fullRankingAsk({ ...base, cohort_positions: ["ML", "MR", "AML", "AMR"] }, "now");
    expect(group?.filters[3]).toEqual({ field: "best_position", op: "in", value: ["ML", "MR", "AML", "AMR"] });
    const squad = fullRankingAsk(
      {
        ...base,
        is_my_squad: true,
        leagues: [
          { competition_uid: 0, club_uid: 676, name: "Liverpool", is_player_league: false, is_my_club_league: false, is_my_squad: true },
        ],
      },
      "now",
    );
    expect(squad?.filters[0]).toEqual({ field: "club_uid", op: "eq", value: 676 });
  });

  it("is null without a role", () => {
    expect(fullRankingAsk({ ...base, role_name: null }, "now")).toBeNull();
  });
});
