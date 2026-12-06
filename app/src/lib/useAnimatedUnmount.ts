import { useCallback, useEffect, useRef, useState } from "react";

export const MODAL_CLOSE_MS = 120;
export const DRAWER_CLOSE_MS = 150;

/** Returns true when the user or OS requests reduced motion. */
export function prefersReducedMotion(): boolean {
  if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

/**
 * Computes the effective exit delay in ms: 0 when reduced motion is active or duration is non-positive.
 * Exported as a pure function for unit testing.
 */
export function effectiveExitDuration(durationMs: number, reduced: boolean): number {
  return reduced || durationMs <= 0 ? 0 : durationMs;
}

/**
 * Coordinates a brief CSS exit transition before calling `onClose` on a conditionally-mounted overlay
 * (Drawer, Modal). Under `prefers-reduced-motion: reduce`, closes immediately with zero delay.
 */
export function useCloseTransition(onClose: () => void, durationMs: number): {
  closing: boolean;
  requestClose: () => void;
} {
  const [closing, setClosing] = useState(false);
  const closingRef = useRef(false);
  const timerRef = useRef<number | undefined>(undefined);
  const onCloseRef = useRef(onClose);
  onCloseRef.current = onClose;

  useEffect(() => {
    return () => {
      if (timerRef.current !== undefined) window.clearTimeout(timerRef.current);
    };
  }, []);

  const requestClose = useCallback(() => {
    if (closingRef.current) return;
    const ms = effectiveExitDuration(durationMs, prefersReducedMotion());
    if (ms === 0) {
      onCloseRef.current();
      return;
    }
    closingRef.current = true;
    setClosing(true);
    timerRef.current = window.setTimeout(() => {
      timerRef.current = undefined;
      onCloseRef.current();
    }, ms);
  }, [durationMs]);

  return { closing, requestClose };
}

/**
 * Keeps an element mounted for `durationMs` after `open` flips to false so CSS exit animations can play.
 */
export function useAnimatedUnmount(open: boolean, durationMs: number): {
  mounted: boolean;
  closing: boolean;
} {
  const [mounted, setMounted] = useState(open);
  const [closing, setClosing] = useState(false);

  useEffect(() => {
    if (open) {
      setMounted(true);
      setClosing(false);
      return;
    }
    if (!mounted) return;
    const ms = effectiveExitDuration(durationMs, prefersReducedMotion());
    if (ms === 0) {
      setMounted(false);
      setClosing(false);
      return;
    }
    setClosing(true);
    const id = window.setTimeout(() => {
      setMounted(false);
      setClosing(false);
    }, ms);
    return () => window.clearTimeout(id);
  }, [open, mounted, durationMs]);

  return { mounted, closing };
}
