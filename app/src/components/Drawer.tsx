import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { isTopModalLayer, useFocusTrap } from "../lib/useFocusTrap";
import { CloseIcon } from "./Icons";

/** The room in the drawer's top bar after the close button: what is inside the drawer can put its own controls there (a portal into it). */
export const DrawerSlot = createContext<HTMLElement | null>(null);

/** Lets nested drill-down views (e.g. a club or nation opened inside a person drawer) temporarily suppress ↑/↓ person stepping. */
export const DrawerStepLock = createContext<((locked: boolean) => void) | null>(null);

interface DrawerNavValue {
  /** Registers an Escape back-step handler for a nested drill-down view; returns its cleanup function. */
  pushBack: (onBack: () => void) => () => void;
  /** Scrolls the drawer back to the top (e.g. when drilling into a nested person/club/nation). */
  scrollTop: () => void;
}

export const DrawerNav = createContext<DrawerNavValue | null>(null);

/** Registers an in-place drill-down back handler on the enclosing Drawer and scrolls it to top while `active`. */
export function useDrawerBack(active: boolean, onBack: () => void): void {
  const nav = useContext(DrawerNav);
  const backRef = useRef(onBack);
  backRef.current = onBack;
  useEffect(() => {
    if (!active || !nav) return;
    nav.scrollTop();
    return nav.pushBack(() => backRef.current());
  }, [active, nav]);
}

/**
 * A panel that slides in from the right over the page, so the list behind it keeps its place.
 * Escape steps back through nested drill-down views first, then closes it; `onPrev` / `onNext` are bound to the arrow keys.
 * Traps Tab focus while open and restores focus to the triggering element on close.
 */
export function Drawer({ title, onClose, onPrev, onNext, wide = false, closeLabel = "Close the profile", children }: {
  title: string;
  onClose: () => void;
  onPrev?: () => void;
  onNext?: () => void;
  /** A wider panel (a comparison of several people). */
  wide?: boolean;
  closeLabel?: string;
  children: ReactNode;
}) {
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  const [stepLocked, setStepLocked] = useState(false);
  const panelRef = useRef<HTMLElement>(null);
  const backStack = useRef<(() => void)[]>([]);

  const layerId = useFocusTrap(panelRef, "drawer");
  const effectivePrev = stepLocked ? undefined : onPrev;
  const effectiveNext = stepLocked ? undefined : onNext;

  const pushBack = useCallback((fn: () => void) => {
    backStack.current.push(fn);
    return () => {
      const i = backStack.current.lastIndexOf(fn);
      if (i >= 0) backStack.current.splice(i, 1);
    };
  }, []);
  const scrollTop = useCallback(() => {
    panelRef.current?.scrollTo({ top: 0 });
  }, []);
  const navValue = useMemo(() => ({ pushBack, scrollTop }), [pushBack, scrollTop]);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (!isTopModalLayer(layerId)) return;
      const t = e.target as HTMLElement | null;
      const typing = t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
      if (e.key === "Escape" && !e.defaultPrevented) {
        e.preventDefault();
        const back = backStack.current[backStack.current.length - 1];
        if (back) back();
        else onClose();
      } else if (!typing && !e.defaultPrevented && e.key === "ArrowUp" && effectivePrev) {
        e.preventDefault();
        effectivePrev();
      } else if (!typing && !e.defaultPrevented && e.key === "ArrowDown" && effectiveNext) {
        e.preventDefault();
        effectiveNext();
      }
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [layerId, onClose, effectivePrev, effectiveNext]);

  return (
    <>
      <div className="drawer-backdrop" onClick={onClose} />
      <aside
        ref={panelRef}
        className={wide ? "drawer wide" : "drawer"}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        tabIndex={-1}
      >
        <div className="drawer-bar">
          <button className="btn quiet icon drawer-close" onClick={onClose} aria-label={closeLabel} title="Esc to close">
            <CloseIcon />
          </button>
          {(effectivePrev || effectiveNext) && (
            <span className="muted small">
              <span className="kbd">↑</span> <span className="kbd">↓</span> previous / next
            </span>
          )}
          <span className="drawer-slot" ref={setSlot} />
          <span className="spacer" />
        </div>
        <DrawerNav.Provider value={navValue}>
          <DrawerStepLock.Provider value={setStepLocked}>
            <DrawerSlot.Provider value={slot}>{children}</DrawerSlot.Provider>
          </DrawerStepLock.Provider>
        </DrawerNav.Provider>
      </aside>
    </>
  );
}
