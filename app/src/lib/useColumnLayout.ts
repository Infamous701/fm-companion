import { useCallback, useEffect, useState } from "react";
import { clampWidth, isOrder, isWidths, moveBefore, normalizeOrder, shiftColumn } from "./columns";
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
  /** Back to the default order and widths (which columns are shown is a separate choice and is kept). */
  const reset = useCallback(() => {
    setOrder(allKeys.slice());
    setWidths({});
  }, [allKeys]);

  return { order, widths, setWidth, move, shift, reset };
}
