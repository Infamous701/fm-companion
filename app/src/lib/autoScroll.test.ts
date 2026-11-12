import { describe, expect, it } from "vitest";
import { EDGE, MAX_STEP, scrollStep } from "./autoScroll";

describe("scroll step", () => {
  const left = 200;
  const right = 1000;
  it("is nothing in the middle", () => {
    expect(scrollStep(600, left, right)).toBe(0);
    expect(scrollStep(left + EDGE, left, right)).toBe(0);
    expect(scrollStep(right - EDGE, left, right)).toBe(0);
  });
  it("scrolls left near the left edge and right near the right edge", () => {
    expect(scrollStep(left + 10, left, right)).toBeLessThan(0);
    expect(scrollStep(right - 10, left, right)).toBeGreaterThan(0);
  });
  it("is faster the nearer the edge, and never beyond the maximum", () => {
    expect(scrollStep(right - 10, left, right)).toBeGreaterThan(scrollStep(right - 50, left, right));
    expect(scrollStep(right, left, right)).toBe(MAX_STEP);
    expect(scrollStep(right + 500, left, right)).toBe(MAX_STEP);
    expect(scrollStep(left - 500, left, right)).toBe(-MAX_STEP);
  });
  it("always moves at least a little once inside the edge zone", () => {
    expect(scrollStep(right - EDGE + 1, left, right)).toBeGreaterThanOrEqual(2);
  });
  it("is nothing when the area is too narrow to have two edges", () => {
    expect(scrollStep(150, 100, 200)).toBe(0);
  });
});
