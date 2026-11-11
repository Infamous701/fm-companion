// The players table's column layout: the order of the columns, how wide each is, and what moving or
// resizing one does. Pure; unit-tested. (The Name column is pinned: always first, never moved.)

/** The column that stays first and in view. */
export const PINNED = "name";

export const MIN_WIDTH = 56;
export const MAX_WIDTH = 600;
/** For a column nothing is known about. */
export const FALLBACK_WIDTH = 120;

/** Widths (px) before the user changes anything: enough for the usual content. */
export const DEFAULT_WIDTHS: Record<string, number> = {
  name: 210,
  age: 64,
  nation: 92,
  club: 190,
  division: 230,
  best_position: 76,
  ca: 120,
  pa: 120,
  value: 120,
  wage: 130,
  expires: 120,
};

export const clampWidth = (w: number): number => Math.round(Math.min(MAX_WIDTH, Math.max(MIN_WIDTH, w)));

/** A column's width: the one the user set, else the default. */
export const widthOf = (widths: Record<string, number>, key: string): number => widths[key] ?? DEFAULT_WIDTHS[key] ?? FALLBACK_WIDTH;

/** All the columns' widths added up (what the table needs to show them without squeezing). */
export const totalWidth = (keys: string[], widths: Record<string, number>): number => keys.reduce((sum, k) => sum + widthOf(widths, k), 0);

export const isOrder = (v: unknown): v is string[] => Array.isArray(v) && v.every((k) => typeof k === "string");

export const isWidths = (v: unknown): v is Record<string, number> =>
  typeof v === "object" && v !== null && !Array.isArray(v) && Object.values(v).every((n) => typeof n === "number" && Number.isFinite(n));

/**
 * A saved order made safe for the columns that exist now: unknown or repeated keys are dropped, columns the
 * saved order did not know (added since) go at the end, and the pinned column is first.
 */
export function normalizeOrder(saved: string[] | null | undefined, all: string[]): string[] {
  const known = new Set(all);
  const out: string[] = [];
  for (const k of saved ?? []) if (known.has(k) && !out.includes(k)) out.push(k);
  for (const k of all) if (!out.includes(k)) out.push(k);
  return [PINNED, ...out.filter((k) => k !== PINNED)].filter((k) => known.has(k));
}

/**
 * `key` moved to just before `beforeKey` (or to the end when that is null). The pinned column does not
 * move, and nothing goes in front of it.
 */
export function moveBefore(order: string[], key: string, beforeKey: string | null): string[] {
  if (key === PINNED || key === beforeKey || !order.includes(key)) return order;
  const rest = order.filter((k) => k !== key);
  let at = beforeKey === null ? rest.length : rest.indexOf(beforeKey);
  if (at < 0) return order;
  at = Math.max(at, rest.indexOf(PINNED) + 1);
  const next = [...rest.slice(0, at), key, ...rest.slice(at)];
  return next.every((k, i) => k === order[i]) ? order : next;
}

/** `key` moved one place left (-1) or right (+1) in the full order; the pinned column stays first. */
export function shiftColumn(order: string[], key: string, delta: -1 | 1): string[] {
  const i = order.indexOf(key);
  const to = i + delta;
  if (key === PINNED || i < 0 || to < 1 || to >= order.length) return order;
  const next = [...order];
  [next[i], next[to]] = [next[to], next[i]];
  return next;
}

/**
 * Where a header dropped on `target` lands, given which half of it the pointer was over: before the target
 * (left half) or after it (right half), as the key the dragged column goes in front of (null: the end).
 */
export function dropBefore(order: string[], target: string, side: "before" | "after"): string | null {
  if (side === "before") return target;
  return order[order.indexOf(target) + 1] ?? null;
}
