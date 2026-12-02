import { describe, expect, it } from "vitest";
import type { HistoryPoint } from "../bindings";
import { buildChartGeometry, filterHistory, summarizeProgress } from "./progress";

const pt = (game_date: string, ca: number, pa = 180, value: number | null = 10_000_000, club: string | null = "Arsenal"): HistoryPoint => ({
  game_date,
  scanned_at: `${game_date} 12:00:00`,
  ca,
  pa,
  value,
  club,
});

describe("progress", () => {
  const sample: HistoryPoint[] = [
    pt("2026-07-01", 120, 180, 12_000_000, "Ajax"),
    pt("2027-01-15", 128, 180, 22_000_000, "Arsenal"),
    pt("2027-06-30", 134, 180, 30_000_000, "Arsenal"),
    pt("2027-11-01", 138, 180, 35_000_000, "Arsenal"),
  ];

  it("filters by 6m, 1y, and all while keeping one anchor point before the cutoff", () => {
    expect(filterHistory(sample, "all")).toHaveLength(4);
    expect(filterHistory(sample, "6m").map((p) => p.game_date)).toEqual(["2027-01-15", "2027-06-30", "2027-11-01"]);
    expect(filterHistory(sample, "1y").map((p) => p.game_date)).toEqual([
      "2026-07-01",
      "2027-01-15",
      "2027-06-30",
      "2027-11-01",
    ]);
  });

  it("summarizes CA delta, PA headroom, value delta, and club moves", () => {
    const s = summarizeProgress(sample)!;
    expect(s.caStart).toBe(120);
    expect(s.caEnd).toBe(138);
    expect(s.caDelta).toBe(18);
    expect(s.paHeadroom).toBe(42);
    expect(s.paPct).toBe(77);
    expect(s.valueDelta).toBe(23_000_000);
    expect(s.clubMoves).toBe(1);
    expect(s.scanCount).toBe(4);
  });

  it("builds valid SVG chart geometry for single and multi-point histories", () => {
    const g = buildChartGeometry(sample)!;
    expect(g.points).toHaveLength(4);
    expect(g.points[0].caDelta).toBeNull();
    expect(g.points[1].caDelta).toBe(8);
    expect(g.points[3].x).toBeGreaterThan(g.points[0].x);
    expect(g.points[3].y).toBeLessThan(g.points[0].y); // higher CA is higher up (smaller SVG y)
    expect(g.areaPath.startsWith("M ")).toBe(true);

    const single = buildChartGeometry([sample[0]])!;
    expect(single.points).toHaveLength(1);
    expect(single.areaPath).toBe("");
  });
});
