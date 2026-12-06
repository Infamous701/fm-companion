import { describe, expect, it } from "vitest";
import { DRAWER_CLOSE_MS, effectiveExitDuration, MODAL_CLOSE_MS } from "./useAnimatedUnmount";

describe("useAnimatedUnmount helpers", () => {
  it("returns the configured duration when motion is allowed", () => {
    expect(effectiveExitDuration(MODAL_CLOSE_MS, false)).toBe(MODAL_CLOSE_MS);
    expect(effectiveExitDuration(DRAWER_CLOSE_MS, false)).toBe(DRAWER_CLOSE_MS);
  });

  it("returns 0 when reduced motion is active or duration is non-positive", () => {
    expect(effectiveExitDuration(MODAL_CLOSE_MS, true)).toBe(0);
    expect(effectiveExitDuration(DRAWER_CLOSE_MS, true)).toBe(0);
    expect(effectiveExitDuration(0, false)).toBe(0);
    expect(effectiveExitDuration(-50, false)).toBe(0);
  });
});
