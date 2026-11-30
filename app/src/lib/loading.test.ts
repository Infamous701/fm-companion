import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createLoadingTracker, MIN_VISIBLE_MS, SHOW_DELAY_MS } from "./loading";

describe("createLoadingTracker", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("does not flicker for fast requests under the show delay", () => {
    const tracker = createLoadingTracker();
    const states: boolean[] = [];
    tracker.subscribe((v) => states.push(v));

    tracker.begin();
    vi.advanceTimersByTime(SHOW_DELAY_MS - 10);
    tracker.end();
    vi.advanceTimersByTime(500);

    expect(states).toEqual([false]);
    expect(tracker.isVisible()).toBe(false);
  });

  it("shows after the delay and stays visible for at least MIN_VISIBLE_MS", () => {
    const tracker = createLoadingTracker();
    const states: boolean[] = [];
    tracker.subscribe((v) => states.push(v));

    tracker.begin();
    vi.advanceTimersByTime(SHOW_DELAY_MS);
    expect(tracker.isVisible()).toBe(true);

    // Finish 50ms after appearing: should stay visible for the remaining MIN_VISIBLE_MS.
    vi.advanceTimersByTime(50);
    tracker.end();
    expect(tracker.isVisible()).toBe(true);

    vi.advanceTimersByTime(MIN_VISIBLE_MS - 50);
    expect(tracker.isVisible()).toBe(false);
    expect(states).toEqual([false, true, false]);
  });

  it("stays visible while overlapping requests are still in flight", () => {
    const tracker = createLoadingTracker();
    tracker.begin();
    tracker.begin();
    vi.advanceTimersByTime(SHOW_DELAY_MS + MIN_VISIBLE_MS);
    expect(tracker.isVisible()).toBe(true);

    tracker.end();
    vi.advanceTimersByTime(MIN_VISIBLE_MS);
    expect(tracker.isVisible()).toBe(true);

    tracker.end();
    expect(tracker.isVisible()).toBe(false);
  });
});
