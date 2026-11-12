import { useEffect, useState } from "react";

/**
 * True once `active` has stayed true for `delayMs` without a break, and false the moment it stops. For a loading
 * bar that should not flash on a load that is over in a blink.
 */
export function useDelayedFlag(active: boolean, delayMs: number): boolean {
  const [elapsed, setElapsed] = useState(false);
  useEffect(() => {
    if (!active) {
      setElapsed(false);
      return;
    }
    const timer = window.setTimeout(() => setElapsed(true), delayMs);
    return () => window.clearTimeout(timer);
  }, [active, delayMs]);
  return active && elapsed;
}
