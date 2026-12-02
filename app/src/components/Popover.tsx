import { useEffect, useLayoutEffect, useRef, type ReactNode } from "react";

// Active popover close callbacks so opening SearchBar (e.g. via Ctrl+K or click) closes any open Columns/Views popover.
const openPopovers = new Set<() => void>();

export function closeOpenPopovers(): void {
  for (const close of [...openPopovers]) close();
}

/**
 * A small panel under its anchor (put it inside an element with class `anchor`). It stays inside the viewport,
 * closes on Escape (restoring focus to its trigger) or a click anywhere outside it.
 */
export function Popover({ onClose, align = "left", label, children }: {
  onClose: () => void;
  align?: "left" | "right";
  label: string;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);

  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    el.style.transform = "";
    const r = el.getBoundingClientRect();
    let dx = 0;
    if (r.left < 8) dx = 8 - r.left;
    else if (r.right > window.innerWidth - 8) dx = window.innerWidth - 8 - r.right;
    if (dx !== 0) el.style.transform = `translateX(${dx}px)`;
    const avail = Math.max(180, window.innerHeight - r.top - 12);
    el.style.maxHeight = `${avail}px`;
  });

  useEffect(() => {
    openPopovers.add(onClose);
    const away = (e: MouseEvent) => {
      const anchor = ref.current?.parentElement;
      if (anchor && !anchor.contains(e.target as Node)) onClose();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        const trigger = ref.current?.parentElement?.querySelector<HTMLElement>("button, [tabindex]");
        onClose();
        trigger?.focus({ preventScroll: true });
      }
    };
    document.addEventListener("mousedown", away, true);
    document.addEventListener("keydown", key, true);
    return () => {
      openPopovers.delete(onClose);
      document.removeEventListener("mousedown", away, true);
      document.removeEventListener("keydown", key, true);
    };
  }, [onClose]);
  return (
    <div ref={ref} className={align === "right" ? "popover right" : "popover"} role="dialog" aria-label={label}>
      {children}
    </div>
  );
}
