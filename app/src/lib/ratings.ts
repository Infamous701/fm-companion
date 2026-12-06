// How abilities and positions are coloured. Pure, so the thresholds are unit-tested.

/** Position groups, to colour the badge the way a pitch is read: keeper, defence, midfield, attack. */
export function positionGroup(pos: string): "gk" | "def" | "mid" | "att" {
  if (pos === "GK") return "gk";
  if (/^(D[LCR]$|WB|SW)/.test(pos)) return "def";
  if (pos === "DM" || /^M[LCR]$/.test(pos)) return "mid";
  return "att";
}

/** A colour band, v1 weakest to v5 strongest; each theme gives every band a colour (`--v1` to `--v5`). */
export type Band = "v1" | "v2" | "v3" | "v4" | "v5";

/** Ability bands on the game's 1-200 scale (CA, PA): under 50, 50-99, 100-139, 140-169, 170 and over. */
export function abilityBand(n: number): Band {
  return n < 50 ? "v1" : n < 100 ? "v2" : n < 140 ? "v3" : n < 170 ? "v4" : "v5";
}

/**
 * Bands on the game's 1-20 scale, the way FM colours a profile: attributes, position ratings and personality values,
 * everywhere they are shown (the profile, and the table's columns). 18+ best, 15-17, 11-14, 6-10, 5 and under weakest.
 */
export function ratingBand(n: number): Band {
  // (20, the game's highest, is also marked with a pill: see isTopRating)
  if (n >= 18) return "v5";
  if (n >= 15) return "v4";
  if (n >= 11) return "v3";
  if (n >= 6) return "v2";
  return "v1";
}

/** 20, the highest a 1-20 rating can be: shown with a tinted pill as well as its colour, so it stands out. */
export const isTopRating = (n: number): boolean => n >= 20;

/** An average match rating with two decimals ("7.05"), or a dash without a rated appearance. */
export function matchRating(r: number | null): string {
  return r == null ? "–" : r.toFixed(2);
}

/** Bands for an average match rating: 7.50+ best, 7.00-7.49, 6.70-6.99, 6.40-6.69, under 6.40 weakest. */
export function matchRatingBand(r: number): Band {
  return r >= 7.5 ? "v5" : r >= 7 ? "v4" : r >= 6.7 ? "v3" : r >= 6.4 ? "v2" : "v1";
}

/** The Players list's average match rating fields (two decimals, banded by matchRatingBand). */
export const isMatchRatingField = (key: string): boolean => key === "season_rating" || key === "last_rating";
