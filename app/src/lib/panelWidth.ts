// How wide the filter panel is: a starting width that grows with the window, and limits for dragging.
// Pure, so the numbers are unit-tested.

export const MIN_PANEL = 300;
export const MAX_PANEL = 560;
/** Below this window width the panel opens over the results instead of beside them. */
export const OVERLAY_BELOW = 1100;

/** The width to start with: a fifth of the window, between 340 and 460 px (about 340 at 1280, 384 at 1920, 460 at 2560). */
export function defaultPanelWidth(viewport: number): number {
  return Math.min(460, Math.max(340, Math.round(viewport * 0.2)));
}

/** A dragged width kept within the limits, and never more than 60% of the window (the results need room). */
export function clampPanelWidth(width: number, viewport: number): number {
  const max = Math.max(MIN_PANEL, Math.min(MAX_PANEL, Math.floor(viewport * 0.6)));
  return Math.round(Math.min(max, Math.max(MIN_PANEL, width)));
}

/** The width to show: the remembered one, else the default for this window; both within the limits. */
export function panelWidth(remembered: number | null, viewport: number): number {
  return clampPanelWidth(remembered ?? defaultPanelWidth(viewport), viewport);
}

/** A stored width, or null for "use the default". */
export function isWidthOrNull(v: unknown): v is number | null {
  return v === null || (typeof v === "number" && Number.isFinite(v) && v > 0);
}
