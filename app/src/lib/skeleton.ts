// The grey placeholder rows shown in the players table before its first page arrives. Pure; unit-tested.

/** How many placeholder rows: matches a full 50-row page so the table is completely filled on any screen. */
export const SKELETON_ROWS = 50;

/** A loading bar waits this long (ms) before it shows, so a quick load does not flash. */
export const LOADING_BAR_DELAY = 150;

/**
 * How wide (percent of its cell) the placeholder bar in row `row`, column `col` is: 40 to 90, the same every time
 * (so the rows do not shuffle on each render) but not the same from one cell to the next, so it reads as text.
 */
export function skeletonWidth(row: number, col: number): number {
  return 40 + ((row * 37 + col * 53 + 11) % 51);
}
