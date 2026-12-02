import { useEffect, useRef, type RefObject } from "react";

export const FOCUSABLE =
  'a[href], button:not(:disabled), input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])';

export type ModalLayerKind = "drawer" | "modal";

interface ModalLayerEntry {
  id: symbol;
  kind: ModalLayerKind;
}

// LIFO stack of currently open modal layers (Drawers, SettingsDialog, StartScreen).
// Only the topmost layer traps Tab, handles Escape, or owns overlay keystrokes.
const modalStack: ModalLayerEntry[] = [];

export function pushModalLayer(id: symbol, kind: ModalLayerKind = "drawer"): void {
  modalStack.push({ id, kind });
}

export function popModalLayer(id: symbol): void {
  const i = modalStack.findIndex((entry) => entry.id === id);
  if (i >= 0) modalStack.splice(i, 1);
}

export function isTopModalLayer(id: symbol): boolean {
  return modalStack.length > 0 && modalStack[modalStack.length - 1].id === id;
}

/** True while any modal layer (Drawer, SettingsDialog, StartScreen) is open. */
export function hasOpenModalLayer(): boolean {
  return modalStack.length > 0;
}

/** True while a full-screen / blocking modal (SettingsDialog, StartScreen) is open. */
export function hasBlockingModal(): boolean {
  return modalStack.some((entry) => entry.kind === "modal");
}

/**
 * Registers a modal layer in the LIFO stack while `active` is true, returning its stable layer id.
 */
export function useModalLayer(kind: ModalLayerKind = "drawer", active = true): symbol {
  const idRef = useRef<symbol | null>(null);
  if (idRef.current === null) idRef.current = Symbol(kind);
  const id = idRef.current;

  useEffect(() => {
    if (!active) return;
    pushModalLayer(id, kind);
    return () => popModalLayer(id);
  }, [id, kind, active]);

  return id;
}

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
 * Moves focus into `ref` on mount, keeps Tab / Shift+Tab cycling within visible focusable descendants
 * (only when this layer is the topmost open modal/drawer), and restores focus to the previously focused
 * element on unmount. Returns the registered modal layer id.
 */
export function useFocusTrap(ref: RefObject<HTMLElement | null>, kind: ModalLayerKind = "drawer", active = true): symbol {
  const layerId = useModalLayer(kind, active);

  useEffect(() => {
    if (!active) return;
    const prev = document.activeElement as HTMLElement | null;
    ref.current?.focus();
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Tab" || e.defaultPrevented || !ref.current || !isTopModalLayer(layerId)) return;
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
  }, [ref, layerId, active]);

  return layerId;
}
