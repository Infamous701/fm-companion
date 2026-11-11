import { useEffect, type ReactNode } from "react";
import { CloseIcon } from "./Icons";

/**
 * A panel that slides in from the right over the page, so the list behind it keeps its place.
 * Escape or a click on the dimmed area closes it; `onPrev` / `onNext` are bound to the arrow keys.
 */
export function Drawer({ title, onClose, onPrev, onNext, children }: {
  title: string;
  onClose: () => void;
  onPrev?: () => void;
  onNext?: () => void;
  children: ReactNode;
}) {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      const typing = t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT");
      if (e.key === "Escape") onClose();
      else if (!typing && e.key === "ArrowUp" && onPrev) {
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
      <aside className="drawer" role="dialog" aria-label={title}>
        <div className="drawer-bar">
          <button className="btn quiet icon" onClick={onClose} aria-label="Close the profile">
            <CloseIcon />
          </button>
          <span className="muted small">
            <span className="kbd">Esc</span> close · <span className="kbd">↑</span> <span className="kbd">↓</span> previous / next
          </span>
          <span className="spacer" />
        </div>
        {children}
      </aside>
    </>
  );
}
