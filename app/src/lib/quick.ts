// One-click filters for the questions asked most: each is a few ordinary filters, so they stack with
// anything else and show up as chips the user can edit or remove.

import type { Filter } from "../bindings";

export interface QuickFilter {
  id: string;
  label: string;
  hint: string;
  /** `today` is the in-game date (yyyy-mm-dd). */
  filters: (today: string) => Filter[];
}

/** `2030-06-21` plus `n` months, clamped to the end of a shorter month. */
export function addMonths(iso: string, n: number): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
  if (!m) return iso;
  const total = Number(m[1]) * 12 + (Number(m[2]) - 1) + n;
  const year = Math.floor(total / 12);
  const month = (total % 12) + 1;
  const last = new Date(Date.UTC(year, month, 0)).getUTCDate();
  const day = Math.min(Number(m[3]), last);
  return `${String(year).padStart(4, "0")}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

export const QUICK_FILTERS: QuickFilter[] = [
  {
    id: "young",
    label: "Young talents",
    hint: "Age 21 or under with potential ability 150 or more",
    filters: () => [
      { field: "age", op: "lte", value: 21 },
      { field: "pa", op: "gte", value: 150 },
    ],
  },
  {
    id: "expiring",
    label: "Contract ends within a year",
    hint: "Contracts that expire within 12 months of the in-game date",
    filters: (today) => [{ field: "expires", op: "lte", value: addMonths(today, 12) }],
  },
  {
    id: "free",
    label: "Free agents",
    hint: "Players without a contract",
    filters: () => [{ field: "has_contract", op: "eq", value: false }],
  },
  {
    id: "gk",
    label: "Goalkeepers",
    hint: "Best position GK",
    filters: () => [{ field: "best_position", op: "eq", value: "GK" }],
  },
  {
    id: "women",
    label: "Women",
    hint: "Female players",
    filters: () => [{ field: "female", op: "eq", value: true }],
  },
  {
    id: "listed",
    label: "Transfer listed",
    hint: "Players listed for transfer",
    filters: () => [{ field: "listing", op: "in", value: ["transfer", "both"] }],
  },
  {
    id: "loan",
    label: "Listed for loan",
    hint: "Players listed for loan",
    filters: () => [{ field: "listing", op: "in", value: ["loan", "both"] }],
  },
  {
    id: "either",
    label: "Listed (either)",
    hint: "Players listed for transfer or for loan",
    filters: () => [{ field: "listing", op: "in", value: ["transfer", "loan", "both"] }],
  },
];

const same = (a: Filter, b: Filter) =>
  a.field === b.field && a.op === b.op && JSON.stringify(a.value) === JSON.stringify(b.value);

/** Whether every filter of a quick filter is among `current`. */
export function isActive(q: QuickFilter, today: string, current: Filter[]): boolean {
  return q.filters(today).every((f) => current.some((c) => same(c, f)));
}

/**
 * Turns a quick filter on (replacing any filter on the same field and condition) or, if it is on,
 * off again. Other filters are untouched.
 */
export function toggleQuick(q: QuickFilter, today: string, current: Filter[]): Filter[] {
  const wanted = q.filters(today);
  if (isActive(q, today, current)) return current.filter((c) => !wanted.some((f) => same(c, f)));
  const kept = current.filter((c) => !wanted.some((f) => f.field === c.field && f.op === c.op));
  return [...kept, ...wanted];
}
