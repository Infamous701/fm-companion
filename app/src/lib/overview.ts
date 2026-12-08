// Squad Overview tab logic: best XI against the picked XI, injuries, league rank, See all filters. Pure; unit-tested.

import type { AreaAvailability, Filter, FormationFit, FormationSlot, LeagueBenchmark, OverviewPlayer, SquadView, TopPerformers } from "../bindings";
import { outFor } from "./injury";
import { noXiPicked, type SquadViewChoice } from "./squad";
import { teamTypeName } from "./teamType";

/** Whether the Best XI card counts injured players ("all") or leaves them out ("fit"). */
export type BestXiInjured = "all" | "fit";
export const BEST_XI_INJURED_KEY = "squad.bestXi.injured";
export const isBestXiInjured = (v: unknown): v is BestXiInjured => v === "all" || v === "fit";

/** Whether FM's own XI is known and has someone in it; false when no XI is picked, or when the selection was not read
 *  (the Players pitch then shows a computed XI, which is not "your XI"). */
function hasYourXi(view: SquadView): boolean {
  return view.selection === "mine" && view.has_picked_xi && !noXiPicked(view);
}

/** The uids of the XI FM has picked; empty when FM has none or its selection is not known. */
export function pickedUids(view: SquadView): Set<number> {
  const out = new Set<number>();
  if (!hasYourXi(view)) return out;
  for (const s of view.slots) if (s.starter) out.add(s.starter.uid);
  return out;
}

/** The picked XI's starters as uid -> short name; empty when FM has none or its selection is not known. */
export function pickedNames(view: SquadView): Map<number, string> {
  const out = new Map<number, string>();
  if (!hasYourXi(view)) return out;
  for (const s of view.slots) if (s.starter) out.set(s.starter.uid, s.starter.short_name);
  return out;
}

/** The uids of a formation's XI (empty for none). */
export function bestXiUids(best: FormationFit | null): Set<number> {
  return new Set(best ? best.slots.flatMap((s) => (s.uid !== null ? [s.uid] : [])) : []);
}

/** The best XI's players not in FM's picked XI (the "new" ring); empty when no XI is picked. */
export function newXiUids(best: FormationFit, picked: Map<number, string>): Set<number> {
  if (picked.size === 0) return new Set();
  return new Set([...bestXiUids(best)].filter((uid) => !picked.has(uid)));
}

/** Who the best XI brings in and who it drops against FM's picked XI; null when no XI is picked. */
export function bestXiDiff(best: FormationFit, picked: Map<number, string>): { incoming: string[]; outgoing: string[] } | null {
  if (picked.size === 0) return null;
  const bestUids = new Set<number>();
  const incoming: string[] = [];
  for (const s of best.slots) {
    if (s.uid == null) continue;
    bestUids.add(s.uid);
    if (!picked.has(s.uid)) incoming.push(s.short_name ?? s.name ?? "");
  }
  const outgoing = [...picked].filter(([uid]) => !bestUids.has(uid)).map(([, name]) => name);
  return { incoming, outgoing };
}

export type XiChange = { uid: number; name: string; position: string };

/** Paired rows for the Best XI's In / Out table against FM's picked XI; null when no XI is picked, empty when identical. */
export function bestXiDiffRows(
  best: FormationFit,
  view: SquadView,
): { incoming: XiChange | null; outgoing: XiChange | null }[] | null {
  if (!hasYourXi(view)) return null;
  const picked = new Map<number, XiChange>();
  for (const s of view.slots) {
    if (s.starter) {
      picked.set(s.starter.uid, { uid: s.starter.uid, name: s.starter.short_name, position: s.position });
    }
  }
  if (picked.size === 0) return null;
  const bestUids = new Set<number>();
  const incoming: XiChange[] = [];
  for (const s of best.slots) {
    if (s.uid == null) continue;
    bestUids.add(s.uid);
    if (!picked.has(s.uid)) {
      incoming.push({ uid: s.uid, name: s.short_name ?? s.name ?? "", position: s.position });
    }
  }
  const outgoing = [...picked.values()].filter((p) => !bestUids.has(p.uid));
  // each newcomer beside the player he most likely replaces: same position first, then same area; the two XIs can be
  // different shapes, so whoever is left pairs in order across areas, but only when as many come in as go out (any
  // other pairing would be a guess, so those get a row each)
  const free = new Set(outgoing);
  const partner = new Map<XiChange, XiChange>();
  const passes: ((i: XiChange, o: XiChange) => boolean)[] = [
    (i, o) => i.position === o.position,
    (i, o) => areaOf(i.position) !== null && areaOf(i.position) === areaOf(o.position),
    () => incoming.filter((x) => !partner.has(x)).length === free.size,
  ];
  for (const same of passes) {
    for (const i of incoming) {
      if (partner.has(i)) continue;
      const o = outgoing.find((c) => free.has(c) && same(i, c));
      if (o) {
        partner.set(i, o);
        free.delete(o);
      }
    }
  }
  return [
    ...incoming.map((i) => ({ incoming: i, outgoing: partner.get(i) ?? null })),
    ...outgoing.filter((o) => free.has(o)).map((o) => ({ incoming: null, outgoing: o })),
  ];
}

/** Slots of the best XI whose player is injured now. */
export function injuredInXi(best: FormationFit): FormationSlot[] {
  return best.slots.filter((s) => s.injury === "injured");
}

/** "2 injured in this XI: Salah (3 weeks), Jota" for the Best XI footer; null when nobody in it is injured now. */
export function injuredInXiText(best: FormationFit): string | null {
  const hurt = injuredInXi(best);
  if (hurt.length === 0) return null;
  const names = hurt.map((s) => {
    const out = outFor(s.injury_days);
    return `${s.short_name ?? s.name ?? s.position}${out ? ` (${out})` : ""}`;
  });
  return `${hurt.length} injured in this XI: ${names.join(", ")}`;
}

/** Who the injured make room for, between the all-players XI and the fit-only XI. */
export type Replacements = {
  /** Injured players in the all-players XI who are not in the fit-only XI. */
  out: string[];
  /** Fit-only XI players who are not in the all-players XI. */
  in: string[];
  /** One-for-one pairs in the injured players' slot order, only when the two lists are the same length and every
   *  injured player has a newcomer near his slot (see `pairReplacements`). */
  pairs: { out: string; in: string }[] | null;
};

/** A position's area, as the Injuries card groups them (`area_of` in `fm-store` `squad_overview.rs`). */
function areaOf(position: string): string | null {
  if (position === "GK") return "GK";
  if (["DL", "DC", "DR", "WBL", "WBR", "SW"].includes(position)) return "DEF";
  if (["DM", "ML", "MC", "MR"].includes(position)) return "MID";
  if (["AML", "AMC", "AMR", "ST"].includes(position)) return "ATT";
  return null;
}

/**
 * Pairs each injured player with the newcomer nearest his slot: the one now in his slot, else one at his position,
 * else one in his area (GK / DEF / MID / ATT); a single injured player and newcomer left over pair with each other.
 * Null when two or more are left unmatched, since any pairing would be a guess.
 */
function pairReplacements(out: FormationSlot[], incoming: FormationSlot[]): [FormationSlot, FormationSlot][] | null {
  const free = new Set(incoming);
  const match = new Map<FormationSlot, FormationSlot>();
  const passes: ((o: FormationSlot, n: FormationSlot) => boolean)[] = [
    (o, n) => o.index === n.index,
    (o, n) => o.position === n.position,
    (o, n) => areaOf(o.position) !== null && areaOf(o.position) === areaOf(n.position),
  ];
  for (const same of passes) {
    for (const o of out) {
      if (match.has(o)) continue;
      const n = incoming.find((c) => free.has(c) && same(o, c));
      if (n) {
        match.set(o, n);
        free.delete(n);
      }
    }
  }
  const left = out.filter((o) => !match.has(o));
  if (left.length === 1 && free.size === 1) match.set(left[0], [...free][0]);
  else if (left.length > 0) return null;
  return out.map((o) => [o, match.get(o)!]);
}

/**
 * Who drops out injured and who comes in, by player rather than slot: the solver reassigns the whole XI, so a fit
 * player who only moves slot is neither out nor in, and nobody fit is ever called injured. "formation" when the shape
 * differs.
 */
export function replacements(all: FormationFit, fit: FormationFit): Replacements | "formation" {
  if (all.name !== fit.name) return "formation";
  const allUids = bestXiUids(all);
  const fitUids = bestXiUids(fit);
  const label = (s: FormationSlot) => s.short_name ?? s.name ?? "";
  const out = all.slots.filter((s) => s.uid !== null && !fitUids.has(s.uid) && s.injury === "injured");
  const incoming = fit.slots.filter((s) => s.uid !== null && !allUids.has(s.uid));
  const paired = out.length === incoming.length ? pairReplacements(out, incoming) : null;
  const pairs = paired ? paired.map(([o, n]) => ({ out: label(o), in: label(n) })) : null;
  return { out: out.map(label), in: incoming.map(label), pairs };
}

export function leagueRankText(league: LeagueBenchmark | null | undefined): string | null {
  return league ? `#${league.ca_rank} of ${league.club_count} by CA` : null;
}

export function injuryCounts(rows: OverviewPlayer[], picked: Set<number>): { out: number; returning: number; inXi: number } {
  let out = 0;
  let returning = 0;
  let inXi = 0;
  for (const r of rows) {
    if (r.injury === "injured") {
      out++;
      if (picked.has(r.uid)) inXi++;
    } else if (r.injury === "returning") returning++;
  }
  return { out, returning, inXi };
}

/** Injured players back within this many days count as "back within 2 weeks" on the Injuries card: what the table
 *  shows as 2 weeks or less (`outFor` rounds to the nearest week, so 17 days reads "2 weeks"). */
export const BACK_SOON_DAYS = 17;

/** The Injuries card's tiles: how many are out (and how many of them are in the user's XI), how many are back in
 *  training and the first of them fully fit, the longest absence, and how many of the injured are back soon. */
export type InjurySummary = {
  out: number;
  inXi: number;
  returning: number;
  nextFit: string | null;
  longest: { name: string; text: string } | null;
  backSoon: number;
};

export function injurySummary(rows: OverviewPlayer[], picked: Set<number>): InjurySummary {
  const { out, returning, inXi } = injuryCounts(rows, picked);
  const injured = rows.filter((r) => r.injury === "injured");
  const fits = rows
    .filter((r) => r.injury === "returning" && r.injury_fit)
    .map((r) => r.injury_fit as string)
    .sort();
  // only absences the table can put a length on (an injury with no start date is "far off" and shows "—")
  let longest: OverviewPlayer | null = null;
  for (const r of injured) {
    if (outFor(r.injury_days) && (longest === null || (r.injury_days ?? 0) > (longest.injury_days ?? 0))) longest = r;
  }
  const longText = longest ? outFor(longest.injury_days) : null;
  return {
    out,
    inXi,
    returning,
    nextFit: dayMonth(fits[0]),
    longest: longest && longText ? { name: longest.short_name, text: longText } : null,
    backSoon: injured.filter((r) => r.injury_days != null && r.injury_days <= BACK_SOON_DAYS).length,
  };
}

/** One area's bar on the Injuries card: the first team's players there and how many are available (not injured;
 *  players back in training count). Red when nobody is available or a third or more are out, amber with anyone out. */
export type AreaRow = {
  area: string;
  players: number;
  out: number;
  returning: number;
  available: number;
  pct: number;
  tone: "ok" | "warn" | "bad";
  title: string;
};

const AREA_NAMES: Record<string, string> = { GK: "Goalkeepers", DEF: "Defenders", MID: "Midfielders", ATT: "Attackers" };

export function areaRows(areas: AreaAvailability[]): AreaRow[] {
  return areas.map((a) => {
    const available = Math.max(0, a.players - a.out);
    const tone = available === 0 || a.out * 3 >= a.players ? "bad" : a.out > 0 ? "warn" : "ok";
    const name = AREA_NAMES[a.area] ?? a.area;
    const back = a.returning > 0 ? `, ${a.returning} of them back in training, not fully fit` : "";
    return {
      area: a.area,
      players: a.players,
      out: a.out,
      returning: a.returning,
      available,
      pct: a.players === 0 ? 0 : Math.round((available / a.players) * 100),
      tone: a.players === 0 ? "bad" : tone,
      title:
        a.players === 0
          ? `${name}: none in the first team (by best position)`
          : `${name}: ${available} of ${a.players} in the first team available (by best position)${back}${a.out > 0 ? `; ${a.out} injured` : ""}`,
    };
  });
}

/** The youth or reserve team's name for a player not in the first team (type 0); null for the first team or none. */
export function teamTag(teamType: number | null): string | null {
  if (teamType == null || teamType === 0) return null;
  return teamTypeName(teamType);
}

export function overviewEmptyText(card: "injuries" | "youth" | "expiring" | "performers"): string {
  switch (card) {
    case "injuries":
      return "No injuries.";
    case "youth":
      return "No players aged 21 or under.";
    case "expiring":
      return "No first-team contracts end in the next 12 months.";
    case "performers":
      return "No season statistics for this season or last.";
  }
}

/** Players list filters for the Contracts card's "See all". */
export function contractsSeeAll(clubUid: number): { filters: Filter[]; columns: string[] } {
  return {
    filters: [
      { field: "club_uid", op: "eq", value: clubUid },
      { field: "team_type", op: "eq", value: 0 },
    ],
    columns: ["wage", "expires"],
  };
}

/** Players list filters for the Injuries card's "See all": injured and returning players at the club, longest out first. */
export function injuriesSeeAll(clubUid: number): { filters: Filter[]; columns: string[]; sort: { field: string; desc: boolean } } {
  return {
    filters: [
      { field: "club_uid", op: "eq", value: clubUid },
      { field: "injury", op: "in", value: ["injured", "returning"] },
    ],
    columns: ["injury", "injury_name", "injury_out", "injury_fit"],
    sort: { field: "injury_out", desc: true },
  };
}

/** Players list filters for the Youth card's "See all". */
export function youthSeeAll(clubUid: number): { filters: Filter[]; columns: string[]; sort: { field: string; desc: boolean } } {
  return {
    filters: [
      { field: "club_uid", op: "eq", value: clubUid },
      { field: "age", op: "lte", value: 21 },
    ],
    columns: ["age", "pa"],
    sort: { field: "pa", desc: true },
  };
}

/** The mean score of the picked XI's starters (the Analysis tab's "Your formation" row); null when FM has none. */
export function pickedAverage(view: SquadView): number | null {
  if (!hasYourXi(view)) return null;
  const scores = view.slots.flatMap((s) => (s.starter ? [s.starter.score] : []));
  return scores.length === 0 ? null : scores.reduce((a, b) => a + b, 0) / scores.length;
}

const MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/** `yyyy-mm-dd` -> "1 Aug", for the Injuries card's fit dates; null when not such a date. */
export function dayMonth(iso: string | null | undefined): string | null {
  const m = iso ? /^(\d{4})-(\d{2})-(\d{2})/.exec(iso) : null;
  const month = m ? MONTHS[Number(m[2]) - 1] : undefined;
  return m && month ? `${Number(m[3])} ${month}` : null;
}

/** Each bucket's bar width in percent of the largest bucket (0 when all are empty). */
export function bucketWidths(counts: number[]): number[] {
  const max = Math.max(0, ...counts);
  return counts.map((c) => (max === 0 ? 0 : Math.round((c / max) * 100)));
}

/** The Injuries card's two sections: injured now, and back in training (each in the order the store gives). */
export function splitInjuries(rows: OverviewPlayer[]): { injured: OverviewPlayer[]; returning: OverviewPlayer[] } {
  return {
    injured: rows.filter((r) => r.injury === "injured"),
    returning: rows.filter((r) => r.injury === "returning"),
  };
}

/** The slot a pinned player fills in a formation when he is injured now (a pin that overrides Fit only), else null. */
export function pinnedInjuredSlot(formation: FormationFit | null, uid: number): FormationSlot | null {
  return formation?.slots.find((s) => s.uid === uid && s.injury === "injured") ?? null;
}

/** The Overview cards' problem when the store answered for a club other than the Squad screen's (a scan in between). */
export const OVERVIEW_OTHER_CLUB_TEXT = "The overview is for another club; try again.";

/** The copy beside a pin that holds an injured player in Fit only. */
export const PINNED_INJURED_TEXT = "Pinned despite injury";

/** How the club's whole wage bill sits against its wage budget (both pounds per week); `null` without a budget. */
export function wageRoom(
  bill: number,
  budget: number | null | undefined,
): { pct: number; room: number; tone: "ok" | "warn" | "bad" } | null {
  if (budget == null || budget <= 0) return null;
  const room = budget - bill;
  const pct = Math.min(100, Math.max(0, (bill / budget) * 100));
  const tone = room < 0 ? "bad" : pct >= 95 ? "warn" : "ok";
  return { pct, room, tone };
}

/**
 * The payroll the wage bar measures, pounds per week: the game's own (bonuses included, as its Finances screen shows)
 * when the scan read it, else every contract with the club.
 */
export function payroll(o: { wage_payroll: number | null; club_wage_bill: number }): { amount: number; fromGame: boolean } {
  return o.wage_payroll != null ? { amount: o.wage_payroll, fromGame: true } : { amount: o.club_wage_bill, fromGame: false };
}

/** A season by its start year: 2029 -> "2029/30". */
export function seasonName(start: number): string {
  return `${start}/${String((start + 1) % 100).padStart(2, "0")}`;
}

/** The Top Performers card's sub line: "This season, 2030/31" or "Last season, 2029/30". */
export function performersSeason(t: Pick<TopPerformers, "season" | "current">): string {
  return `${t.current ? "This season" : "Last season"}, ${seasonName(t.season)}`;
}

/** Appearances the way FM writes them: starts, then substitute appearances in brackets when there are any ("33 (24)"). */
export function appsText(starts: number, subs: number): string {
  return subs > 0 ? `${starts} (${subs})` : String(starts);
}

/** Whether a performer has the appearances to be ranked by rating (the others are listed after, dimmed). */
export function isRanked(p: { rated_apps: number }, minApps: number): boolean {
  return p.rated_apps >= minApps;
}

/** Players list filters for the Top Performers card's "See all": the club's players with that season's columns, most
 * appearances first (a rating from one match would top a list sorted by rating). */
export function performersSeeAll(
  clubUid: number,
  current: boolean,
): { filters: Filter[]; columns: string[]; sort: { field: string; desc: boolean } } {
  const pre = current ? "season" : "last";
  return {
    filters: [
      { field: "club_uid", op: "eq", value: clubUid },
      { field: `${pre}_apps`, op: "gte", value: 1 },
    ],
    columns: ["apps", "goals", "assists", "pom", "rating"].map((c) => `${pre}_${c}`),
    sort: { field: `${pre}_apps`, desc: true },
  };
}

/**
 * The Transfer budget tile: what is left of the budget (the game's Available Budget) and what was spent this season;
 * a scan from before these were read gives the budget record's figure and no spending. Pounds; null when not read.
 */
export function transferBudget(o: {
  transfer_available: number | null;
  transfer_spent: number | null;
  transfer_budget: number | null;
}): { left: number | null; spent: number | null } {
  if (o.transfer_available != null) return { left: o.transfer_available, spent: o.transfer_spent };
  return { left: o.transfer_budget, spent: null };
}

/** The ability figure an Overview table shows under the Squad screen's Judge by: CA today, the 3-year forecast, or
 *  PA. The forecast is `null` when the model has none for him. */
export function judgedAbility(
  p: { ca: number; pa: number; forecast_ca: number | null },
  mode: SquadViewChoice,
): { label: "CA" | "3Y" | "PA"; value: number | null } {
  if (mode === "forecast") return { label: "3Y", value: p.forecast_ca };
  if (mode === "pa") return { label: "PA", value: p.pa };
  return { label: "CA", value: p.ca };
}

/** The heading tooltip for that figure. */
export function judgedAbilityTitle(mode: SquadViewChoice): string {
  if (mode === "forecast") return "Forecast ability in 3 years (Judge by: Forecast)";
  if (mode === "pa") return "Potential ability (Judge by: PA)";
  return "Current ability (Judge by: CA)";
}

/** The Overview's Best XI as loaded: `mode` is the Judge by it was worked out for, and `updating` is set while the
 *  XI for a new Judge by or injured setting is on its way (the card keeps this one on screen, dimmed). */
/** The XIs one Best XI request gives: the best shape's and the user's shape's, each with its all-players XI in Fit only
 *  (`other*`, for the footer's who-replaces-whom; null in All, or until its second request answers). */
export type BestXiSet = {
  best: FormationFit | null;
  yours: FormationFit | null;
  otherBest: FormationFit | null;
  otherYours: FormationFit | null;
};

export type BestXiLoad =
  | { state: "loading" }
  | { state: "error"; message: string }
  | {
      state: "ready";
      xi: BestXiSet;
      mode: SquadViewChoice;
      updating?: boolean;
    };

/** Whether the Best XI card shows the best shape for the squad or the best eleven in the user's own tactic. */
export type BestXiShape = "best" | "yours";
export const BEST_XI_SHAPE_KEY = "squad.bestXi.shape";
export const isBestXiShape = (v: unknown): v is BestXiShape => v === "best" || v === "yours";

/** What the card shows for a shape choice. */
export type ShapePick = {
  /** The XI on the pitch, and its all-players XI for the Fit only footer. */
  formation: FormationFit | null;
  other: FormationFit | null;
  /** The shape actually shown: "best" when the user's shape is not known, or when it is the best shape. */
  shape: BestXiShape;
  /** The switch is worth showing: the user's shape is known and differs from the best one. */
  switchable: boolean;
  /** The best shape is the user's own. */
  same: boolean;
};

export function pickShape(xi: BestXiSet, choice: BestXiShape): ShapePick {
  const same = xi.best?.is_current === true;
  const switchable = xi.yours !== null && xi.best !== null && !same;
  const shape: BestXiShape = switchable ? choice : "best";
  return shape === "yours"
    ? { formation: xi.yours, other: xi.otherYours, shape, switchable, same }
    : { formation: xi.best, other: xi.otherBest, shape, switchable, same };
}

/** The tactic's name without the analysis' "Current (…)" wrapper, used when no generated shape matches it. */
export function shapeName(f: FormationFit): string {
  const m = /^Current \((.*)\)$/.exec(f.name);
  return m ? m[1] : f.name;
}

/** The pitch caption: the shape's name ("4-2-3-1"); "4-2-3-1 (your tactic)" when the best shape is the user's own and
 *  no switch is shown to say so. */
export function shapeCaption(pick: ShapePick): string | null {
  const f = pick.formation;
  if (!f) return null;
  return `${shapeName(f)}${pick.shape === "best" && pick.same ? " (your tactic)" : ""}`;
}

/** "+1.4 over your tactic" for the best shape's footer: its XI average against the best eleven in the user's shape;
 *  null when that shape is shown, not known, or the gap rounds to nothing. */
export function shapeGapText(pick: ShapePick, xi: BestXiSet): string | null {
  if (pick.shape !== "best" || !pick.switchable || !xi.best || !xi.yours) return null;
  const gap = Math.round((xi.best.xi_avg - xi.yours.xi_avg) * 10) / 10;
  if (Math.abs(gap) < 0.1) return null;
  return `${gap > 0 ? "+" : "−"}${Math.abs(gap).toFixed(1)} over your tactic`;
}

/** The part of a Best XI key that names the scan (and any Try again): `dataVersion|attempt|bestXiAttempt`. */
export function bestXiScope(key: string): string {
  return key.split("|").slice(0, 3).join("|");
}

/** What the Best XI card shows: the XI for `key` once it is loaded; while another Judge by or injured setting of the
 *  same scan loads, the XI on screen, marked updating; otherwise (first load, a new scan) loading. */
export function shownBestXi(load: BestXiLoad, loadedFor: string | null, key: string): BestXiLoad {
  if (load.state === "error" || loadedFor === key) return load;
  if (load.state === "ready" && loadedFor !== null && bestXiScope(loadedFor) === bestXiScope(key)) {
    return { ...load, updating: true };
  }
  return { state: "loading" };
}

/** Best Youth's Team cell: "First" for a first-team player, the youth team's name ("U21"), or "Loan" for one out on
 *  loan (his tag names the club); empty when the team is not known. */
export function youthTeamText(p: { team_type: number | null; on_loan_at: string | null }): string {
  if (p.on_loan_at) return "Loan";
  if (p.team_type == null) return "";
  return p.team_type === 0 ? "First" : teamTypeName(p.team_type);
}
