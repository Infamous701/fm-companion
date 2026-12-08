import { describe, expect, it } from "vitest";
import type { AttributeChange, HistoryPoint } from "../bindings";
import { attributeDeltaMap, availableProgressRanges, buildChartGeometry, filterHistory, summarizeAttributeChanges, summarizeProgress } from "./progress";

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

  it("aggregates attribute changes across timeframes and cancels zero-net changes", () => {
    const changes: AttributeChange[] = [
      { attribute: "finishing", game_date: "2026-08-01", scanned_at: "2026-08-01 12:00:00", old_value: 14, new_value: 15 },
      { attribute: "pace", game_date: "2026-08-01", scanned_at: "2026-08-01 12:00:00", old_value: 16, new_value: 17 },
      { attribute: "finishing", game_date: "2027-01-15", scanned_at: "2027-01-15 12:00:00", old_value: 15, new_value: 16 },
      { attribute: "pace", game_date: "2027-01-15", scanned_at: "2027-01-15 12:00:00", old_value: 17, new_value: 16 },
    ];
    const all = summarizeAttributeChanges(changes, "all", "2027-02-01");
    expect(all).toEqual([{ attribute: "finishing", oldValue: 14, newValue: 16, delta: 2 }]);
    const m3 = summarizeAttributeChanges(changes, "3m", "2027-02-01");
    expect(m3).toEqual([
      { attribute: "finishing", oldValue: 15, newValue: 16, delta: 1 },
      { attribute: "pace", oldValue: 17, newValue: 16, delta: -1 },
    ]);
    const map = attributeDeltaMap(changes);
    expect(map.get("finishing")?.delta).toBe(2);
    expect(map.has("pace")).toBe(false);
  });

  it("enables only ranges covered by in-game dates and ignores null or sentinel game_date values", () => {
    expect(availableProgressRanges(sample)).toEqual(["3m", "6m", "1y", "all"]);
    const shortSpan: HistoryPoint[] = [
      pt("2030-07-03", 90),
      { game_date: null, scanned_at: "2026-12-01 12:00:00", ca: 91, pa: 180, value: 10_000_000, club: "Arsenal" },
      { game_date: "1900-01-01", scanned_at: "2026-12-02 12:00:00", ca: 91, pa: 180, value: 10_000_000, club: "Arsenal" },
      pt("2030-09-01", 92),
    ];
    expect(availableProgressRanges(shortSpan)).toEqual(["all"]);
    expect(filterHistory(shortSpan, "3m")).toHaveLength(4);
  });
});
