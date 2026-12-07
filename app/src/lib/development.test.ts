import { describe, expect, it } from "vitest";
import type { SquadMoverRow } from "../bindings";
import {
  filterByScope,
  formatAttrName,
  shortAttrName,
  sortMovers,
  splitMovers,
  summarizeDevelopment,
} from "./development";

function mover(over: Partial<SquadMoverRow> & { uid: number; name: string }): SquadMoverRow {
  return {
    age: 21,
    position: "MC",
    team_type: 0,
    on_loan: false,
    loan_club: null,
    ca: 140,
    pa: 170,
    forecast_ca: 158,
    value: 20_000_000,
    ca_delta: 0,
    pa_delta: 0,
    value_delta: 0,
    attr_net: 0,
    top_attr_changes: [],
    ...over,
  };
}

describe("development helpers", () => {
  const sample: SquadMoverRow[] = [
    mover({ uid: 1, name: "Riser A", ca: 150, ca_delta: 6, attr_net: 5, team_type: 0 }),
    mover({ uid: 2, name: "Youth B", ca: 115, ca_delta: 4, attr_net: 3, team_type: 2 }),
    mover({ uid: 3, name: "Loanee C", ca: 128, ca_delta: 8, attr_net: 4, on_loan: true, loan_club: "Leeds" }),
    mover({ uid: 4, name: "Veteran D", ca: 145, ca_delta: -5, attr_net: -4, age: 33, team_type: 0 }),
    mover({ uid: 5, name: "Steady E", ca: 160, ca_delta: 0, attr_net: 0, team_type: 0 }),
  ];

  it("filters by team scope", () => {
    expect(filterByScope(sample, "all")).toHaveLength(5);
    expect(filterByScope(sample, "first_team").map((p) => p.uid)).toEqual([1, 4, 5]);
    expect(filterByScope(sample, "youth").map((p) => p.uid)).toEqual([2]);
    expect(filterByScope(sample, "loan").map((p) => p.uid)).toEqual([3]);
  });

  it("splits all risers and fallers in impact order (and supports an optional limit)", () => {
    const all = splitMovers(sample);
    expect(all.risers.map((p) => p.uid)).toEqual([3, 1, 2]);
    expect(all.fallers.map((p) => p.uid)).toEqual([4]);

    const limited = splitMovers(sample, 2);
    expect(limited.risers.map((p) => p.uid)).toEqual([3, 1]);
  });

  it("summarizes counts, biggest gain/drop, and value delta", () => {
    const s = summarizeDevelopment([
      ...sample.slice(0, 3),
      mover({ uid: 4, name: "Veteran D", ca: 145, ca_delta: -5, attr_net: -4, value_delta: -900_000, age: 33, team_type: 0 }),
      mover({ uid: 5, name: "Steady E", ca: 160, ca_delta: 0, attr_net: 0, value_delta: 14_000_000, team_type: 0 }),
    ]);
    expect(s.total).toBe(5);
    expect(s.risers).toBe(3);
    expect(s.fallers).toBe(1);
    expect(s.unchanged).toBe(1);
    expect(s.biggestGain?.uid).toBe(3);
    expect(s.biggestDrop?.uid).toBe(4);
    expect(s.biggestValueGain?.uid).toBe(5);
    expect(s.biggestValueDrop?.uid).toBe(4);
    expect(s.totalValueDelta).toBe(13_100_000);
    expect(s.totalAttrNet).toBe(8);
  });

  it("sorts by numeric keys with nulls last", () => {
    const withNull = [
      mover({ uid: 1, name: "A", value_delta: null }),
      mover({ uid: 2, name: "B", value_delta: 500_000 }),
      mover({ uid: 3, name: "C", value_delta: -200_000 }),
    ];
    expect(sortMovers(withNull, "value_delta", true).map((p) => p.uid)).toEqual([2, 3, 1]);
    expect(sortMovers(withNull, "value_delta", false).map((p) => p.uid)).toEqual([3, 2, 1]);
  });

  it("formats attribute names and short labels", () => {
    expect(formatAttrName("off_the_ball")).toBe("Off The Ball");
    expect(shortAttrName("off_the_ball")).toBe("OtB");
    expect(shortAttrName("finishing")).toBe("Fin");
  });
});
