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
