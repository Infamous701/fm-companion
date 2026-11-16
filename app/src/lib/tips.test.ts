import { describe, expect, it } from "vitest";
import { pickTip, TIPS } from "./tips";

describe("start screen tips", () => {
  it("has a few distinct tips, each a single sentence", () => {
    expect(TIPS.length).toBeGreaterThan(5);
    expect(new Set(TIPS).size).toBe(TIPS.length);
    for (const t of TIPS) expect(t.endsWith(".")).toBe(true);
  });

  it("picks by the random number, and stays inside the list at the edges", () => {
    expect(pickTip(0)).toBe(TIPS[0]);
    expect(pickTip(0.999999)).toBe(TIPS[TIPS.length - 1]);
    expect(pickTip(1)).toBe(TIPS[TIPS.length - 1]);
    expect(pickTip(-1)).toBe(TIPS[0]);
  });
});
