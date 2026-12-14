// One-click filters for the questions asked most: each is a few ordinary filters, so they stack with
// anything else and show up as chips the user can edit or remove.

import type { Filter } from "../bindings";
import { filterToToggles, LISTING_FIELD, togglesToFilter, type Toggle } from "./listing";
import { convert, DEFAULT_MONEY, type MoneySetting } from "./money";

/** What a quick filter may depend on. */
export interface QuickContext {
  /** The in-game date (yyyy-mm-dd). */
  today: string;
  /** The club the save’s manager works for, from the latest scan; null when it is not known. */
  myClubUid: number | null;
  /** Display currency for money-based quick filters; defaults to app default when omitted. */
  money?: MoneySetting;
}

/**
 * Converts a GBP anchor amount into the user's display currency, snaps it to a clean 1–2–5 round
 * figure (e.g. €50M, £50M, $50M, ¥10B), and returns the equivalent whole pounds so the filter chip
 * reads cleanly without odd exchange-rate decimals.
 */
export function niceMoneyPounds(gbp: number, money: MoneySetting = DEFAULT_MONEY): number {
  if (gbp === 0) return 0;
  const rate = convert(1, money);
  if (rate === 1) return Math.round(gbp);
  const raw = Math.abs(gbp * rate);
  const mag = 10 ** Math.floor(Math.log10(raw));
  const candidates = [1, 2, 5, 10].map((k) => k * mag);
  let best = candidates[0];
  let bestDist = Math.abs(Math.log(raw / best));
  for (const c of candidates.slice(1)) {
    const d = Math.abs(Math.log(raw / c));
    if (d < bestDist) {
      best = c;
      bestDist = d;
    }
  }
  const signed = gbp < 0 ? -best : best;
  return Math.round(signed / rate);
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

/** Minimum PA Gap options for the Rising staff quick filter (paired with PA >= 140). */
export const RISING_STAFF_GAPS = [
  { min: 20, label: "+20" },
  { min: 30, label: "+30" },
  { min: 40, label: "+40" },
] as const;

export type RisingStaffGap = (typeof RISING_STAFF_GAPS)[number]["min"];

export function contractEndingFilter(today: string, months: number): Filter | null {
  return today ? { field: "expires", op: "between", value: [today, addMonths(today, months)] } : null;
}

export function highGrowthFilter(min: number): Filter {
  return { field: "forecast_growth", op: "gte", value: min };
}

export function risingStaffFilters(gapMin: number): Filter[] {
  return [
    { field: "age", op: "lte", value: 44 },
    { field: "pa", op: "gte", value: 140 },
    { field: "pa_gap", op: "gte", value: gapMin },
  ];
}

export const QUICK_FILTERS: QuickFilter[] = [
  {
    id: "mine",
    label: "My team",
    hint: "Players under contract at your club, in all its teams",
    unavailable: "Your manager has no club in this save",
    filters: (c) => (c.myClubUid === null ? null : [{ field: "club_uid", op: "eq", value: c.myClubUid }]),
  },
  {
    id: "exclude-my-team",
    label: "Exclude my team",
    hint: "Players not under contract at your club (including free agents)",
    unavailable: "Your manager has no club in this save",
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

/** The staff list's quick filters: My team, Exclude my team, Rising staff, Free agents, Contract ending, Elite coach mentals, Youth specialist, and Top scouts. */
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
    id: "rising-staff",
    label: "Rising staff",
    hint: "Staff aged 44 or under with PA 140+ and at least the chosen PA Gap (+20 / +30 / +40) left to grow into",
    filters: () => risingStaffFilters(20),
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
  {
    id: "staff-mentals",
    label: "Elite coach mentals",
    hint: "Determination, Motivating, and Authority all 15 or more (key FM coaching star-rating multiplier)",
    filters: () => [
      { field: "attr.determination", op: "gte", value: 15 },
      { field: "attr.motivating", op: "gte", value: 15 },
      { field: "attr.authority", op: "gte", value: 15 },
    ],
  },
  {
    id: "staff-youth",
    label: "Youth specialist",
    hint: "Working with Youngsters 15+ and hidden Professionalism 15+ (ideal for HOYD and youth coaches)",
    filters: () => [
      { field: "attr.working_with_youngsters", op: "gte", value: 15 },
      { field: "personality.professionalism", op: "gte", value: 15 },
    ],
  },
  {
    id: "staff-scouts",
    label: "Top scouts",
    hint: "Judging Player Ability and Judging Player Potential both 15 or more",
    filters: () => [
      { field: "attr.judging_player_ability", op: "gte", value: 15 },
      { field: "attr.judging_player_potential", op: "gte", value: 15 },
    ],
  },
];

/** The clubs list's quick filters: Vacant manager, Youth factories, Loan destinations, In debt, and Cash rich. */
export const CLUB_QUICK_FILTERS: QuickFilter[] = [
  {
    id: "club-vacant",
    label: "Vacant manager",
    hint: "Clubs with at least 15 first-team players and no head coach",
    filters: () => [
      { field: "has_head_coach", op: "eq", value: false },
      { field: "first_team_players", op: "gte", value: 15 },
    ],
  },
  {
    id: "club-youth",
    label: "Youth factories",
    hint: "Clubs with Good+ youth recruitment and academy coaching, and Great+ youth facilities",
    filters: () => [
      { field: "youth_recruitment", op: "gte", value: 15 },
      { field: "academy_coaching", op: "gte", value: 14 },
      { field: "youth_facilities", op: "gte", value: 14 },
    ],
  },
  {
    id: "club-loan",
    label: "Loan destinations",
    hint: "Professional clubs with Excellent or better training facilities",
    filters: () => [
      { field: "training_facilities", op: "gte", value: 16 },
      { field: "professional_status", op: "eq", value: 1 },
    ],
  },
  {
    id: "club-debt",
    label: "In debt",
    hint: "Clubs with a negative balance (more likely to sell players cheaply)",
    filters: () => [{ field: "balance", op: "lte", value: -1 }],
  },
  {
    id: "club-rich",
    label: "Cash rich",
    hint: "Clubs with a large positive balance (e.g. £50M / €50M or more)",
    filters: (c) => [{ field: "balance", op: "gte", value: niceMoneyPounds(50_000_000, c.money) }],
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

/** Which rising-staff PA Gap threshold (+20, +30, or +40) is active in `current`, if any. */
export function activeRisingStaffGap(current: Filter[]): RisingStaffGap | null {
  for (const g of RISING_STAFF_GAPS) {
    const wanted = risingStaffFilters(g.min);
    if (wanted.every((f) => current.some((c) => same(c, f)))) return g.min;
  }
  return null;
}

/** Replaces any `pa >=` and `pa_gap >=` filters with the chosen rising-staff threshold. */
export function setRisingStaffGap(min: RisingStaffGap, current: Filter[]): Filter[] {
  const wanted = risingStaffFilters(min);
  const kept = current.filter((c) => !wanted.some((f) => f.field === c.field && f.op === c.op));
  return [...kept, ...wanted];
}

const LISTING_QUICK: Record<string, Toggle> = {
  listed: "transfer",
  loan: "loan",
};

/** Quick filters that contradict each other: turning one on turns its opposite off. */
const OPPOSITE_QUICK: Record<string, string> = {
  mine: "exclude-my-team",
  "exclude-my-team": "mine",
  "club-debt": "club-rich",
  "club-rich": "club-debt",
};

function findQuick(id: string): QuickFilter | undefined {
  return (
    QUICK_FILTERS.find((q) => q.id === id) ??
    STAFF_QUICK_FILTERS.find((q) => q.id === id) ??
    CLUB_QUICK_FILTERS.find((q) => q.id === id)
  );
}

/** Whether a quick filter can be used now. */
export const isAvailable = (q: QuickFilter, ctx: QuickContext): boolean => q.filters(ctx) !== null;

/** Whether every filter of a quick filter is among `current` (never, when it cannot be used). */
export function isActive(q: QuickFilter, ctx: QuickContext, current: Filter[]): boolean {
  if (q.id === "contract-ending") return activeContractWindow(ctx, current) !== null;
  if (q.id === "high-growth") return activeGrowthThreshold(current) !== null;
  if (q.id === "rising-staff") return activeRisingStaffGap(current) !== null;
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
  risingGap: RisingStaffGap = 20,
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
  if (q.id === "rising-staff") {
    const active = activeRisingStaffGap(current);
    if (active !== null) {
      const wanted = risingStaffFilters(active);
      return current.filter((c) => !wanted.some((f) => same(c, f)));
    }
    return setRisingStaffGap(risingGap, current);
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
  const oppId = OPPOSITE_QUICK[q.id];
  const oppWanted = oppId ? (findQuick(oppId)?.filters(ctx) ?? []) : [];
  const kept = current.filter(
    (c) => !wanted.some((f) => f.field === c.field && f.op === c.op) && !oppWanted.some((f) => same(c, f)),
  );
  return [...kept, ...wanted];
}
