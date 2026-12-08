import { useEffect, useLayoutEffect, useRef, useState } from "react";

export type RefreshPhase = "a" | "b" | undefined;

const useIsomorphicLayoutEffect = typeof window !== "undefined" ? useLayoutEffect : useEffect;

/**
 * Alternates between `"a"` and `"b"` so CSS restarts a refresh animation cleanly on every toggle
 * without unmounting children, resetting scroll position, or forcing synchronous layout reflow.
 */
export function nextRefreshPhase(current: RefreshPhase): "a" | "b" {
  return current === "a" ? "b" : "a";
}

/** Element-wise `Object.is` comparison for refresh dependency arrays. */
export function depsChanged(prev: readonly unknown[], next: readonly unknown[]): boolean {
  if (prev.length !== next.length) return true;
  for (let i = 0; i < prev.length; i++) {
    if (!Object.is(prev[i], next[i])) return true;
  }
  return false;
}

/**
 * Returns an alternating `"a" | "b"` attribute value (for `data-refresh`, `data-refresh-fade`, or
 * `data-card-refresh`) whenever any value in `deps` changes after initial mount.
 *
 * Pass `active = false` while an async request is in flight (or before the first result arrives)
 * so the refresh animation runs only when fresh data settles, not while stale rows are dimmed.
 */
export function useRefreshPulse(deps: readonly unknown[], active = true): RefreshPhase {
  const [phase, setPhase] = useState<RefreshPhase>(undefined);
  const initialized = useRef(false);
  const prevDeps = useRef<readonly unknown[]>(deps);

  useIsomorphicLayoutEffect(() => {
    if (!active) return;
    if (!initialized.current) {
      initialized.current = true;
      prevDeps.current = deps;
      return;
    }
    if (depsChanged(prevDeps.current, deps)) {
      prevDeps.current = deps;
      setPhase((cur) => nextRefreshPhase(cur));
    }
  });

  return phase;
}
