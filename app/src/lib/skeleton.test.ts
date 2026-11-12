import { describe, expect, it } from "vitest";
import { SKELETON_ROWS, skeletonWidth } from "./skeleton";

describe("placeholder widths", () => {
  const all = Array.from({ length: SKELETON_ROWS }, (_, r) => Array.from({ length: 40 }, (_, c) => skeletonWidth(r, c))).flat();
  it("stay between 40 and 90 percent, however many rows and columns", () => {
    expect(Math.min(...all)).toBeGreaterThanOrEqual(40);
    expect(Math.max(...all)).toBeLessThanOrEqual(90);
  });
  it("are the same every time", () => {
    expect(skeletonWidth(3, 5)).toBe(skeletonWidth(3, 5));
  });
  it("differ from cell to cell, so they do not form a block", () => {
    expect(new Set(all).size).toBeGreaterThan(10);
    expect(skeletonWidth(0, 0)).not.toBe(skeletonWidth(0, 1));
    expect(skeletonWidth(0, 0)).not.toBe(skeletonWidth(1, 0));
  });
});
