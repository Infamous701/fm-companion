import { createContext, useEffect, useRef, useState, type ReactNode } from "react";
import { CloseIcon } from "./Icons";

/** The room in the drawer's top bar after the close button: what is inside the drawer can put its own controls there (a portal into it). */
export const DrawerSlot = createContext<HTMLElement | null>(null);

const FOCUSABLE =
  'a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])';

/**
 * A panel that slides in from the right over the page, so the list behind it keeps its place.
 * Escape or a click on the dimmed area closes it; `onPrev` / `onNext` are bound to the arrow keys.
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
  const panelRef = useRef<HTMLElement>(null);

  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    panelRef.current?.focus();
    return () => {
      prev?.focus?.();
    };
  }, []);

  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      const typing = t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT");
      if (e.key === "Escape" && !e.defaultPrevented) {
        onClose();
      } else if (e.key === "Tab" && panelRef.current) {
        const nodes = Array.from(panelRef.current.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(
          (el) => el.offsetParent !== null,
        );
        if (nodes.length === 0) {
          e.preventDefault();
          panelRef.current.focus();
          return;
        }
        const first = nodes[0];
        const last = nodes[nodes.length - 1];
        if (e.shiftKey) {
          if (document.activeElement === first || !panelRef.current.contains(document.activeElement)) {
            e.preventDefault();
            last.focus();
          }
        } else if (document.activeElement === last || !panelRef.current.contains(document.activeElement)) {
          e.preventDefault();
          first.focus();
        }
      } else if (!typing && e.key === "ArrowUp" && onPrev) {
        e.preventDefault();
        onPrev();
      } else if (!typing && e.key === "ArrowDown" && onNext) {
        e.preventDefault();
        onNext();
      }
    };
    document.addEventListener("keydown", key);
    return () => document.removeEventListener("keydown", key);
  }, [onClose, onPrev, onNext]);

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
          {(onPrev || onNext) && (
            <span className="muted small">
              <span className="kbd">↑</span> <span className="kbd">↓</span> previous / next
            </span>
          )}
          <span className="drawer-slot" ref={setSlot} />
          <span className="spacer" />
        </div>
        <DrawerSlot.Provider value={slot}>{children}</DrawerSlot.Provider>
      </aside>
    </>
  );
}
