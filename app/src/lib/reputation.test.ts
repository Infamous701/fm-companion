import { describe, expect, it } from "vitest";
import { REPUTATION_MAX, reputationBand, reputationFill } from "./reputation";

describe("reputation bands", () => {
  it("splits the 0-10,000 scale into fifths", () => {
    expect([0, 1999, 2000, 3999, 4000, 5999, 6000, 7999, 8000, 10000].map(reputationBand)).toEqual([
      "v1", "v1", "v2", "v2", "v3", "v3", "v4", "v4", "v5", "v5",
    ]);
  });
});

describe("reputation bar", () => {
  it("is empty at 0 and full at the maximum", () => {
    expect(reputationFill(0)).toBe(0);
    expect(reputationFill(REPUTATION_MAX)).toBe(1);
  });

  it("uses a square-root scale: a quarter of the maximum is half a bar", () => {
    expect(reputationFill(2500)).toBeCloseTo(0.5, 10);
    expect(reputationFill(100)).toBeCloseTo(0.1, 10);
  });

  it("stays between 0 and 1 for anything out of range", () => {
    expect(reputationFill(-50)).toBe(0);
    expect(reputationFill(25000)).toBe(1);
  });
});
