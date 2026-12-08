import { describe, expect, it } from "vitest";
import { depsChanged, nextRefreshPhase } from "./useRefreshPulse";

describe("useRefreshPulse helpers", () => {
  it("alternates refresh phases starting from undefined", () => {
    expect(nextRefreshPhase(undefined)).toBe("a");
    expect(nextRefreshPhase("a")).toBe("b");
    expect(nextRefreshPhase("b")).toBe("a");
  });

  it("detects dependency changes using Object.is", () => {
    const obj = { id: 1 };
    expect(depsChanged([1, "now", obj, NaN], [1, "now", obj, NaN])).toBe(false);
    expect(depsChanged([1, "now", obj], [1, "pa", obj])).toBe(true);
    expect(depsChanged([obj], [{ id: 1 }])).toBe(true);
    expect(depsChanged([1], [1, 2])).toBe(true);
  });
});
