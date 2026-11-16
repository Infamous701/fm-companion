import { useRef, useState, type PointerEvent as ReactPointerEvent, type RefObject } from "react";
import { scrollStep } from "./autoScroll";
import { aimAt, changesOrder, dropBefore, PINNED, widthOf, type Hit, type Spot } from "./columns";
import { startPointerDrag } from "./pointerDrag";
import type { useColumnLayout } from "./useColumnLayout";

type Layout = ReturnType<typeof useColumnLayout>;

/** Where a dragged column would land: the column and side, and the spot (screen pixels) for the drop line. */
export type DropSpot = { key: string; side: "before" | "after"; x: number; top: number; height: number };

/**
 * Moving, resizing and fitting the columns of a list table (the players and staff tables). `keys` are the shown
 * columns in table order; `widths` the widths in use (defaults included).
 */
export function useColumnDrag(tableRef: RefObject<HTMLTableElement | null>, layout: Layout, widths: Record<string, number>, keys: string[]) {
  const [dragKey, setDragKey] = useState<string | null>(null);
  const [drop, setDrop] = useState<DropSpot | null>(null);
  const [resizing, setResizing] = useState<string | null>(null);
  // the click that ends a column move must not also sort
  const justMoved = useRef(false);

  /**
   * Moving a column: press a header and drag sideways (a click, with no drag, still sorts). The header itself
   * follows the pointer, and one glowing line shows where the column will land. It is worked out from where
   * each header sat when the drag began, since the dragged one then moves.
   */
  const startMove = (e: ReactPointerEvent<HTMLElement>, key: string) => {
    if (key === PINNED || resizing !== null) return;
    const header = e.currentTarget;
    let frame = { top: 0, height: 0 };
    let target: Hit | null = null;
    // the table scrolls sideways while the drag is near its edge: where the pointer is, how far it has moved,
    // and where the table's scrolling began (the header scrolls with the table, so it is moved back to the pointer)
    const scroller = tableRef.current?.closest<HTMLElement>(".table-scroll") ?? null;
    let pointerX = e.clientX;
    let pointerDx = 0;
    let scrollAtStart = 0;
    let frameId = 0;

    /** The headings' places on screen now; the dragged one is measured without the shift it is carrying. */
    const measure = (carried: number): Spot[] =>
      Array.from(tableRef.current?.querySelectorAll<HTMLElement>("thead th[data-col]") ?? []).map((h) => {
        const r = h.getBoundingClientRect();
        const shift = h === header ? carried : 0;
        return { key: h.dataset.col as string, start: r.left - shift, end: r.right - shift };
      });

    /** Follows the pointer and the scroll: the header under the pointer, and the line where it would land. */
    const update = () => {
      const carried = pointerDx + ((scroller?.scrollLeft ?? 0) - scrollAtStart);
      header.style.transform = `translateX(${carried}px)`;
      // the line only shows where a drop would really move the column: over its own place (or the edge it
      // already sits at) it shows nothing, so a line always means "it will land here"
      const hit = aimAt(measure(carried), pointerX, PINNED);
      target = hit && changesOrder(layout.order, key, hit) ? hit : null;
      const next = target && { key: target.key, side: target.side, x: target.edge, ...frame };
      setDrop((d) => (next && d?.key === next.key && d.side === next.side && d.x === next.x ? d : next));
    };

    /** Every frame of the drag: scroll when the pointer is near the table's edge (the scroll event does the rest). */
    const autoScroll = () => {
      if (scroller) {
        const box = scroller.getBoundingClientRect();
        // the Name column does not scroll away, so the part that scrolls begins after it
        const pinned = scroller.querySelector<HTMLElement>("thead th.pin")?.getBoundingClientRect().width ?? 0;
        const step = scrollStep(pointerX, box.left + pinned, box.right);
        if (step !== 0) scroller.scrollLeft += step;
      }
      frameId = requestAnimationFrame(autoScroll);
    };

    startPointerDrag(e, "x", {
      onStart: () => {
        // the line spans the visible part of the table
        const box = scroller?.getBoundingClientRect();
        frame = { top: box?.top ?? 0, height: box?.height ?? 0 };
        scrollAtStart = scroller?.scrollLeft ?? 0;
        setDragKey(key);
        scroller?.addEventListener("scroll", update);
        frameId = requestAnimationFrame(autoScroll);
      },
      onMove: (x, dx) => {
        pointerX = x;
        pointerDx = dx;
        update();
      },
      onEnd: (dropped) => {
        cancelAnimationFrame(frameId);
        scroller?.removeEventListener("scroll", update);
        header.style.transform = "";
        if (dropped && target) layout.move(key, dropBefore(layout.order, target.key, target.side));
        setDragKey(null);
        setDrop(null);
        // the click that ends the drag must not also sort
        justMoved.current = true;
        window.setTimeout(() => {
          justMoved.current = false;
        }, 0);
      },
    });
  };

  /** Dragging a column's right edge: its width follows the pointer. */
  const startResize = (e: ReactPointerEvent<HTMLElement>, key: string) => {
    e.preventDefault();
    e.stopPropagation();
    const handle = e.currentTarget;
    const startX = e.clientX;
    const startW = handle.closest("th")?.getBoundingClientRect().width ?? widthOf(widths, key);
    handle.setPointerCapture(e.pointerId);
    setResizing(key);
    const move = (ev: PointerEvent) => layout.setWidth(key, startW + (ev.clientX - startX));
    const up = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
      handle.removeEventListener("pointercancel", up);
      setResizing(null);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
    handle.addEventListener("pointercancel", up);
  };

  /**
   * Double click on the edge: as wide as the widest value in the column. Each cell's content is measured with a
   * range, which reports the real width of the text even where the cell clips it (a cell's own scroll width
   * leaves out content that an inner box clips, which made columns shrink), plus the cell's side padding.
   */
  const fitColumn = (key: string) => {
    const table = tableRef.current;
    const at = keys.indexOf(key);
    if (!table || at < 0) return;
    const range = document.createRange();
    let widest = 0;
    table.querySelectorAll<HTMLElement>(`tr > :nth-child(${at + 1})`).forEach((cell) => {
      // in the header, measure the label and sort mark, not the resize handle that sits over the edge
      const content = cell.matches("th") ? cell.querySelector<HTMLElement>(".th-button") ?? cell : cell;
      range.selectNodeContents(content);
      const style = getComputedStyle(cell);
      const padding = parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
      widest = Math.max(widest, range.getBoundingClientRect().width + padding);
    });
    if (widest > 0) layout.setWidth(key, Math.ceil(widest) + 2);
  };

  return { dragKey, drop, resizing, justMoved, startMove, startResize, fitColumn };
}

export type ColumnDrag = ReturnType<typeof useColumnDrag>;
