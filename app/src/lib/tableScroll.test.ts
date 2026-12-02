import { describe, expect, it } from "vitest";
import { horizontalWheelDelta, scrollEdges, scrollStepPx } from "./tableScroll";

describe("tableScroll", () => {
  it("reports neither edge when the table fits", () => {
    expect(scrollEdges(0, 1000, 1000)).toEqual({ canLeft: false, canRight: false });
    expect(scrollEdges(0, 1000, 1001)).toEqual({ canLeft: false, canRight: false });
  });

  it("reports left/right edges accurately across scroll positions", () => {
    expect(scrollEdges(0, 800, 1600)).toEqual({ canLeft: false, canRight: true });
    expect(scrollEdges(300, 800, 1600)).toEqual({ canLeft: true, canRight: true });
    expect(scrollEdges(799, 800, 1600)).toEqual({ canLeft: true, canRight: false });
  });

  it("computes a responsive click step respecting the pinned column", () => {
    expect(scrollStepPx(1000, 200)).toBe(440);
    expect(scrollStepPx(400, 200)).toBe(220);
  });

  it("intercepts vertical wheel only on Shift+Wheel or over the header when overflowing", () => {
    const base = { deltaX: 0, deltaY: 100, deltaMode: 0, shiftKey: false, inHeader: false, hasOverflow: true };
    expect(horizontalWheelDelta(base)).toBeNull();
    expect(horizontalWheelDelta({ ...base, shiftKey: true })).toBe(100);
    expect(horizontalWheelDelta({ ...base, inHeader: true })).toBe(100);
    expect(horizontalWheelDelta({ ...base, inHeader: true, deltaMode: 1 })).toBe(2800);
    expect(horizontalWheelDelta({ ...base, shiftKey: true, hasOverflow: false })).toBeNull();
    // Native trackpad horizontal swipe stays untouched
    expect(horizontalWheelDelta({ ...base, inHeader: true, deltaX: 120, deltaY: 10 })).toBeNull();
  });
});
