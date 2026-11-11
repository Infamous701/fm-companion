import { useEffect, useRef, type ReactNode } from "react";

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
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", key, true);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", key, true);
    };
  }, [onClose]);
  return (
    <div ref={ref} className={align === "right" ? "popover right" : "popover"} role="dialog" aria-label={label}>
      {children}
    </div>
  );
}
