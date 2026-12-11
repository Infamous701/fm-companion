// The Squad screen's small pieces of logic: where each slot sits on the pitch, and the words.

import type { Cover, DepthEntry, Filter, OtherPosition, SlotPick } from "../bindings";
import { parseAmount } from "./filters";
import { formatScore } from "./roles";
import { unitsPerPound, type MoneySetting } from "./money";
import { POSITION_SPOTS } from "./pitch";
import { addMonths } from "./quick";
import { formatDate } from "./format";
import { teamTypeName } from "./teamType";

/** The Squad screen when the manager has no club (the My team quick filter says the same in its own words). */
export const NO_CLUB_TITLE = "No club in this save";
export const NO_CLUB_TEXT = "Take a job in FM, then scan again. Players, Staff and Clubs work as usual.";

/** The no-club panel's scan button: "Scanning…" and disabled while a scan runs, else whether the game can be read. */
export function noClubScanButton(scan: { running: boolean } | null, canUpdate: boolean): { label: string; disabled: boolean } {
  if (scan?.running) return { label: "Scanning…", disabled: true };
  return { label: "Scan again", disabled: !canUpdate };
}

/** The scan could not tell the tactic and gave no reason (the store always gives one; this is the fallback). */
export const NO_TACTIC_TEXT = "Your tactic has not been read yet: with your save loaded in FM, press Update.";

/** The scan holds no role scores yet (a database upgraded without a new scan). */
export const NEEDS_RESCAN_TEXT = "Update the scan to see your squad.";

const clamp = (x: number) => Math.min(95, Math.max(5, x));

/**
 * A spot on the pitch for each slot of a formation, in the order of the slots. A position used once sits on its
 * spot; used two or more times, its copies are spread across the pitch (two 30 apart, three 25 apart), in the order
 * of the slots.
 */
export function slotSpots(positions: string[]): { x: number; y: number }[] {
  const total = new Map<string, number>();
  for (const p of positions) total.set(p, (total.get(p) ?? 0) + 1);
  const hasFullBacks = (total.get("DL") ?? 0) > 0 || (total.get("DR") ?? 0) > 0;
  const hasWideMids = (total.get("ML") ?? 0) > 0 || (total.get("MR") ?? 0) > 0;
  const hasGk = (total.get("GK") ?? 0) > 0;
  const threeDc = (total.get("DC") ?? 0) >= 3;
  const fiveBack = threeDc && hasFullBacks;
  // a central midfielder in front of a defensive one: the two lines move apart (43 and 57 are a token's height
  // apart, so on a small pitch the midfielder's name and role sat under the other's photo)
  const midAndDm = (total.get("MC") ?? 0) > 0 && (total.get("DM") ?? 0) > 0;

  const seen = new Map<string, number>();
  return positions.map((p) => {
    const spot = POSITION_SPOTS[p] ?? { x: 50, y: 50 };
    const n = total.get(p) ?? 1;
    const i = seen.get(p) ?? 0;
    seen.set(p, i + 1);

    // In a 5-defender back line (DL/DR + 3 DC), push full-backs wider & slightly higher and
    // tighten the 3 DCs so all 5 defenders have even horizontal spacing without overlapping.
    if (fiveBack && p === "DL" && n === 1) return { x: 11, y: 74.5 };
    if (fiveBack && p === "DR" && n === 1) return { x: 89, y: 74.5 };

    // Lift a 3-CB line slightly when a GK is present so the central CB clears the GK's score badge.
    const y = p === "DC" && threeDc && hasGk ? 75 : midAndDm && p === "MC" ? 40 : midAndDm && p === "DM" ? 60 : spot.y;

    if (n === 1) return { x: spot.x, y };
    let step = n === 2 ? 30 : n === 3 ? 25 : 20;
    if (p === "DC" && fiveBack) step = 20;
    if (p === "MC" && n === 3 && hasWideMids) step = 20;
    // FM stores same-position slots right-to-left (e.g. right DC before left DC, right MC before left MC).
    return { x: clamp(spot.x + ((n - 1) / 2 - i) * step), y };
  });
}

/** The cover verdict in words; a position the shape uses more than once says how many backups it needs. */
export function coverLabel(c: Cover, needed: number): string {
  if (c === "None") return "No depth";
  const word = c === "Covered" ? "Strong depth" : "Thin depth";
  return needed > 1 ? `${word} (${needed} needed)` : word;
}

/** "Saved 19 Nov, 14:53": when the save file the tactic came from was written, from an ISO time (UTC), in local time. */
export function savedLabel(iso: string | null | undefined, timeZone?: string): string {
  const d = iso ? new Date(iso) : null;
  if (!d || Number.isNaN(d.getTime())) return "";
  const text = d.toLocaleString("en-GB", { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit", hour12: false, timeZone });
  return `Saved ${text}`;
}

/** Tooltip for the Squad pitch caption: tactics are read live from the running game's memory. */
export function tacticSourceText(tactic: { from_game: boolean; saved_at: string | null } | null | undefined): string {
  if (!tactic) return "";
  return "Read from the game when you last pressed Update, unsaved changes included.";
}

/** The two views of the squad, named as the profile's switch is: scores today (CA), or everyone judged at his potential
 *  (PA: the projection, a ceiling). */
export const SQUAD_VIEWS = [
  { value: "now", label: "CA" },
  { value: "forecast", label: "Forecast" },
  { value: "pa", label: "PA" },
] as const;
export type SquadViewChoice = (typeof SQUAD_VIEWS)[number]["value"];

/** What the score column shows. */
export function scoreHeading(atPa: boolean, mode?: SquadViewChoice): string {
  if (mode === "forecast") return "Forecast";
  return atPa ? "Score at PA" : "Score";
}

/** How many players a depth list shows before "Show all". */
export const DEPTH_SHOWN = 5;

export function depthRows<T>(rows: T[], all: boolean): T[] {
  return all ? rows : rows.slice(0, DEPTH_SHOWN);
}

const DEPTH_TEAM_ORDER = ["First team", "Reserves", "B team", "2nd team", "3rd team", "U23", "U21", "U20", "U19", "U18", "Other team"];

/** Human-readable team label for a Squad Depth row (e.g. "First team", "U21", "U19", "B team"). */
export function depthEntryTeamLabel(e: Pick<DepthEntry, "first_team" | "team_type">): string {
  if (e.team_type != null) return teamTypeName(e.team_type);
  return e.first_team ? "First team" : "Youth / B team";
}

type Away = Partial<Pick<DepthEntry, "on_loan_at">>;

/** Out on loan at another club: listed in the depth only when asked for, never cover. */
export const isAway = (e: Away): boolean => e.on_loan_at != null;

/** The best player in a ranked depth list who is at the club (not out on loan). */
export function bestAtHome<T extends Away>(depth: readonly T[]): T | undefined {
  return depth.find((e) => !isAway(e));
}

/** How many of a depth list are out on loan. */
export const awayCount = (depth: readonly Away[]): number => depth.filter(isAway).length;

/** "At Luton Town": where a loanee is (the end date is the tag's tooltip, `awayTitle`). */
export function awayText(e: Pick<DepthEntry, "on_loan_at">): string {
  return e.on_loan_at ? `At ${e.on_loan_at}` : "On loan";
}

/** Distinct team buckets present in a depth list (players at the club only), ordered from First team down to youth squads. */
export function depthTeamGroups(depth: readonly (Pick<DepthEntry, "first_team" | "team_type"> & Away)[]): { label: string; count: number }[] {
  const counts = new Map<string, number>();
  for (const e of depth) {
    if (isAway(e)) continue;
    const label = depthEntryTeamLabel(e);
    counts.set(label, (counts.get(label) ?? 0) + 1);
  }
  const rank = (label: string) => {
    const idx = DEPTH_TEAM_ORDER.indexOf(label);
    return idx >= 0 ? idx : DEPTH_TEAM_ORDER.length;
  };
  return [...counts.entries()]
    .map(([label, count]) => ({ label, count }))
    .sort((a, b) => rank(a.label) - rank(b.label) || a.label.localeCompare(b.label));
}

/** Filter a depth list to the selected team labels; empty selection (or none present) shows everyone. */
export function filterDepthByTeams<T extends Pick<DepthEntry, "first_team" | "team_type">>(
  depth: readonly T[],
  selected: readonly string[],
): T[] {
  if (selected.length === 0) return [...depth];
  const active = selected.filter((lbl) => depth.some((e) => depthEntryTeamLabel(e) === lbl));
  if (active.length === 0) return [...depth];
  return depth.filter((e) => active.includes(depthEntryTeamLabel(e)));
}

/** Toggle a team label in a multi-select team filter. */
export function toggleDepthTeam(selected: readonly string[], label: string): string[] {
  return selected.includes(label) ? selected.filter((x) => x !== label) : [...selected, label];
}

/** Status filters for Squad Depth (Contract ending + Transfer listed + Loan listed). */
export interface DepthStatusFilters {
  contract_ending: boolean;
  contract_ending_months: ContractWindowMonths;
  transfer_listed: boolean;
  loan_listed: boolean;
  /** Also list the club's players who are out on loan (off by default). */
  on_loan: boolean;
}

export const NO_DEPTH_STATUS: DepthStatusFilters = {
  contract_ending: false,
  contract_ending_months: 12,
  transfer_listed: false,
  loan_listed: false,
  on_loan: false,
};

/**
 * The rows the depth table shows, in their ranked order: the club's players in the picked teams, plus its players
 * out on loan when `on_loan` is set; then the contract and listing filters apply to both.
 */
export function filterDepth<T extends Pick<DepthEntry, "first_team" | "team_type" | "contract_expires" | "transfer_listed" | "listed_for_loan"> & Away>(
  depth: readonly T[],
  teams: readonly string[],
  status: DepthStatusFilters,
  gameDate?: string,
): T[] {
  const home = new Set(filterDepthByTeams(depth.filter((e) => !isAway(e)), teams));
  const shown = depth.filter((e) => (isAway(e) ? status.on_loan : home.has(e)));
  return filterDepthByStatus(shown, status, gameDate);
}

/** Filter a depth list by contract expiry window and transfer/loan listing flags. */
export function filterDepthByStatus<
  T extends Pick<DepthEntry, "contract_expires" | "transfer_listed" | "listed_for_loan">,
>(depth: readonly T[], status: DepthStatusFilters, gameDate?: string): T[] {
  const cutoff = status.contract_ending && gameDate ? addMonths(gameDate, status.contract_ending_months) : null;
  return depth.filter((e) => {
    if (status.contract_ending) {
      if (!e.contract_expires) return false;
      if (gameDate && cutoff && (e.contract_expires < gameDate || e.contract_expires > cutoff)) return false;
    }
    if (status.transfer_listed && status.loan_listed) {
      if (!e.transfer_listed && !e.listed_for_loan) return false;
    } else if (status.transfer_listed) {
      if (!e.transfer_listed) return false;
    } else if (status.loan_listed) {
      if (!e.listed_for_loan) return false;
    }
    return true;
  });
}

export function slotEmptyText(): string {
  return "Nobody rated 15+ here";
}

/** What an empty slot of the user's own XI says when FM leaves it empty (somebody could play there). */
export const NOT_PICKED_TEXT = "Not picked";

/** The slot is empty because FM has nobody picked there, not because nobody is rated 15+ at it. */
export function notPicked(slot: Pick<SlotPick, "starter" | "depth">, selection: "mine" | "best"): boolean {
  return selection === "mine" && slot.starter === null && slot.depth.length > 0;
}

/** FM has no XI picked at all: the pitch shows the tactic's shape with every slot empty, as the game does. */
export function noXiPicked(view: { selection: "mine" | "best"; has_picked_xi: boolean; slots: Pick<SlotPick, "starter">[] }): boolean {
  return view.selection === "mine" && !view.has_picked_xi && view.slots.length > 0 && view.slots.every((s) => s.starter === null);
}

/** The line under the tactic's name on the pitch when FM has no XI picked. */
export const NO_XI_TEXT = "No XI picked in FM";

/**
 * The slot to show after the shape changes: the first slot at the position that was on show (the same position
 * in the new shape), else the first slot.
 */
export function keepSlot(slots: { index: number; position: string }[], position: string | null): number {
  return slots.find((s) => s.position === position)?.index ?? 0;
}

/** What is picked on the pitch: a slot of the XI (by index, with its position so a new scan keeps it), or a position the tactic does not use. */
export interface Picked {
  index: number;
  position: string | null;
  other: boolean;
}

/** The pick as it stands in the view: a slot (a changed formation falls back as `keepSlot` does) or an unused position still unused. */
export function resolvePick(
  view: { slots: { index: number; position: string }[]; other_positions: { position: string }[] },
  sel: Picked,
): { kind: "slot"; index: number } | { kind: "other"; position: string } {
  if (sel.other && sel.position !== null && view.other_positions.some((p) => p.position === sel.position)) {
    return { kind: "other", position: sel.position };
  }
  if (view.slots[sel.index]?.position === sel.position) return { kind: "slot", index: sel.index };
  // the slot's position has left the formation: its dim spot is where it went
  if (sel.position !== null && !view.slots.some((s) => s.position === sel.position) && view.other_positions.some((p) => p.position === sel.position)) {
    return { kind: "other", position: sel.position };
  }
  return { kind: "slot", index: keepSlot(view.slots, sel.position) };
}

/**
 * What the transfer targets are looked up against: the position, the role to score in (the starter's; none for a
 * position nobody plays, where each candidate is scored in his best role), the score to beat and whom it belongs to.
 */
export interface Target {
  position: string;
  role: string | null;
  /** Optional multi-role selection for Transfer targets (empty = any role at `position`). */
  roles?: string[];
  bar: number | null;
  who: string | null;
  /** The role was picked by the user (the club's best in it is the bar), not the starter's. */
  picked?: boolean;
}

/** Toggle a role in a multi-role selection; removing the last role yields [] (meaning any role). */
export function toggleRole(selected: readonly string[], role: string): string[] {
  return selected.includes(role) ? selected.filter((r) => r !== role) : [...selected, role];
}

/** Effective role list for a target (`roles` when provided, else `[role]` or `[]`). */
export function targetRoles(t: Pick<Target, "role" | "roles">): string[] {
  if (t.roles !== undefined) return t.roles;
  return t.role ? [t.role] : [];
}

export const slotTarget = (s: SlotPick): Target => {
  if (s.starter) return { position: s.position, role: s.role ?? s.starter.role, bar: s.starter.score, who: s.starter.short_name };
  // nobody picked in the slot: the club's best player there is the bar, as for a role the user picks
  const best = bestAtHome(s.depth ?? []);
  if (!best) return { position: s.position, role: s.role ?? null, bar: null, who: null };
  return { position: s.position, role: s.role ?? best.role, bar: best.score, who: best.short_name, picked: true };
};

export const otherTarget = (o: OtherPosition): Target => {
  const best = bestAtHome(o.depth);
  return { position: o.position, role: null, bar: best?.score ?? null, who: best?.short_name ?? null };
};

/** A role the user picked at a position: the club's best player in it is the bar to beat. */
export const roleTarget = (position: string, role: string, rows: DepthEntry[]): Target => {
  const best = bestAtHome(rows);
  return { position, role, bar: best?.score ?? null, who: best?.short_name ?? null, picked: true };
};

/** The sentence over the transfer targets, saying what they are scored against. */
export function targetHint(t: Target, atPa: boolean, mode?: SquadViewChoice): string {
  const when = mode === "forecast" ? "in 3 years (forecast)" : atPa ? "at PA" : "today";
  const rlist = targetRoles(t);
  if (rlist.length > 1) {
    const desc = rlist.length === 2 ? `${rlist[0]} or ${rlist[1]}` : `${rlist.length} selected roles`;
    if (t.bar === null) {
      return `Players elsewhere rated 15+ at ${t.position}, best of ${desc}, judged ${when}. Your club has no player to beat here.`;
    }
    return `Players elsewhere rated 15+ at ${t.position} who score above ${t.who} (${formatScore(t.bar)}) in ${desc}, judged ${when}.`;
  }
  const single = rlist[0] ?? null;
  if (t.bar === null && single !== null) return `Players elsewhere rated 15+ at ${t.position}, scored as ${single}, judged ${when}. Your club has no player rated 15+ at ${t.position} to beat as ${single}.`;
  if (t.bar === null) return `Players elsewhere rated 15+ at ${t.position}, each scored in his best role there, judged ${when}. Your club has no player to beat here.`;
  if (t.picked && single !== null && t.bar !== null) {
    return `Players elsewhere rated 15+ at ${t.position} who score above ${t.who} (${formatScore(t.bar)}), your best here as ${single}, judged ${when}.`;
  }
  if (single !== null) return `Players elsewhere rated 15+ at ${t.position} who score above ${t.who} in his role (${single}), judged ${when}.`;
  return `Players elsewhere rated 15+ at ${t.position} who score above ${t.who}, your best here (${formatScore(t.bar)}), each in his best role there, judged ${when}.`;
}

/** Better options: the best players anywhere, or only those within the user's limits on value and wage. */
export const OPTION_MODES = [
  { value: "anywhere", label: "Best available" },
  { value: "realistic", label: "Realistic" },
] as const;
export type OptionModeChoice = (typeof OPTION_MODES)[number]["value"];

/** The limits of the Realistic list, in pounds (wages in pounds a week); null = no limit. */
export interface Limits {
  value: number | null;
  wage: number | null;
}

/** Where a club's limits are kept (local storage): they differ from club to club. */
export const limitsKey = (clubUid: number): string => `squad.limits.${clubUid}`;

/** A limit typed in the chosen currency (wages in the chosen period) as pounds; empty is no limit. */
export function limitFromText(text: string, key: "value" | "wage", money: MoneySetting): { pounds: number | null } | { err: string } {
  if (text.trim() === "") return { pounds: null };
  const n = parseAmount(text);
  return n === null ? { err: "enter an amount like 500K or 5M" } : { pounds: Math.round(n / unitsPerPound(key, money)) };
}

/**
 * An amount as a limit box shows it: FM's K / M / B, but with up to two decimals ("26.43M", "302.48K"), so the box says
 * what the search uses. FM's own short form rounds 26.4M to "26M", which let players worth 26.3M through "up to 26M".
 */
export function limitAmount(n: number): string {
  const a = Math.abs(n);
  const short = (v: number, unit: string) => `${Number(v.toFixed(2))}${unit}`;
  if (a < 999.5) return String(Math.round(n));
  if (a < 999_995) return short(n / 1_000, "K");
  if (a < 999_995_000) return short(n / 1_000_000, "M");
  return short(n / 1_000_000_000, "B");
}

/** A limit as the user types it ("26.4M"), in the chosen currency and period; no limit is an empty box. */
export function limitText(pounds: number | null, key: "value" | "wage", money: MoneySetting): string {
  return pounds === null ? "" : limitAmount(pounds * unitsPerPound(key, money));
}

/**
 * What Realistic says when the club's facts could not be read and no value limit has been set: without them the
 * value limit has nothing to start from, so the list would otherwise quietly show players at any price.
 */
export function unreadBudgetNote(clubUnread: boolean, limits: Limits): string | null {
  return clubUnread && limits.value === null ? "Couldn't read your club's budget, so there is no value limit: type one above." : null;
}

/** Where the limits start for a club with nothing stored: its available transfer budget (or balance when unread) and its highest wage. */
export function suggestedLimits(budgetOrBalance: number | null | undefined, topWage: number | null | undefined): Limits {
  return { value: budgetOrBalance != null && budgetOrBalance > 0 ? budgetOrBalance : null, wage: topWage ?? null };
}

/** Sortable columns for the Squad Depth table. */
export type DepthOrder = "score" | "age" | "value" | "wage" | "contract" | "ability";
export const isDepthOrder = (v: unknown): v is DepthOrder =>
  v === "score" || v === "age" || v === "value" || v === "wage" || v === "contract" || v === "ability";
export const defaultDepthDesc = (o: DepthOrder): boolean => o === "score" || o === "ability";

/** Sorts Squad Depth rows by `order` (nulls always last; ties by role score descending, then uid). */
export function sortDepth(rows: DepthEntry[], order: DepthOrder, desc: boolean): DepthEntry[] {
  const dir = desc ? -1 : 1;
  const cmpNum = (a: number | null, b: number | null): number => {
    if (a == null && b == null) return 0;
    if (a == null) return 1;
    if (b == null) return -1;
    return (a - b) * dir;
  };
  const cmpStr = (a: string | null, b: string | null): number => {
    if (!a && !b) return 0;
    if (!a) return 1;
    if (!b) return -1;
    return a.localeCompare(b) * dir;
  };
  return [...rows].sort((a, b) => {
    const primary =
      order === "score"
        ? (a.score - b.score) * dir
        : order === "ability"
        ? (a.ability - b.ability) * dir
        : order === "age"
        ? cmpNum(a.age, b.age)
        : order === "value"
        ? cmpNum(a.value, b.value)
        : order === "wage"
        ? cmpNum(a.wage, b.wage)
        : cmpStr(a.contract_expires, b.contract_expires);
    if (primary !== 0) return primary;
    const byScore = b.score - a.score;
    return byScore !== 0 ? byScore : a.uid - b.uid;
  });
}

/** The rating a player needs at a position to count there (the store's `MIN_SQUAD_RATING`: the game's Accomplished). */
export const MIN_SQUAD_RATING = 15;

/** How many transfer targets a slot lists; the Players screen has the rest. */
export const TARGETS_SHOWN = 15;

/**
 * Not used yet (the link from the targets to the Players list is hidden; docs/backlog.md). The Players list that matches a slot's transfer targets as nearly as the list's filters can: everyone rated 15+ at
 * the position (the screen's rule), within the value and wage limits in Realistic. The list cannot filter on a role's
 * score, so it is wider than the targets (and includes the user's own club).
 */
export function targetFilters(position: string, realistic: boolean, limits: Limits): Filter[] {
  const f: Filter[] = [{ field: `pos.${position}`, op: "gte", value: MIN_SQUAD_RATING }];
  if (realistic && limits.value !== null) f.push({ field: "value_max_or_null", op: "lte", value: limits.value });
  if (realistic && limits.wage !== null) f.push({ field: "wage_max_or_null", op: "lte", value: limits.wage });
  return f;
}

/** Filters and role column for "See all in Players" from Transfer targets. */
export function targetPlayersAsk(
  target: Pick<Target, "position" | "role" | "roles" | "bar">,
  realistic: boolean,
  limits: Limits,
  extra: TargetFilters,
  atPa: boolean,
  club?: { club_uid: number; is_women: boolean; game_date?: string },
  forecast = false,
): { filters: Filter[]; columns?: string[] } {
  const filters = targetFilters(target.position, realistic, limits);
  if (club) {
    filters.push({ field: "club_uid", op: "ne", value: club.club_uid });
    filters.push({ field: "female", op: "eq", value: club.is_women });
    if (realistic) filters.push({ field: "realistic_for", op: "eq", value: club.club_uid });
  }
  const rolePrefix = forecast ? "role_forecast" : atPa ? "role_pa" : "role";
  const anyPrefix = forecast ? "role_any_forecast" : atPa ? "role_any_pa" : "role_any";
  const rlist = targetRoles(target);
  if (target.bar !== null) {
    const barVal = Math.floor(target.bar * 100) / 100;
    if (rlist.length === 1) {
      filters.push({ field: `${rolePrefix}.${target.position}.${rlist[0]}`, op: "gte", value: barVal });
    } else if (rlist.length > 1) {
      filters.push({ field: `${anyPrefix}.${target.position}.${rlist.join("|")}`, op: "gte", value: barVal });
    } else {
      filters.push({ field: `${anyPrefix}.${target.position}`, op: "gte", value: barVal });
    }
  }
  const minAge = extra.wonderkid ? extra.min_age : extra.min_age;
  if (minAge !== null) filters.push({ field: "age", op: "gte", value: minAge });
  const maxAge = extra.wonderkid ? (extra.max_age !== null ? Math.min(extra.max_age, 20) : 20) : extra.max_age;
  if (maxAge !== null) filters.push({ field: "age", op: "lte", value: maxAge });
  if (extra.wonderkid) filters.push({ field: "pa", op: "gte", value: 150 });
  if (extra.contract_ending && club?.game_date) {
    filters.push({ field: "expires", op: "between", value: [club.game_date, addMonths(club.game_date, extra.contract_ending_months)] });
  }
  if (extra.transfer_listed && extra.loan_listed) {
    filters.push({ field: "listing", op: "in", value: ["transfer", "loan", "both"] });
  } else if (extra.transfer_listed) {
    filters.push({ field: "listing", op: "in", value: ["transfer", "both"] });
  } else if (extra.loan_listed) {
    filters.push({ field: "listing", op: "in", value: ["loan", "both"] });
  }
  if (extra.fit_only) {
    filters.push({ field: "injury", op: "in", value: ["returning", "fit"] });
  }
  return {
    filters,
    columns: rlist.length > 0 ? rlist.map((r) => `${rolePrefix}.${target.position}.${r}`) : undefined,
  };
}

/** Contract-ending window options in months. */
export const CONTRACT_WINDOWS = [
  { months: 6, label: "6m" },
  { months: 12, label: "1y" },
  { months: 24, label: "2y" },
] as const;
export type ContractWindowMonths = (typeof CONTRACT_WINDOWS)[number]["months"];

/** What else the transfer targets must be (kept for every club, in local storage). */
export interface TargetFilters {
  min_age: number | null;
  max_age: number | null;
  contract_ending: boolean;
  contract_ending_months: ContractWindowMonths;
  transfer_listed: boolean;
  loan_listed: boolean;
  wonderkid: boolean;
  fit_only: boolean;
}

export const NO_FILTERS: TargetFilters = {
  min_age: null,
  max_age: null,
  contract_ending: false,
  contract_ending_months: 12,
  transfer_listed: false,
  loan_listed: false,
  wonderkid: false,
  fit_only: false,
};
export const FILTERS_KEY = "squad.targetFilters";

/** The on/off filters, in the order they are shown. */
export const FILTER_TOGGLES = [
  { key: "wonderkid", label: "Wonderkids", hint: "Age 20 or under with potential ability 150 or more" },
  { key: "contract_ending", label: "Contract ending", hint: "The contract ends within the chosen window (a free agent has none)" },
  { key: "transfer_listed", label: "Transfer listed", hint: "Listed for transfer by their club" },
  { key: "loan_listed", label: "Loan listed", hint: "Listed for loan by their club" },
  { key: "fit_only", label: "Fit only", hint: "Leave out currently injured players (players back in training still show)" },
] as const;

/** Filters read back from local storage: only what the boxes could have saved (ages 14 to 60, from not above to). */
export function isTargetFilters(v: unknown): v is TargetFilters {
  const o = v as Partial<TargetFilters> | null;
  const age = (x: unknown) => x === null || (typeof x === "number" && Number.isInteger(x) && x >= MIN_AGE && x <= MAX_AGE);
  const win = (x: unknown) => x === 6 || x === 12 || x === 24;
  return (
    typeof o === "object" &&
    o !== null &&
    age(o.min_age) &&
    age(o.max_age) &&
    (o.min_age == null || o.max_age == null || o.min_age <= o.max_age) &&
    win(o.contract_ending_months) &&
    [o.contract_ending, o.transfer_listed, o.loan_listed, o.wonderkid].every((b) => typeof b === "boolean") &&
    (o.fit_only === undefined || typeof o.fit_only === "boolean")
  );
}

const MIN_AGE = 14;
const MAX_AGE = 60;

/** An age typed in a box: a whole number from 14 to 60; empty is no limit. */
export function ageFromText(text: string): { age: number | null } | { err: string } {
  const t = text.trim();
  if (t === "") return { age: null };
  const n = Number(t);
  return Number.isInteger(n) && n >= MIN_AGE && n <= MAX_AGE ? { age: n } : { err: `enter an age from ${MIN_AGE} to ${MAX_AGE}` };
}

/** Whether any of the filters is on. */
export const filtersActive = (f: TargetFilters): boolean =>
  f.min_age !== null || f.max_age !== null || f.contract_ending || f.transfer_listed || f.loan_listed || f.wonderkid || f.fit_only;

/**
 * Why the transfer targets are empty, naming the player to beat. `filtered`: a filter is on and someone would show
 * without the filters (false when nobody would, so the filters are not to blame and the reason is the bar or the limits).
 * `target` is the one the list was searched for (its `roles` the card's role choice: empty = any role).
 */
export function emptyTargetsText(o: { filtered: boolean; target: Target; realistic: boolean }): string {
  const t = o.target;
  if (o.filtered) return "Nobody matches these filters.";
  if (t.bar === null) return o.realistic ? "Nobody within your limits is rated 15+ here." : "Nobody elsewhere is rated 15+ here.";
  const who = t.who ?? `your best at ${t.position}`;
  if (o.realistic) return `No one within your limits is better than ${who}.`;
  const rlist = targetRoles(t);
  if (rlist.length === 0) return t.who ? `No one elsewhere is better than ${who} here.` : `No one elsewhere is better than ${who}.`;
  if (rlist.length > 1) return `No one elsewhere is better than ${who} in these roles.`;
  return t.picked ? `No one elsewhere is better than ${who} as ${rlist[0]}.` : `No one elsewhere is better than ${who} in his role (${rlist[0]}).`;
}

/** "+0.7": how far above the starter a player scores; nothing when the slot has no starter. */
export function gapLabel(score: number, starter: number | null): string {
  if (starter === null) return "";
  const diff = Math.abs(score - starter) < 0.005 ? 0 : score - starter;
  return `+${formatScore(diff)}`;
}

/** Compact role code for pitch tokens: multi-word roles become initials ("Ball-Playing Goalkeeper" -> "BPG"),
 *  single-word roles become their first three letters ("Poacher" -> "POA"). */
export function shortRoleName(role: string): string {
  const words = role
    .split(/[\s-]+/)
    .filter((w) => w.length > 0 && !["to", "of", "the", "on", "in"].includes(w.toLowerCase()));
  if (words.length === 0) return role.slice(0, 3).toUpperCase();
  if (words.length === 1) return words[0].slice(0, 3).toUpperCase();
  return words.map((w) => w[0].toUpperCase()).join("");
}

/** The tooltip of a loanee's tag in Squad Depth: the full day the loan ends, and that he is not cover. */
export function awayTitle(e: Pick<DepthEntry, "loan_until">): string {
  const until = e.loan_until ? ` until ${formatDate(e.loan_until)}` : "";
  return `Out on loan${until}: not counted as cover`;
}

/** The tag of a player loaned in, in Squad Depth: the club he belongs to ("On loan from F.C. Barcelona"); null otherwise. */
export function loanedInText(e: Pick<DepthEntry, "loaned_from">): string | null {
  if (e.loaned_from == null) return null;
  return e.loaned_from ? `On loan from ${e.loaned_from}` : "On loan";
}

/** The tooltip of a loaned-in player's tag: the full day the loan ends. */
export function loanedInTitle(e: Pick<DepthEntry, "loan_until">): string {
  return e.loan_until ? `Loan until ${formatDate(e.loan_until)}` : "Loan end date unknown";
}
