// Scrolling a container sideways while something is dragged near its edge. Pure; unit-tested.

/** How close (px) to an edge the pointer must be before the container starts to scroll. */
export const EDGE = 64;
/** The fastest scroll, in px per animation frame. */
export const MAX_STEP = 22;

/**
 * How far to scroll this frame (px; negative is left) for a pointer at `x`, in a container whose scrolling
 * area runs from `left` to `right`. Nothing in the middle; faster the nearer the edge, fastest at or beyond it.
 * `left` is where the area that scrolls begins (after a pinned column, for instance), so a pointer over the
 * pinned column also scrolls left.
 */
export function scrollStep(x: number, left: number, right: number, edge = EDGE, max = MAX_STEP): number {
  if (right - left <= 2 * edge) return 0; // too small to tell the two edges apart
  const amount = (depth: number) => Math.max(2, Math.round(Math.min(depth / edge, 1) * max));
  if (x < left + edge) return -amount(left + edge - x);
  if (x > right - edge) return amount(x - (right - edge));
  return 0;
}
