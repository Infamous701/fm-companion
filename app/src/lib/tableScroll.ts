// Pure math for horizontal table scrolling: overflow detection, step size, and wheel delta normalization.

export interface ScrollEdges {
  canLeft: boolean;
  canRight: boolean;
}

const EDGE_EPSILON = 2;

/** Whether the table can scroll further left or right. */
export function scrollEdges(scrollLeft: number, clientWidth: number, scrollWidth: number): ScrollEdges {
  const max = Math.max(0, scrollWidth - clientWidth);
  if (max <= EDGE_EPSILON) return { canLeft: false, canRight: false };
  return {
    canLeft: scrollLeft > EDGE_EPSILON,
    canRight: scrollLeft < max - EDGE_EPSILON,
  };
}

/** Distance in pixels for one click of the left/right scroll button (~55% of visible non-pinned area, min 220px). */
/** Half the height of the scroll buttons, so a centred button never pokes above the table. */
const HSCROLL_HALF = 22;

/**
 * Where the left/right scroll buttons are centred, in px from the top of the table box, given the height of the rows
 * shown (the table, or the box when the table is taller): their middle, not the whole box's, so with a few rows the
 * buttons sit beside them and not in the empty space below; 0 (not measured yet) is the box's middle.
 */
export function hscrollCentre(shownHeight: number): number | string {
  return shownHeight > 0 ? Math.max(HSCROLL_HALF, shownHeight / 2) : "50%";
}

export function scrollStepPx(clientWidth: number, pinnedWidth: number): number {
  const visible = Math.max(0, clientWidth - pinnedWidth);
  return Math.max(220, Math.round(visible * 0.55));
}

/**
 * Pixel delta for a wheel event that should scroll horizontally, or `null` when the browser's default
 * vertical or native trackpad horizontal scroll should handle it.
 */
export function horizontalWheelDelta(ev: {
  deltaX: number;
  deltaY: number;
  deltaMode: number;
  shiftKey: boolean;
  inHeader: boolean;
  hasOverflow: boolean;
}): number | null {
  if (!ev.hasOverflow) return null;
  if (!ev.shiftKey && !ev.inHeader) return null;
  if (Math.abs(ev.deltaY) === 0 || Math.abs(ev.deltaY) < Math.abs(ev.deltaX)) return null;
  const scale = ev.deltaMode === 1 ? 28 : ev.deltaMode === 2 ? 320 : 1;
  return ev.deltaY * scale;
}
