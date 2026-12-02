import { describe, expect, it } from "vitest";
import { computeRadar, radarPoint, radarPolygon } from "./radar";

describe("radar", () => {
  it("computes all 8 outfield axes accurately", () => {
    const attrs = new Map<string, number>([
      ["marking", 6],
      ["tackling", 8],
      ["positioning", 10],
      ["acceleration", 18],
      ["pace", 16],
      ["dribbling", 19],
      ["first_touch", 19],
      ["technique", 19],
    ]);
    const axes = computeRadar(attrs, false);
    expect(axes).toHaveLength(8);
    expect(axes.find((a) => a.key === "defending")?.value).toBe(8);
    expect(axes.find((a) => a.key === "speed")?.value).toBe(17);
    expect(axes.find((a) => a.key === "technical")?.value).toBe(19);
  });

  it("uses goalkeeper axes for GKs", () => {
    const attrs = new Map<string, number>([
      ["reflexes", 17],
      ["one_on_ones", 15],
      ["handling", 16],
    ]);
    const axes = computeRadar(attrs, true);
    expect(axes).toHaveLength(8);
    expect(axes[0].key).toBe("shot_stopping");
    expect(axes[0].value).toBe(16);
  });

  it("places index 0 at 12 o'clock and scales polygon vertices to 0–20", () => {
    expect(radarPoint(100, 100, 50, 0, 8)).toEqual({ x: 100, y: 50 });
    expect(radarPoint(100, 100, 50, 2, 8)).toEqual({ x: 150, y: 100 });
    const poly = radarPolygon([20, 10, 20, 10, 20, 10, 20, 10], 100, 100, 50);
    expect(poly.startsWith("100,50 ")).toBe(true);
  });
});
