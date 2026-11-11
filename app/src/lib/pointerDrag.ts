// Dragging with pointer events, for moving columns (headers and menu rows). The browser's own drag and drop is
// not used: the app's window does not pass those events through.

import type { PointerEvent as ReactPointerEvent } from "react";

/** How far (px) the pointer must move before a press counts as a drag, so a plain click is left alone. */
export const DRAG_THRESHOLD = 5;

export interface DragHandlers {
  /** The pointer has moved past the threshold: the drag begins. */
  onStart: () => void;
  /** Every move after that: the pointer's position along the axis, and how far it is from where the press began. */
  onMove: (pos: number, delta: number) => void;
  /** The drag is over; `dropped` is false when it was cancelled instead of released. */
  onEnd: (dropped: boolean) => void;
}

/**
 * Follows a press on the event's element as a drag along one axis. Nothing happens until the pointer has moved
 * past the threshold; then the element captures the pointer (so a click does not follow the drop) and the
 * handlers are called until the pointer is released.
 */
export function startPointerDrag(e: ReactPointerEvent<HTMLElement>, axis: "x" | "y", handlers: DragHandlers): void {
  if (e.button !== 0) return;
  const element = e.currentTarget;
  const pointerId = e.pointerId;
  const along = (ev: { clientX: number; clientY: number }) => (axis === "x" ? ev.clientX : ev.clientY);
  const origin = along(e);
  let active = false;

  const move = (ev: PointerEvent) => {
    const pos = along(ev);
    if (!active) {
      if (Math.abs(pos - origin) < DRAG_THRESHOLD) return;
      active = true;
      element.setPointerCapture(pointerId);
      handlers.onStart();
    }
    handlers.onMove(pos, pos - origin);
  };
  const finish = (ev: PointerEvent) => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", finish);
    window.removeEventListener("pointercancel", finish);
    if (!active) return;
    if (element.hasPointerCapture(pointerId)) element.releasePointerCapture(pointerId);
    handlers.onEnd(ev.type === "pointerup");
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", finish);
  window.addEventListener("pointercancel", finish);
}
