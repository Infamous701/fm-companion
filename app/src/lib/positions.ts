// The positions a player is strong in, for the table's Pos column: every position rated 18 or more (FM's natural
// and near-natural positions), not only the single best one. Pure; unit-tested.

import type { Value } from "../bindings";
import { POSITIONS_BOTTOM_UP } from "./pitch";

/** The lowest position rating the Pos column shows. */
export const HIGH_POSITION = 18;

/** The field keys of the position ratings the column needs (no sweeper: every FM27 player is rated 1 there). */
export const POSITION_KEYS: string[] = POSITIONS_BOTTOM_UP.map((p) => `pos.${p}`);

export interface RatedPosition {
  position: string;
  rating: number;
}

/**
 * The positions rated `min` or more, from a row's extra values (`pos.ST` -> 20): the highest rating first, then in
 * pitch order (goalkeeper, defence, midfield, attack). Empty when none is that high, or the ratings are not there.
 */
export function highPositions(extra: Readonly<Record<string, Value | undefined>>, min = HIGH_POSITION): RatedPosition[] {
  const out: RatedPosition[] = [];
  POSITIONS_BOTTOM_UP.forEach((position) => {
    const v = extra[`pos.${position}`];
    if (typeof v === "number" && v >= min) out.push({ position, rating: v });
  });
  // a stable sort keeps the pitch order among equal ratings
  return out.sort((a, b) => b.rating - a.rating);
}

/** The tooltip for a row's positions: "DC 20 · DM 18". */
export const positionsTitle = (list: readonly RatedPosition[]): string => list.map((p) => `${p.position} ${p.rating}`).join(" · ");
