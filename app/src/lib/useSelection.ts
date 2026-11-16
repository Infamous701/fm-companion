import { useCallback, useEffect, useRef, useState } from "react";
import { toggled, withAll, withoutAll } from "./selection";

/** How long the sentence about what a bulk action did stays on screen. */
const NOTICE_MS = 5000;

/**
 * The ticked rows of a table, and the notice that says what the last bulk action did. The selection starts again
 * whenever `resetKey` changes (another list was picked).
 */
export function useSelection(resetKey: string) {
  const [selected, setSelected] = useState<ReadonlySet<number>>(new Set());
  const [notice, setNoticeState] = useState<string | null>(null);
  const timer = useRef<number | null>(null);

  useEffect(() => setSelected(new Set()), [resetKey]);
  useEffect(() => () => void (timer.current !== null && window.clearTimeout(timer.current)), []);

  const toggle = useCallback((uid: number) => setSelected((s) => toggled(s, uid)), []);
  const addAll = useCallback((uids: readonly number[]) => setSelected((s) => withAll(s, uids)), []);
  const removeAll = useCallback((uids: readonly number[]) => setSelected((s) => withoutAll(s, uids)), []);
  const clear = useCallback(() => setSelected(new Set()), []);
  const notify = useCallback((text: string) => {
    setNoticeState(text);
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setNoticeState(null), NOTICE_MS);
  }, []);
  const dismiss = useCallback(() => setNoticeState(null), []);

  return { selected, toggle, addAll, removeAll, clear, notice, notify, dismiss };
}
