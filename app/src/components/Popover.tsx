import { useEffect, useRef, type ReactNode } from "react";

// Active popover close callbacks so opening SearchBar (e.g. via Ctrl+K or click) closes any open Columns/Views popover.
const openPopovers = new Set<() => void>();

export function closeOpenPopovers(): void {
  for (const close of [...openPopovers]) close();
}

/**
 * A small panel under its anchor (put it inside an element with class `anchor`). It closes on Escape
 * or a click anywhere outside it; the trigger button must stop being "outside" by being inside the
 * same anchor, which `onClose` is told about through the anchor check.
 */
export function Popover({ onClose, align = "left", label, children }: {
  onClose: () => void;
  align?: "left" | "right";
  label: string;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    openPopovers.add(onClose);
    const away = (e: MouseEvent) => {
      const anchor = ref.current?.parentElement;
      if (anchor && !anchor.contains(e.target as Node)) onClose();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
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
