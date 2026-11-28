import { useEffect, type RefObject } from "react";

export const FOCUSABLE =
  'a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])';

/**
 * Computes where Tab / Shift+Tab should move focus inside a modal container.
 * Returns the element to focus (when wrapping or pulling focus back inside), or `null` to let the browser handle Tab.
 */
export function focusTrapTarget<T>(
  container: T,
  nodes: readonly T[],
  active: T | null,
  inside: boolean,
  shiftKey: boolean,
): T | null {
  if (nodes.length === 0) return container;
  const first = nodes[0];
  const last = nodes[nodes.length - 1];
  if (shiftKey) {
    return active === first || !inside ? last : null;
  }
  return active === last || !inside ? first : null;
}

/**
 * Moves focus into `ref` on mount, keeps Tab / Shift+Tab cycling within visible focusable descendants,
 * and restores focus to the previously focused element on unmount.
 */
export function useFocusTrap(ref: RefObject<HTMLElement | null>): void {
  useEffect(() => {
    const prev = document.activeElement as HTMLElement | null;
    ref.current?.focus();
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Tab" || !ref.current) return;
      const nodes = Array.from(ref.current.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(
        (el) => el.offsetParent !== null,
      );
      const active = document.activeElement as HTMLElement | null;
      const target = focusTrapTarget(ref.current, nodes, active, ref.current.contains(active), e.shiftKey);
      if (target) {
        e.preventDefault();
        target.focus();
      }
    };
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("keydown", onKeyDown);
      prev?.focus?.();
    };
  }, [ref]);
}
