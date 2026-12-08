import { useCallback, useEffect, useRef, useState, type PointerEvent, type ReactNode } from "react";
import { horizontalWheelDelta, hscrollCentre, scrollEdges, scrollStepPx } from "../lib/tableScroll";

const HOLD_DELAY_MS = 220;
const HOLD_PX_PER_FRAME = 14;

/**
 * Scrollable table viewport with:
 * - Floating left/right edge buttons (click to jump, press-and-hold to glide) + subtle overflow fades
 * - Mouse wheel over the sticky column header row (`<thead>`) scrolls horizontally
 * - Shift + Mouse Wheel anywhere over the table scrolls horizontally
 */
export function TableScroll({
  stale,
  busy,
  children,
}: {
  stale?: boolean;
  busy?: boolean;
  children: ReactNode;
}) {
  const scrollerRef = useRef<HTMLDivElement>(null);
  const [edges, setEdges] = useState({ canLeft: false, canRight: false });
  const [pinnedW, setPinnedW] = useState(0);
  // the height of the rows shown (the table, or the box when the table is taller): the buttons and fades keep to it
  const [shownH, setShownH] = useState(0);

  const holdTimer = useRef<number | null>(null);
  const holdRaf = useRef<number | null>(null);
  const didHold = useRef(false);

  const measure = useCallback(() => {
    const el = scrollerRef.current;
    if (!el) return;
    const next = scrollEdges(el.scrollLeft, el.clientWidth, el.scrollWidth);
    setEdges((prev) => (prev.canLeft === next.canLeft && prev.canRight === next.canRight ? prev : next));
    const pin = el.querySelector<HTMLElement>("th.pin");
    const w = pin ? Math.round(pin.getBoundingClientRect().width) : 0;
    setPinnedW((prev) => (prev === w ? prev : w));
    const tbl = el.querySelector<HTMLElement>("table");
    const h = Math.round(tbl ? Math.min(tbl.offsetHeight, el.clientHeight) : el.clientHeight);
    setShownH((prev) => (prev === h ? prev : h));
  }, []);

  useEffect(() => {
    const el = scrollerRef.current;
    if (!el) return;
    measure();
    const onScroll = () => measure();
    el.addEventListener("scroll", onScroll, { passive: true });

    const ro = new ResizeObserver(() => measure());
    ro.observe(el);
    const tbl = el.querySelector("table");
    if (tbl) ro.observe(tbl);

    const mo = new MutationObserver(() => {
      const nextTbl = el.querySelector("table");
      if (nextTbl) ro.observe(nextTbl);
      measure();
    });
    mo.observe(el, { childList: true, subtree: true, attributes: true, attributeFilter: ["style"] });

    return () => {
      el.removeEventListener("scroll", onScroll);
      ro.disconnect();
      mo.disconnect();
    };
  }, [measure]);

  // Non-passive wheel listener for Shift+Wheel anywhere or plain Wheel over <thead>
  useEffect(() => {
    const el = scrollerRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      const inHeader = !!(e.target as Element | null)?.closest("thead");
      const delta = horizontalWheelDelta({
        deltaX: e.deltaX,
        deltaY: e.deltaY,
        deltaMode: e.deltaMode,
        shiftKey: e.shiftKey,
        inHeader,
        hasOverflow: el.scrollWidth > el.clientWidth + 2,
      });
      if (delta === null) return;
      e.preventDefault();
      el.scrollLeft += delta;
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  const stopHold = useCallback(() => {
    if (holdTimer.current !== null) {
      window.clearTimeout(holdTimer.current);
      holdTimer.current = null;
    }
    if (holdRaf.current !== null) {
      window.cancelAnimationFrame(holdRaf.current);
      holdRaf.current = null;
    }
  }, []);

  useEffect(() => stopHold, [stopHold]);

  const startHold = (e: PointerEvent<HTMLButtonElement>, dir: -1 | 1) => {
    if (e.button !== 0) return;
    stopHold();
    didHold.current = false;
    holdTimer.current = window.setTimeout(() => {
      didHold.current = true;
      const tick = () => {
        const el = scrollerRef.current;
        if (!el) return;
        el.scrollLeft += dir * HOLD_PX_PER_FRAME;
        holdRaf.current = window.requestAnimationFrame(tick);
      };
      holdRaf.current = window.requestAnimationFrame(tick);
    }, HOLD_DELAY_MS);
  };

  const step = (dir: -1 | 1) => {
    if (didHold.current) {
      didHold.current = false;
      return;
    }
    const el = scrollerRef.current;
    if (!el) return;
    el.scrollBy({ left: dir * scrollStepPx(el.clientWidth, pinnedW), behavior: "smooth" });
  };

  return (
    <div className="table-scroll-wrap">
      <div
        ref={scrollerRef}
        className={stale ? "table-scroll stale" : "table-scroll"}
        aria-busy={busy}
      >
        {children}
      </div>
      {edges.canLeft && (
        <>
          <div className="table-fade table-fade-left" style={{ left: pinnedW, height: shownH || undefined }} aria-hidden="true" />
          <button
            type="button"
            className="table-hscroll table-hscroll-left"
            style={{ left: pinnedW + 8, top: hscrollCentre(shownH) }}
            aria-label="Scroll columns left"
            title="Scroll columns left (click, hold, Shift+Wheel, or wheel on header)"
            onClick={() => step(-1)}
            onPointerDown={(e) => startHold(e, -1)}
            onPointerUp={stopHold}
            onPointerLeave={stopHold}
            onPointerCancel={stopHold}
          >
            ‹
          </button>
        </>
      )}
      {edges.canRight && (
        <>
          <div className="table-fade table-fade-right" style={{ height: shownH || undefined }} aria-hidden="true" />
          <button
            type="button"
            className="table-hscroll table-hscroll-right"
            style={{ top: hscrollCentre(shownH) }}
            aria-label="Scroll columns right"
            title="Scroll columns right (click, hold, Shift+Wheel, or wheel on header)"
            onClick={() => step(1)}
            onPointerDown={(e) => startHold(e, 1)}
            onPointerUp={stopHold}
            onPointerLeave={stopHold}
            onPointerCancel={stopHold}
          >
            ›
          </button>
        </>
      )}
    </div>
  );
}
