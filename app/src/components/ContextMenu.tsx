import { useEffect, useLayoutEffect, useRef, type ReactNode } from "react";

let openContextMenus = 0;
export function hasOpenContextMenu(): boolean {
  return openContextMenus > 0;
}

/**
 * A small panel at the pointer (a right-click menu). It stays inside the window, supports Arrow/Home/End keyboard
 * navigation, restores focus on close, and closes on Escape, a press outside it, scrolling, resizing or window blur.
 */
export function ContextMenu({
  x,
  y,
  label,
  role = "menu",
  onEscape,
  onClose,
  children,
}: {
  x: number;
  y: number;
  label: string;
  role?: "menu" | "dialog";
  /** Return true if Escape was handled internally (e.g. closing an inline input or sub-picker). */
  onEscape?: () => boolean;
  onClose: () => void;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const onEscapeRef = useRef(onEscape);
  onEscapeRef.current = onEscape;

  // after every render (the contents may have changed size): keep the whole panel in view
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const { width, height } = el.getBoundingClientRect();
    el.style.left = `${Math.max(8, Math.min(x, window.innerWidth - width - 8))}px`;
    el.style.top = `${Math.max(8, Math.min(y, window.innerHeight - height - 8))}px`;
  });

  useEffect(() => {
    openContextMenus += 1;
    const prevFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const away = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) onClose();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        if (onEscapeRef.current?.()) return;
        onClose();
        return;
      }
      if (role !== "menu") return;
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA")) return;
      if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(e.key)) return;
      const items = Array.from(
        ref.current?.querySelectorAll<HTMLElement>('[role="menuitem"]:not(:disabled), [role="menuitemcheckbox"]:not(:disabled)') ?? [],
      );
      if (items.length === 0) return;
      e.preventDefault();
      const idx = items.indexOf(document.activeElement as HTMLElement);
      const next =
        e.key === "Home"
          ? 0
          : e.key === "End"
            ? items.length - 1
            : e.key === "ArrowDown"
              ? (idx + 1) % items.length
              : (idx <= 0 ? items.length - 1 : idx - 1);
      items[next]?.focus();
    };
    // the page scrolling moves what the menu was opened on, so it closes; the menu's own list scrolling does not
    const scrolled = (e: Event) => {
      if (e.target instanceof Node && ref.current?.contains(e.target)) return;
      onClose();
    };
    document.addEventListener("mousedown", away, true);
    document.addEventListener("keydown", key, true);
    window.addEventListener("scroll", scrolled, true);
    window.addEventListener("resize", onClose);
    window.addEventListener("blur", onClose);
    return () => {
      openContextMenus = Math.max(0, openContextMenus - 1);
      document.removeEventListener("mousedown", away, true);
      document.removeEventListener("keydown", key, true);
      window.removeEventListener("scroll", scrolled, true);
      window.removeEventListener("resize", onClose);
      window.removeEventListener("blur", onClose);
      const active = document.activeElement;
      if (prevFocus?.isConnected && (!active || active === document.body || ref.current?.contains(active))) {
        prevFocus.focus({ preventScroll: true });
      }
    };
  }, [onClose, role]);

  return (
    <div ref={ref} className="ctx-menu" role={role} aria-label={label} style={{ left: x, top: y }}>
      {children}
    </div>
  );
}
