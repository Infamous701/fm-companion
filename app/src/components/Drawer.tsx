import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "../i18n";
import { loadJson, saveJson, subscribeJson } from "../lib/persist";
import { DRAWER_CLOSE_MS, useCloseTransition } from "../lib/useAnimatedUnmount";
import { isTopModalLayer, useFocusTrap } from "../lib/useFocusTrap";
import { CloseIcon } from "./Icons";
import { CompareTrayBar } from "./CompareTrayBar";

/** The room in the drawer's top bar after the close button: what is inside the drawer can put its own controls there (a portal into it). */
export const DrawerSlot = createContext<HTMLElement | null>(null);

/** Lets nested drill-down views (e.g. a club or nation opened inside a person drawer) temporarily suppress ↑/↓ person stepping. */
export const DrawerStepLock = createContext<((locked: boolean) => void) | null>(null);

/** Whether the enclosing Drawer is currently expanded to Full-Page Profile mode. */
export const DrawerFull = createContext<boolean>(false);

const isBool = (v: unknown): v is boolean => typeof v === "boolean";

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
export function Drawer({ title, onClose, onPrev, onNext, wide = false, expandable = !wide, closeLabel = "Close the profile", children }: {
  title: string;
  onClose: () => void;
  onPrev?: () => void;
  onNext?: () => void;
  /** A wider panel (a comparison of several people). */
  wide?: boolean;
  /** Whether the user can expand this drawer into a full-page profile view (remembered). */
  expandable?: boolean;
  closeLabel?: string;
  children: ReactNode;
}) {
  const { t } = useTranslation(["screens", "common"]);
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  const [stepLocked, setStepLocked] = useState(false);
  const [fullPref, setFullPref] = useState<boolean>(() => loadJson("profile.fullView", false, isBool));
  useEffect(() => subscribeJson("profile.fullView", isBool, setFullPref), []);
  const isFull = expandable && fullPref;
  const toggleFull = () => {
    const next = !fullPref;
    setFullPref(next);
    saveJson("profile.fullView", next);
  };
  const panelRef = useRef<HTMLElement>(null);
  const bodyRef = useRef<HTMLDivElement>(null);
  const backStack = useRef<(() => void)[]>([]);

  const layerId = useFocusTrap(panelRef, "drawer");
  const { closing, requestClose } = useCloseTransition(onClose, DRAWER_CLOSE_MS);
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
    bodyRef.current?.scrollTo({ top: 0 });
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
        else requestClose();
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
  }, [layerId, requestClose, effectivePrev, effectiveNext]);

  const drawerCls = [isFull ? "drawer full" : wide ? "drawer wide" : "drawer", closing ? "closing" : ""].filter(Boolean).join(" ");

  return createPortal(
    <>
      <div className={closing ? "drawer-backdrop closing" : "drawer-backdrop"} onClick={requestClose} />
      <aside
        ref={panelRef}
        className={drawerCls}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        tabIndex={-1}
      >
        <div className="drawer-bar">
          {!isFull && (
            <button className="btn quiet icon drawer-close" onClick={requestClose} aria-label={closeLabel} title="Esc to close">
              <CloseIcon />
            </button>
          )}
          {(effectivePrev || effectiveNext) && (
            isFull ? (
              <span className="drawer-step-btns">
                <button type="button" className="btn quiet" disabled={!effectivePrev} onClick={effectivePrev} title="Previous (↑)">
                  ‹ {t("screens:profile.prevBtn")}
                </button>
                <button type="button" className="btn quiet" disabled={!effectiveNext} onClick={effectiveNext} title="Next (↓)">
                  {t("screens:profile.nextBtn")} ›
                </button>
              </span>
            ) : (
              <span className="muted small">
                <span className="kbd">↑</span> <span className="kbd">↓</span> {t("screens:profile.prevNextHint")}
              </span>
            )
          )}
          <span className="drawer-slot" ref={setSlot} />
          <span className="spacer" />
          {/* a side drawer leaves the screen's own tray in view; the popup covers most of it, so it shows one */}
          {!wide && isFull && <CompareTrayBar />}
          <span className="spacer" />
          {expandable && (
            <button
              type="button"
              className="btn quiet drawer-expand-btn"
              onClick={toggleFull}
              aria-pressed={isFull}
              title={isFull ? t("screens:profile.drawerView") : t("screens:profile.fullProfile")}
            >
              {isFull ? `⤡ ${t("screens:profile.drawerView")}` : `⤢ ${t("screens:profile.fullProfile")}`}
            </button>
          )}
          {isFull && (
            <button className="btn quiet icon drawer-close" onClick={requestClose} aria-label={closeLabel} title="Esc to close">
              <CloseIcon />
            </button>
          )}
        </div>
        <div ref={bodyRef} className={isFull ? "drawer-body full" : "drawer-body"}>
          <div className={isFull ? "drawer-inner" : undefined}>
            <DrawerFull.Provider value={isFull}>
              <DrawerNav.Provider value={navValue}>
                <DrawerStepLock.Provider value={setStepLocked}>
                  <DrawerSlot.Provider value={slot}>{children}</DrawerSlot.Provider>
                </DrawerStepLock.Provider>
              </DrawerNav.Provider>
            </DrawerFull.Provider>
          </div>
        </div>
      </aside>
    </>,
    document.body,
  );
}
