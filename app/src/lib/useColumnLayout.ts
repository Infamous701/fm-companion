import { useCallback, useEffect, useState } from "react";
import { clampWidth, insertAfter, isOrder, isWidths, moveBefore, normalizeOrder, shiftColumn } from "./columns";
import { loadJson, saveJson } from "./persist";

/**
 * The players table's column order and widths, kept in local storage. `allKeys` is every column the table
 * has, in its default order; a saved order is made to fit it.
 */
export function useColumnLayout(allKeys: string[]) {
  const [order, setOrder] = useState<string[]>(() => normalizeOrder(loadJson("players.columnOrder", [], isOrder), allKeys));
  const [widths, setWidths] = useState<Record<string, number>>(() => loadJson("players.columnWidths", {}, isWidths));

  useEffect(() => saveJson("players.columnOrder", order), [order]);
  useEffect(() => saveJson("players.columnWidths", widths), [widths]);

  const setWidth = useCallback((key: string, width: number) => setWidths((w) => ({ ...w, [key]: clampWidth(width) })), []);
  const move = useCallback((key: string, beforeKey: string | null) => setOrder((o) => moveBefore(o, key, beforeKey)), []);
  const shift = useCallback((key: string, delta: -1 | 1) => setOrder((o) => shiftColumn(o, key, delta)), []);
  /** A column that was not in the order yet (a field added from the Columns menu) goes at the end. */
  const add = useCallback((key: string) => setOrder((o) => (o.includes(key) ? o : [...o, key])), []);
  /** The whole order replaced (a saved view was applied); widths are kept. */
  const replaceOrder = useCallback((next: string[]) => setOrder(next.slice()), []);
  /** A column put straight after another (added to the order, or moved there). */
  const addAfter = useCallback((key: string, afterKey: string) => setOrder((o) => insertAfter(o, key, afterKey)), []);
  /** Back to the default order (of `keys`, else of every column) and widths. Which columns are shown is the caller's. */
  const reset = useCallback(
    (keys?: string[]) => {
      setOrder((keys ?? allKeys).slice());
      setWidths({});
    },
    [allKeys],
  );

  return { order, widths, setWidth, move, shift, add, replaceOrder, addAfter, reset };
}
