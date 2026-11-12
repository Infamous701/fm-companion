// Reputation (home, current, world) is on a 0-10,000 scale: the game's highest stored value is 10,000 and nothing is above it.
// Most people are far below the top (of 217,617 players in a full scan, 76,338 have a world reputation of 2,000 or more and
// only 255 have 8,000 or more), so the bars use a square-root scale to keep the low end readable. Pure; unit-tested.

import type { Band } from "./ratings";

export const REPUTATION_MAX = 10000;

/** The colour band of a reputation: fifths of the scale, under 2,000 weakest, 8,000 and over strongest. */
export function reputationBand(n: number): Band {
  return n >= 8000 ? "v5" : n >= 6000 ? "v4" : n >= 4000 ? "v3" : n >= 2000 ? "v2" : "v1";
}

/** How much of a bar to fill, 0 to 1: the square root of the share of the maximum, so 2,500 is half a bar. */
export function reputationFill(n: number): number {
  return Math.sqrt(Math.min(1, Math.max(0, n / REPUTATION_MAX)));
}
