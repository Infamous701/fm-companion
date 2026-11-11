import { useEffect, useRef, type KeyboardEvent } from "react";
import { MAX_PANEL, MIN_PANEL } from "../lib/panelWidth";

/**
 * The handle on the panel's right edge. Drag it to change the width; the arrow keys nudge it (Shift for
 * bigger steps, Home and End for the limits); a double-click, or Escape, goes back to the width for this
 * screen. `onChange` is called while dragging, `onCommit` once when the user lets go (that is when the
 * width is remembered).
 *
 * While a drag is on, the pointer is followed on the whole window, so a fast drag cannot lose the handle
 * when the panel has not caught up with the pointer yet.
 */
export function PanelResizer({ width, onChange, onCommit, onReset }: {
  width: number;
  onChange: (width: number) => void;
  onCommit: (width: number) => void;
  onReset: () => void;
}) {
  const handle = useRef<HTMLDivElement>(null);
  const stop = useRef<(() => void) | null>(null);
  // a drag still on when the screen goes away must not leave its listeners behind
  useEffect(() => () => stop.current?.(), []);

  const start = (startEvent: React.PointerEvent<HTMLDivElement>) => {
    startEvent.preventDefault();
    // the panel starts at the left edge of the layout, so the pointer's x is the width
    const left = handle.current?.parentElement?.getBoundingClientRect().left ?? 0;
    let last = width;
    const move = (e: PointerEvent) => {
      last = e.clientX - left;
      onChange(last);
    };
    const end = () => {
      stop.current?.();
      onCommit(last);
    };
    stop.current = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      document.body.classList.remove("resizing");
      stop.current = null;
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
    document.body.classList.add("resizing");
  };

  const key = (e: KeyboardEvent<HTMLDivElement>) => {
    const set = (next: number) => {
      e.preventDefault();
      onChange(next);
      onCommit(next);
    };
    const step = e.shiftKey ? 48 : 16;
    if (e.key === "ArrowRight") set(width + step);
    else if (e.key === "ArrowLeft") set(width - step);
    else if (e.key === "Home") set(MIN_PANEL);
    else if (e.key === "End") set(MAX_PANEL);
    else if (e.key === "Escape") onReset();
  };

  return (
    <div
      ref={handle}
      className="panel-resizer"
      role="separator"
      aria-orientation="vertical"
      aria-label="Resize the filters"
      aria-valuemin={MIN_PANEL}
      aria-valuemax={MAX_PANEL}
      aria-valuenow={width}
      tabIndex={0}
      title="Drag to resize · double-click to reset"
      onPointerDown={start}
      onDoubleClick={onReset}
      onKeyDown={key}
    />
  );
}
