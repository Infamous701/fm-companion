// Tracks in-flight backend calls for the slim global progress bar under the top bar.
// Uses a short show delay so instant (<150ms) queries never flicker, and a minimum visible time
// so once shown the bar finishes smoothly instead of flashing for one frame.

import { useEffect, useState } from "react";

export const SHOW_DELAY_MS = 150;
export const MIN_VISIBLE_MS = 250;

type Listener = (visible: boolean) => void;

export interface LoadingTracker {
  begin: () => void;
  end: () => void;
  isVisible: () => boolean;
  subscribe: (fn: Listener) => () => void;
}

export function createLoadingTracker(
  showDelayMs = SHOW_DELAY_MS,
  minVisibleMs = MIN_VISIBLE_MS,
): LoadingTracker {
  let inflight = 0;
  let visible = false;
  let shownAt = 0;
  let showTimer: ReturnType<typeof setTimeout> | null = null;
  let hideTimer: ReturnType<typeof setTimeout> | null = null;
  const listeners = new Set<Listener>();

  const notify = () => {
    for (const fn of listeners) fn(visible);
  };

  const setVisible = (next: boolean) => {
    if (visible === next) return;
    visible = next;
    if (next) shownAt = Date.now();
    notify();
  };

  const begin = () => {
    inflight += 1;
    if (hideTimer !== null) {
      clearTimeout(hideTimer);
      hideTimer = null;
    }
    if (!visible && showTimer === null) {
      showTimer = setTimeout(() => {
        showTimer = null;
        if (inflight > 0) setVisible(true);
      }, showDelayMs);
    }
  };

  const end = () => {
    inflight = Math.max(0, inflight - 1);
    if (inflight > 0) return;
    if (showTimer !== null) {
      clearTimeout(showTimer);
      showTimer = null;
    }
    if (!visible) return;
    const elapsed = Date.now() - shownAt;
    const remaining = minVisibleMs - elapsed;
    if (remaining <= 0) {
      setVisible(false);
    } else if (hideTimer === null) {
      hideTimer = setTimeout(() => {
        hideTimer = null;
        if (inflight === 0) setVisible(false);
      }, remaining);
    }
  };

  const subscribe = (fn: Listener) => {
    listeners.add(fn);
    fn(visible);
    return () => {
      listeners.delete(fn);
    };
  };

  return { begin, end, isVisible: () => visible, subscribe };
}

const globalTracker = createLoadingTracker();

export const beginLoad = () => globalTracker.begin();
export const endLoad = () => globalTracker.end();

export function useGlobalLoading(): boolean {
  const [loading, setLoading] = useState(() => globalTracker.isVisible());
  useEffect(() => globalTracker.subscribe(setLoading), []);
  return loading;
}
