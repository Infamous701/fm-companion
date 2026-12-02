// One-click filters for the questions asked most: each is a few ordinary filters, so they stack with
// anything else and show up as chips the user can edit or remove.

import type { Filter } from "../bindings";
import { filterToToggles, LISTING_FIELD, togglesToFilter, type Toggle } from "./listing";

/** What a quick filter may depend on. */
export interface QuickContext {
  /** The in-game date (yyyy-mm-dd). */
  today: string;
  /** The club the save’s manager works for, from the latest scan; null when it is not known. */
  myClubUid: number | null;
}

export interface QuickFilter {
  id: string;
  label: string;
  hint: string;
  /** Shown instead of the hint when the filter cannot be used (its `filters` gives null). */
  unavailable?: string;
  /** The filters it adds; null when it cannot be used now ("My team" with no club known). */
  filters: (ctx: QuickContext) => Filter[] | null;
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

/** Contract-ending window options in months (matches Squad Depth and Transfer Targets). */
export const CONTRACT_ENDING_WINDOWS = [
  { months: 6, label: "6m" },
  { months: 12, label: "1y" },
  { months: 24, label: "2y" },
] as const;

export type ContractEndingMonths = (typeof CONTRACT_ENDING_WINDOWS)[number]["months"];

/** Minimum 3-year forecast CA gain options for the High growth quick filter. */
export const GROWTH_THRESHOLDS = [
  { min: 15, label: "+15" },
  { min: 20, label: "+20" },
  { min: 30, label: "+30" },
  { min: 40, label: "+40" },
] as const;

export type GrowthThreshold = (typeof GROWTH_THRESHOLDS)[number]["min"];

export function contractEndingFilter(today: string, months: number): Filter | null {
  return today ? { field: "expires", op: "between", value: [today, addMonths(today, months)] } : null;
}

export function highGrowthFilter(min: number): Filter {
  return { field: "forecast_growth", op: "gte", value: min };
}

export const QUICK_FILTERS: QuickFilter[] = [
  {
    id: "mine",
    label: "My team",
    hint: "Players under contract at your club, in all its teams",
    unavailable: "Your club is not known: the latest scan found no club for your manager",
    filters: (c) => (c.myClubUid === null ? null : [{ field: "club_uid", op: "eq", value: c.myClubUid }]),
  },
  {
    id: "exclude-my-team",
    label: "Exclude my team",
    hint: "Players not under contract at your club (including free agents)",
    unavailable: "Your club is not known: the latest scan found no club for your manager",
    filters: (c) => (c.myClubUid === null ? null : [{ field: "club_uid", op: "ne", value: c.myClubUid }]),
  },
  {
    id: "young",
    label: "Wonderkids",
    hint: "Age 20 or under with potential ability 150 or more",
    filters: () => [
      { field: "age", op: "lte", value: 20 },
      { field: "pa", op: "gte", value: 150 },
    ],
  },
  {
    id: "high-growth",
    label: "High growth",
    hint: "Players forecast to gain at least the chosen CA over 3 years (+15 / +20 / +30 / +40)",
    filters: () => [highGrowthFilter(20)],
  },
  {
    id: "free",
    label: "Free agents",
    hint: "Players without a contract",
    filters: () => [{ field: "has_contract", op: "eq", value: false }],
  },
  {
    id: "contract-ending",
    label: "Contract ending",
    hint: "Players whose contract expires within the chosen window (6m / 1y / 2y) of the game date",
    unavailable: "Game date is not known: run a scan first",
    filters: (c) => {
      const f = contractEndingFilter(c.today, 12);
      return f ? [f] : null;
    },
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
];

/** The staff list's quick filters: My team, Exclude my team, Free agents, and Contract ending. */
export const STAFF_QUICK_FILTERS: QuickFilter[] = [
  {
    ...QUICK_FILTERS[0],
    hint: "Staff employed by your club, in all its teams",
  },
  {
    ...QUICK_FILTERS[1],
    hint: "Staff not employed by your club (including free agents)",
  },
  {
    id: "staff-free",
    label: "Free agents",
    hint: "Staff without a contract",
    filters: () => [{ field: "has_contract", op: "eq", value: false }],
  },
  {
    ...QUICK_FILTERS.find((q) => q.id === "contract-ending")!,
    hint: "Staff whose contract expires within the chosen window (6m / 1y / 2y) of the game date",
  },
];

const same = (a: Filter, b: Filter) =>
  a.field === b.field && a.op === b.op && JSON.stringify(a.value) === JSON.stringify(b.value);

/** Which contract-ending window (6, 12, or 24 months) is active in `current`, if any. */
export function activeContractWindow(ctx: QuickContext, current: Filter[]): ContractEndingMonths | null {
  if (!ctx.today) return null;
  for (const w of CONTRACT_ENDING_WINDOWS) {
    const f = contractEndingFilter(ctx.today, w.months);
    if (f && current.some((c) => same(c, f))) return w.months;
  }
  return null;
}

/** Replaces any `expires` range filter with the chosen contract-ending window. */
export function setContractEndingWindow(
  ctx: QuickContext,
  months: ContractEndingMonths,
  current: Filter[],
): Filter[] {
  const f = contractEndingFilter(ctx.today, months);
  if (!f) return current;
  const kept = current.filter((c) => !(c.field === f.field && c.op === f.op));
  return [...kept, f];
}

/** Which high-growth threshold (+15, +20, or +30) is active in `current`, if any. */
export function activeGrowthThreshold(current: Filter[]): GrowthThreshold | null {
  for (const g of GROWTH_THRESHOLDS) {
    if (current.some((c) => same(c, highGrowthFilter(g.min)))) return g.min;
  }
  return null;
}

/** Replaces any `forecast_growth >=` filter with the chosen threshold. */
export function setGrowthThreshold(min: GrowthThreshold, current: Filter[]): Filter[] {
  const f = highGrowthFilter(min);
  const kept = current.filter((c) => !(c.field === f.field && c.op === f.op));
  return [...kept, f];
}

const LISTING_QUICK: Record<string, Toggle> = {
  listed: "transfer",
  loan: "loan",
};

/** Whether a quick filter can be used now. */
export const isAvailable = (q: QuickFilter, ctx: QuickContext): boolean => q.filters(ctx) !== null;

/** Whether every filter of a quick filter is among `current` (never, when it cannot be used). */
export function isActive(q: QuickFilter, ctx: QuickContext, current: Filter[]): boolean {
  if (q.id === "contract-ending") return activeContractWindow(ctx, current) !== null;
  if (q.id === "high-growth") return activeGrowthThreshold(current) !== null;
  const listingToggle = LISTING_QUICK[q.id];
  if (listingToggle) {
    return filterToToggles(current.find((c) => c.field === LISTING_FIELD)).has(listingToggle);
  }
  const wanted = q.filters(ctx);
  return wanted !== null && wanted.every((f) => current.some((c) => same(c, f)));
}

/**
 * Turns a quick filter on (replacing any filter on the same field and condition) or, if it is on,
 * off again. Other filters are untouched.
 */
export function toggleQuick(
  q: QuickFilter,
  ctx: QuickContext,
  current: Filter[],
  contractMonths: ContractEndingMonths = 12,
  growthMin: GrowthThreshold = 20,
): Filter[] {
  if (q.id === "contract-ending") {
    if (!ctx.today) return current;
    const active = activeContractWindow(ctx, current);
    if (active !== null) {
      const f = contractEndingFilter(ctx.today, active)!;
      return current.filter((c) => !same(c, f));
    }
    return setContractEndingWindow(ctx, contractMonths, current);
  }
  if (q.id === "high-growth") {
    const active = activeGrowthThreshold(current);
    if (active !== null) {
      const f = highGrowthFilter(active);
      return current.filter((c) => !same(c, f));
    }
    return setGrowthThreshold(growthMin, current);
  }
  const listingToggle = LISTING_QUICK[q.id];
  if (listingToggle) {
    const picked = filterToToggles(current.find((c) => c.field === LISTING_FIELD));
    if (picked.has(listingToggle)) picked.delete(listingToggle);
    else picked.add(listingToggle);
    const next = togglesToFilter(picked);
    const kept = current.filter((c) => c.field !== LISTING_FIELD);
    return next ? [...kept, next] : kept;
  }
  const wanted = q.filters(ctx);
  if (wanted === null) return current;
  if (isActive(q, ctx, current)) return current.filter((c) => !wanted.some((f) => same(c, f)));
  const kept = current.filter((c) => !wanted.some((f) => f.field === c.field && f.op === c.op));
  return [...kept, ...wanted];
}
