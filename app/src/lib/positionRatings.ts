// A player's position ratings (1-20) laid out on the pitch, for the profile's heat-map. Pure; unit-tested.

import { POSITION_SPOTS } from "./pitch";
import { ratingBand, type Band } from "./ratings";

/** Below this a position is faded: the player is not really able to play there (the list shows 10 and up). */
export const FADE_BELOW = 10;

export interface RatingSpot {
  position: string;
  /** Where it sits on the 100 x 110 pitch, as a percentage (see `POSITION_SPOTS`). */
  x: number;
  y: number;
  /** The rating, or null if the game stores none for this position. */
  rating: number | null;
  /** The colour band of the rating (v1 weakest to v5 strongest); null without a rating. */
  band: Band | null;
  faded: boolean;
  best: boolean;
}

/**
 * One spot per position of the pitch, in pitch order, with the player's rating there. `ratings` maps a position
 * ("ST") to its rating; `best` is the player's best position, if known.
 */
export function ratingSpots(ratings: ReadonlyMap<string, number>, best: string | null): RatingSpot[] {
  return Object.entries(POSITION_SPOTS).map(([position, { x, y }]) => {
    const rating = ratings.get(position) ?? null;
    return {
      position,
      x,
      y,
      rating,
      band: rating == null ? null : ratingBand(rating),
      faded: rating == null || rating < FADE_BELOW,
      best: best === position,
    };
  });
}
