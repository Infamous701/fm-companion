import { describe, expect, it } from "vitest";
import { matchRating, matchRatingBand } from "./ratings";
import type { FormationFit, FormationSlot, LeagueBenchmark, OverviewPlayer, SquadView } from "../bindings";
import {
  appsText,
  transferBudget,
  judgedAbility,
  youthTeamText,
  bestXiScope,
  shownBestXi,
  judgedAbilityTitle,
  isRanked,
  performersSeason,
  performersSeeAll,
  seasonName,
  BEST_XI_INJURED_KEY,
  bestXiDiff,
  bestXiDiffRows,
  bestXiUids,
  bucketWidths,
  contractsSeeAll,
  dayMonth,
  injuredInXi,
  injuredInXiText,
  injuriesSeeAll,
  injuryCounts,
  injurySummary,
  areaRows,
  isBestXiInjured,
  isBestXiShape,
  pickShape,
  shapeCaption,
  shapeHeading,
  leagueRankText,
  newXiUids,
  overviewEmptyText,
  pinnedInjuredSlot,
  pickedAverage,
  pickedNames,
  pickedUids,
  replacements,
  splitInjuries,
  teamTag,
  youthSeeAll,
  wageRoom,
  payroll,
} from "./overview";

const slot = (index: number, uid: number, short: string, position = "ST", injury: string | null = null): FormationSlot =>
  ({ index, position, uid, name: short, short_name: short, injury }) as unknown as FormationSlot;
const fit = (name: string, slots: FormationSlot[]): FormationFit => ({ name, slots }) as unknown as FormationFit;
const best = fit("4-4-2", Array.from({ length: 11 }, (_, i) => slot(i, i + 1, `P${i + 1}`)));

describe("overview logic", () => {
  it("diffs the best XI against the picked XI, naming both sides", () => {
    const picked = new Map<number, string>([1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map((u) => [u, `P${u}`] as [number, string]));
    picked.set(99, "Old");
    expect(bestXiDiff(best, picked)).toEqual({ incoming: ["P11"], outgoing: ["Old"] });
  });
  it("gives no diff when FM has no XI picked", () => {
    expect(bestXiDiff(best, new Map())).toBeNull();
  });
  it("lists several incoming and no outgoing when the picked XI is a subset", () => {
    const d = bestXiDiff(best, new Map([[1, "P1"], [2, "P2"]]));
    expect(d?.incoming).toHaveLength(9);
    expect(d?.outgoing).toEqual([]);
  });
  it("builds paired In / Out rows with uids and positions against the picked XI", () => {
    const view = {
      selection: "mine",
      has_picked_xi: true,
      slots: [
        { position: "GK", starter: { uid: 1, short_name: "P1" } },
        { position: "ST", starter: { uid: 99, short_name: "Old" } },
      ],
    } as unknown as SquadView;
    const f = fit("x", [slot(0, 1, "P1", "GK"), slot(1, 11, "P11", "ST"), slot(2, 12, "P12", "DC")]);
    expect(bestXiDiffRows(f, view)).toEqual([
      { incoming: { uid: 11, name: "P11", position: "ST" }, outgoing: { uid: 99, name: "Old", position: "ST" } },
      { incoming: { uid: 12, name: "P12", position: "DC" }, outgoing: null },
    ]);
    const same = fit("x", [slot(0, 1, "P1", "GK"), slot(1, 99, "Old", "ST")]);
    expect(bestXiDiffRows(same, view)).toEqual([]);
    const none = { selection: "mine", has_picked_xi: false, slots: [] } as unknown as SquadView;
    expect(bestXiDiffRows(f, none)).toBeNull();
  });
  it("pairs In with Out by position, then by area, not by list order", () => {
    const view = {
      selection: "mine",
      has_picked_xi: true,
      slots: [
        { position: "GK", starter: { uid: 1, short_name: "Keeper" } },
        { position: "DR", starter: { uid: 2, short_name: "Brown" } },
        { position: "DC", starter: { uid: 3, short_name: "Augusto" } },
        { position: "MC", starter: { uid: 4, short_name: "Pugh" } },
        { position: "ST", starter: { uid: 5, short_name: "Stuttle" } },
      ],
    } as unknown as SquadView;
    // the best XI's newcomers come in list order ST, DC, DM, DR; by order they would sit beside DR, DC, MC, ST
    const f = fit("x", [
      slot(0, 1, "Keeper", "GK"),
      slot(1, 15, "Lubega", "ST"),
      slot(2, 13, "Onuh", "DC"),
      slot(3, 14, "Nwoko", "DM"),
      slot(4, 12, "Kamga", "DR"),
    ]);
    const rows = bestXiDiffRows(f, view)!.map((r) => [r.incoming?.name ?? null, r.outgoing?.name ?? null]);
    expect(rows).toEqual([
      ["Lubega", "Stuttle"],
      ["Onuh", "Augusto"],
      ["Nwoko", "Pugh"],
      ["Kamga", "Brown"],
    ]);
  });
  it("pairs leftovers across areas only when as many come in as go out", () => {
    const view = {
      selection: "mine",
      has_picked_xi: true,
      slots: [
        { position: "DL", starter: { uid: 2, short_name: "Back" } },
        { position: "AML", starter: { uid: 3, short_name: "Wing" } },
      ],
    } as unknown as SquadView;
    const rows = (f: FormationFit) => bestXiDiffRows(f, view)!.map((r) => [r.incoming?.name ?? null, r.outgoing?.name ?? null]);
    // Nine takes the attacker's place; Mid is the only one left in and Back the only one out, so they pair
    expect(rows(fit("x", [slot(0, 12, "Mid", "MC"), slot(1, 13, "Nine", "ST")]))).toEqual([
      ["Mid", "Back"],
      ["Nine", "Wing"],
    ]);
    // with two midfielders left for one full-back, any pairing is a guess: a row each
    expect(rows(fit("x", [slot(0, 12, "Mid", "MC"), slot(1, 13, "Nine", "ST"), slot(2, 14, "Extra", "DM")]))).toEqual([
      ["Mid", null],
      ["Nine", "Wing"],
      ["Extra", null],
      [null, "Back"],
    ]);
  });
  it("finds injured slots", () => {
    const f = fit("x", [slot(0, 1, "A", "ST", "injured"), slot(1, 2, "B", "ST", "returning"), slot(2, 3, "C")]);
    expect(injuredInXi(f).map((s) => s.uid)).toEqual([1]);
  });
  it("pairs who the injured leave room for when the counts match", () => {
    const allXi = fit("4-4-2", [slot(0, 10, "Keeper", "GK"), slot(1, 11, "Striker", "ST", "injured")]);
    const fitXi = fit("4-4-2", [slot(0, 10, "Keeper", "GK"), slot(1, 12, "Backup")]);
    expect(replacements(allXi, fitXi)).toEqual({ out: ["Striker"], in: ["Backup"], pairs: [{ out: "Striker", in: "Backup" }] });
  });
  it("never labels a fit player who only moves slot as injured", () => {
    // the injured ST is dropped; the fit winger moves to ST and a new winger comes in
    const allXi = fit("4-3-3", [slot(0, 1, "Keeper", "GK"), slot(1, 2, "Wing", "AML"), slot(2, 3, "Nine", "ST", "injured")]);
    const fitXi = fit("4-3-3", [slot(0, 1, "Keeper", "GK"), slot(1, 4, "NewWing", "AML"), slot(2, 2, "Wing", "ST")]);
    expect(replacements(allXi, fitXi)).toEqual({ out: ["Nine"], in: ["NewWing"], pairs: [{ out: "Nine", in: "NewWing" }] });
  });
  it("pairs each injured player with the newcomer in his area, not by list order", () => {
    // DL and ST injured; the fit DC slides to DL and the winger to ST, so the newcomers land at AML and DC:
    // by list order Robbo -> Jota and Salah -> Quansah, which is wrong
    const allXi = fit("4-3-3", [
      slot(0, 1, "Keeper", "GK"),
      slot(1, 2, "Robbo", "DL", "injured"),
      slot(2, 3, "Gakpo", "AML"),
      slot(3, 4, "Gomez", "DC"),
      slot(4, 5, "Salah", "ST", "injured"),
    ]);
    const fitXi = fit("4-3-3", [
      slot(0, 1, "Keeper", "GK"),
      slot(1, 4, "Gomez", "DL"),
      slot(2, 6, "Jota", "AML"),
      slot(3, 7, "Quansah", "DC"),
      slot(4, 3, "Gakpo", "ST"),
    ]);
    expect(replacements(allXi, fitXi)).toEqual({
      out: ["Robbo", "Salah"],
      in: ["Jota", "Quansah"],
      pairs: [
        { out: "Robbo", in: "Quansah" },
        { out: "Salah", in: "Jota" },
      ],
    });
  });
  it("prefers the newcomer in the injured player's own slot, then his position", () => {
    const allXi = fit("4-4-2", [slot(0, 1, "A", "MC", "injured"), slot(1, 2, "B", "DM", "injured"), slot(2, 3, "Fit", "MC")]);
    const fitXi = fit("4-4-2", [slot(0, 3, "Fit", "MC"), slot(1, 4, "NewMc", "DM"), slot(2, 5, "NewDm", "MC")]);
    // A's slot now holds a fit player; the newcomer at MC is NewDm (slot 2), B's own slot holds NewMc
    expect(replacements(allXi, fitXi)).toMatchObject({
      pairs: [
        { out: "A", in: "NewDm" },
        { out: "B", in: "NewMc" },
      ],
    });
  });
  it("lists rather than pairs when two or more are left without a newcomer in their area", () => {
    const allXi = fit("4-4-2", [
      slot(0, 1, "A", "DL", "injured"),
      slot(1, 2, "B", "DR", "injured"),
      slot(2, 3, "C", "DM"),
      slot(3, 4, "D", "MC"),
    ]);
    const fitXi = fit("4-4-2", [slot(0, 3, "C", "DL"), slot(1, 4, "D", "DR"), slot(2, 5, "E", "DM"), slot(3, 6, "F", "MC")]);
    expect(replacements(allXi, fitXi)).toEqual({ out: ["A", "B"], in: ["E", "F"], pairs: null });
  });
  it("lists rather than pairs when the counts differ, and leaves out fit players dropped", () => {
    const allXi = fit("4-4-2", [
      slot(0, 1, "A", "ST", "injured"),
      slot(1, 2, "B", "ST", "injured"),
      slot(2, 3, "Fit", "MC"),
      slot(3, 9, "Back", "DC", "returning"),
    ]);
    const fitXi = fit("4-4-2", [slot(0, 5, "C"), slot(1, 6, "D"), slot(2, 7, "E", "MC"), slot(3, 9, "Back", "DC", "returning")]);
    expect(replacements(allXi, fitXi)).toEqual({ out: ["A", "B"], in: ["C", "D", "E"], pairs: null });
  });
  it("says the formation changed when it did", () => {
    expect(replacements(fit("4-4-2", []), fit("4-3-3", []))).toBe("formation");
  });
  it("collects the best XI's uids, and those not in the picked XI", () => {
    const f = fit("x", [slot(0, 1, "A"), { ...slot(1, 0, "none"), uid: null } as unknown as FormationSlot, slot(2, 3, "C")]);
    expect([...bestXiUids(f)]).toEqual([1, 3]);
    expect(bestXiUids(null).size).toBe(0);
    expect([...newXiUids(f, new Map([[1, "A"]]))]).toEqual([3]);
    expect(newXiUids(f, new Map()).size).toBe(0);
  });
  it("words the injured players in the XI with how long each is out", () => {
    const hurt = (index: number, uid: number, short: string, days: number | null) =>
      ({ ...slot(index, uid, short, "ST", "injured"), injury_days: days }) as unknown as FormationSlot;
    const f = fit("x", [hurt(0, 1, "A", 21), hurt(1, 2, "B", null), slot(2, 3, "C", "ST", "returning")]);
    expect(injuredInXiText(f)).toBe("2 injured in this XI: A (3 weeks), B");
    expect(injuredInXiText(fit("x", [slot(0, 3, "C")]))).toBeNull();
  });
  it("words the league rank", () => {
    const league = { ca_rank: 3, club_count: 20 } as LeagueBenchmark;
    expect(leagueRankText(league)).toBe("#3 of 20 by CA");
    expect(leagueRankText(null)).toBeNull();
    expect(leagueRankText(undefined)).toBeNull();
  });
  it("counts injuries and those in the picked XI", () => {
    const row = (uid: number, injury: string | null) => ({ uid, injury }) as unknown as OverviewPlayer;
    const rows = [row(5, "injured"), row(6, "injured"), row(7, "returning"), row(8, null)];
    expect(injuryCounts(rows, new Set([5]))).toEqual({ out: 2, returning: 1, inXi: 1 });
  });
  it("tags youth and reserve teams with the app's names", () => {
    expect(teamTag(10)).toBe("U21");
    expect(teamTag(11)).toBe("U19");
    expect(teamTag(12)).toBe("U18");
    expect(teamTag(0)).toBeNull();
    expect(teamTag(null)).toBeNull();
  });
  it("has an empty sentence per card", () => {
    expect(overviewEmptyText("injuries")).toBe("No injuries.");
    expect(overviewEmptyText("youth")).toBe("No players aged 21 or under.");
    expect(overviewEmptyText("expiring")).toBe("No first-team contracts end in the next 12 months.");
  });
  it("builds the See all filters for the club", () => {
    expect(contractsSeeAll(676).filters).toContainEqual({ field: "club_uid", op: "eq", value: 676 });
    expect(contractsSeeAll(676).filters).toContainEqual({ field: "team_type", op: "eq", value: 0 });
    expect(contractsSeeAll(676).columns).toEqual(["wage", "expires"]);
    expect(youthSeeAll(676).filters).toContainEqual({ field: "age", op: "lte", value: 21 });
    // the club's players out on loan too, as on the card
    expect(youthSeeAll(676).filters).toContainEqual({ field: "contracted_to_uid", op: "eq", value: 676 });
    expect(youthSeeAll(676).filters.some((f) => f.field === "club_uid")).toBe(false);
    expect(youthSeeAll(676).sort).toEqual({ field: "pa", desc: true });
    expect(injuriesSeeAll(676)).toEqual({
      filters: [
        { field: "club_uid", op: "eq", value: 676 },
        { field: "injury", op: "in", value: ["injured", "returning"] },
      ],
      columns: ["injury", "injury_name", "injury_out", "injury_fit"],
      sort: { field: "injury_out", desc: true },
    });
  });
  it("picks the uids of the starters, none without an XI", () => {
    const starter = (uid: number) => ({ starter: { uid } });
    const view = { selection: "mine", has_picked_xi: true, slots: [starter(1), { starter: null }, starter(3)] } as unknown as SquadView;
    expect([...pickedUids(view)]).toEqual([1, 3]);
    const none = { selection: "mine", has_picked_xi: false, slots: [{ starter: null }] } as unknown as SquadView;
    expect(pickedUids(none).size).toBe(0);
    const named = { selection: "mine", has_picked_xi: true, slots: [{ starter: { uid: 1, short_name: "A" } }, { starter: null }] } as unknown as SquadView;
    expect([...pickedNames(named)]).toEqual([[1, "A"]]);
    expect(pickedNames(none).size).toBe(0);
  });
  it("has no picked XI when FM's selection is not known (the pitch shows a computed XI)", () => {
    const starter = (uid: number) => ({ starter: { uid, short_name: `P${uid}`, score: 15 } });
    const computed = { selection: "best", has_picked_xi: false, slots: [starter(1), starter(2)] } as unknown as SquadView;
    expect(pickedUids(computed).size).toBe(0);
    expect(pickedNames(computed).size).toBe(0);
    expect(pickedAverage(computed)).toBeNull();
  });
  it("validates the best XI injured setting", () => {
    expect(BEST_XI_INJURED_KEY).toBe("squad.bestXi.injured");
    expect(isBestXiInjured("all")).toBe(true);
    expect(isBestXiInjured("fit")).toBe(true);
    expect(isBestXiInjured("x")).toBe(false);
  });
  it("averages the picked XI's scores, none without an XI", () => {
    const st = (uid: number, score: number) => ({ starter: { uid, score } });
    const view = { selection: "mine", has_picked_xi: true, slots: [st(1, 16), { starter: null }, st(2, 15)] } as unknown as SquadView;
    expect(pickedAverage(view)).toBe(15.5);
    const none = { selection: "mine", has_picked_xi: false, slots: [{ starter: null }] } as unknown as SquadView;
    expect(pickedAverage(none)).toBeNull();
  });
  it("writes a fit date as day and month", () => {
    expect(dayMonth("2026-08-01")).toBe("1 Aug");
    expect(dayMonth("2026-12-25T00:00:00")).toBe("25 Dec");
    expect(dayMonth(null)).toBeNull();
    expect(dayMonth("soon")).toBeNull();
  });
  it("sizes bucket bars against the largest", () => {
    expect(bucketWidths([0, 7, 4, 2, 14])).toEqual([0, 50, 29, 14, 100]);
    expect(bucketWidths([0, 0])).toEqual([0, 0]);
  });
  it("splits injured from returning players", () => {
    const row = (uid: number, injury: string | null) => ({ uid, injury }) as unknown as OverviewPlayer;
    const s = splitInjuries([row(1, "injured"), row(2, "returning"), row(3, "injured"), row(4, null)]);
    expect(s.injured.map((r) => r.uid)).toEqual([1, 3]);
    expect(s.returning.map((r) => r.uid)).toEqual([2]);
  });
  it("finds the slot of a pinned player who is injured now, and none for a fit or returning one", () => {
    const f = fit("x", [slot(0, 1, "A", "ST", "injured"), slot(1, 2, "B", "ST", "returning"), slot(2, 3, "C")]);
    expect(pinnedInjuredSlot(f, 1)?.uid).toBe(1);
    expect(pinnedInjuredSlot(f, 2)).toBeNull();
    expect(pinnedInjuredSlot(f, 3)).toBeNull();
    expect(pinnedInjuredSlot(f, 99)).toBeNull();
    expect(pinnedInjuredSlot(null, 1)).toBeNull();
  });
});

describe("wageRoom", () => {
  it("gives the share of the budget used and the room left", () => {
    expect(wageRoom(4_750_595, 5_759_602)).toEqual({ pct: (4_750_595 / 5_759_602) * 100, room: 1_009_007, tone: "ok" });
  });
  it("warns from 95% of the budget and is bad over it, the bar capped at full", () => {
    expect(wageRoom(960, 1000)?.tone).toBe("warn");
    expect(wageRoom(1200, 1000)).toEqual({ pct: 100, room: -200, tone: "bad" });
  });
  it("has nothing to say without a budget", () => {
    expect(wageRoom(1000, null)).toBeNull();
    expect(wageRoom(1000, undefined)).toBeNull();
    expect(wageRoom(1000, 0)).toBeNull();
  });
});

describe("payroll", () => {
  it("uses the game's payroll when the scan read it", () => {
    expect(payroll({ wage_payroll: 5_278_110, club_wage_bill: 4_750_595 })).toEqual({ amount: 5_278_110, fromGame: true });
  });
  it("falls back to every contract with the club", () => {
    expect(payroll({ wage_payroll: null, club_wage_bill: 4_750_595 })).toEqual({ amount: 4_750_595, fromGame: false });
  });
});

describe("Top Performers", () => {
  it("names seasons by their start year", () => {
    expect(seasonName(2029)).toBe("2029/30");
    expect(seasonName(2099)).toBe("2099/00");
    expect(seasonName(2008)).toBe("2008/09");
    expect(performersSeason({ season: 2030, calendar: false, current: true })).toBe("This season, 2030/31");
    expect(performersSeason({ season: 2029, calendar: false, current: false })).toBe("Last season, 2029/30");
    // a calendar-year league (the Brasileirão): its year
    expect(seasonName(2031, true)).toBe("2031");
    expect(performersSeason({ season: 2031, calendar: true, current: true })).toBe("This season, 2031");
  });

  it("writes appearances and ratings the way FM does", () => {
    expect(appsText(33, 24)).toBe("33 (24)");
    expect(appsText(40, 0)).toBe("40");
    expect(appsText(0, 3)).toBe("0 (3)");
    expect(matchRating(7.05)).toBe("7.05");
    expect(matchRating(7)).toBe("7.00");
    expect(matchRating(null)).toBe("–");
  });

  it("bands match ratings", () => {
    expect([7.5, 7.49, 7, 6.7, 6.69, 6.4, 6.39].map(matchRatingBand)).toEqual(["v5", "v4", "v4", "v3", "v2", "v2", "v1"]);
  });

  it("ranks only players with enough rated appearances", () => {
    expect(isRanked({ rated_apps: 15 }, 15)).toBe(true);
    expect(isRanked({ rated_apps: 14 }, 15)).toBe(false);
  });

  it("opens the Players list on the season shown", () => {
    expect(performersSeeAll(676, false)).toEqual({
      filters: [
        { field: "club_uid", op: "eq", value: 676 },
        { field: "last_apps", op: "gte", value: 1 },
      ],
      columns: ["last_apps", "last_goals", "last_assists", "last_pom", "last_rating"],
      sort: { field: "last_apps", desc: true },
    });
    expect(performersSeeAll(676, true).sort.field).toBe("season_apps");
  });
});

describe("transferBudget", () => {
  it("shows what is left and what was spent, as the game's Finances screen does", () => {
    // Aveley, 1 Sep 2030: EUR 302K available, EUR 91.49K spent, while the budget record says 0
    expect(transferBudget({ transfer_available: 259_841, transfer_spent: 78_596, transfer_budget: 0 })).toEqual({ left: 259_841, spent: 78_596 });
  });
  it("falls back to the budget record for a scan from before the available budget was read", () => {
    expect(transferBudget({ transfer_available: null, transfer_spent: null, transfer_budget: 43_300_000 })).toEqual({ left: 43_300_000, spent: null });
    expect(transferBudget({ transfer_available: null, transfer_spent: null, transfer_budget: null })).toEqual({ left: null, spent: null });
  });
});

describe("judgedAbility", () => {
  const p = { ca: 60, pa: 86, forecast_ca: 65 };
  it("follows Judge by", () => {
    expect(judgedAbility(p, "now")).toEqual({ label: "CA", value: 60 });
    expect(judgedAbility(p, "forecast")).toEqual({ label: "3Y", value: 65 });
    expect(judgedAbility(p, "pa")).toEqual({ label: "PA", value: 86 });
  });
  it("has no forecast when the model gave none", () => {
    expect(judgedAbility({ ...p, forecast_ca: null }, "forecast").value).toBeNull();
  });
  it("names the mode in the heading tooltip", () => {
    expect(judgedAbilityTitle("pa")).toContain("Potential");
    expect(judgedAbilityTitle("forecast")).toContain("3 years");
    expect(judgedAbilityTitle("now")).toContain("Current");
  });
});

describe("Best XI | Your XI", () => {
  const f = (name: string, xi_avg: number, is_current = false) => ({ name, xi_avg, is_current, slots: [] }) as unknown as FormationFit;
  const best = f("4-3-3", 15.24);
  const yours = f("4-2-3-1", 14.1, true);
  const xi = { best, yours, otherBest: f("4-3-3 all", 15.5) };
  it("shows the XI asked for; Your XI has no all-players XI to compare", () => {
    expect(pickShape(xi, "best", true)).toEqual({ formation: best, other: xi.otherBest, shape: "best", switchable: true });
    expect(pickShape(xi, "yours", true)).toEqual({ formation: yours, other: null, shape: "yours", switchable: true });
  });
  it("shows the best XI, with no switch, when FM has no XI picked", () => {
    expect(pickShape(xi, "yours", false)).toEqual({ formation: best, other: xi.otherBest, shape: "best", switchable: false });
    expect(pickShape({ ...xi, yours: null }, "yours", true)).toMatchObject({ formation: best, shape: "best", switchable: false });
  });
  it("still offers Your XI when it uses the best formation", () => {
    const same = { ...xi, best: f("4-2-3-1", 15.3, true) };
    expect(pickShape(same, "yours", true)).toMatchObject({ formation: yours, shape: "yours", switchable: true });
  });
  it("captions the pitch with the formation, unwrapping an unmatched tactic's name", () => {
    expect(shapeCaption(pickShape(xi, "best", true))).toBe("4-3-3");
    expect(shapeCaption(pickShape(xi, "yours", true))).toBe("4-2-3-1");
    expect(shapeCaption(pickShape({ ...xi, yours: f("Current (Gegenpress)", 14, true) }, "yours", true))).toBe("Gegenpress");
    expect(shapeCaption(pickShape({ best: null, yours: null, otherBest: null }, "best", true))).toBeNull();
  });
  it("names the card after the XI shown", () => {
    expect(shapeHeading("best")).toBe("Best XI");
    expect(shapeHeading("yours")).toBe("Your XI");
  });
  it("reads the remembered choice", () => {
    expect(isBestXiShape("yours")).toBe(true);
    expect(isBestXiShape("mine")).toBe(false);
  });
});

describe("shownBestXi", () => {
  const ready = {
    state: "ready" as const,
    xi: { best: null, yours: null, otherBest: null },
    mode: "now" as const,
  };
  it("shows the XI loaded for this key", () => {
    expect(shownBestXi(ready, "3|0|0|now|all", "3|0|0|now|all")).toBe(ready);
  });
  it("keeps the XI on screen, updating, while another Judge by of the same scan loads", () => {
    expect(shownBestXi(ready, "3|0|0|now|all", "3|0|0|pa|all")).toEqual({ ...ready, updating: true });
    expect(shownBestXi(ready, "3|0|0|now|all", "3|0|0|now|fit")).toEqual({ ...ready, updating: true });
  });
  it("never shows another scan's XI", () => {
    expect(shownBestXi(ready, "3|0|0|now|all", "4|0|0|pa|all")).toEqual({ state: "loading" });
    expect(shownBestXi(ready, null, "3|0|0|now|all")).toEqual({ state: "loading" });
  });
  it("shows an error only for the settings it came from", () => {
    const err = { state: "error" as const, message: "x" };
    expect(shownBestXi(err, "3|0|0|now|all", "3|0|0|now|all")).toBe(err);
    // switched to another Judge by, injured setting or scan: loading until the new request answers
    expect(shownBestXi(err, "3|0|0|now|all", "3|0|0|pa|all")).toEqual({ state: "loading" });
    expect(shownBestXi(err, "3|0|0|now|all", "3|0|0|now|fit")).toEqual({ state: "loading" });
    expect(shownBestXi(err, "3|0|0|now|all", "4|0|0|now|all")).toEqual({ state: "loading" });
    expect(shownBestXi(err, null, "3|0|0|now|all")).toEqual({ state: "loading" });
  });
  it("names the scan part of a key", () => {
    expect(bestXiScope("3|1|2|pa|fit")).toBe("3|1|2");
  });
});

describe("youthTeamText", () => {
  it("names the team a young player is in", () => {
    expect(youthTeamText({ team_type: 0, on_loan_at: null })).toBe("First");
    expect(youthTeamText({ team_type: 10, on_loan_at: null })).toBe("U21");
    expect(youthTeamText({ team_type: 10, on_loan_at: "Real Madrid" })).toBe("Loan");
    expect(youthTeamText({ team_type: null, on_loan_at: null })).toBe("");
  });
});

describe("injurySummary", () => {
  const row = (uid: number, injury: string | null, days: number | null, fit: string | null = null) =>
    ({ uid, short_name: `P${uid}`, injury, injury_days: days, injury_fit: fit }) as unknown as OverviewPlayer;

  it("counts, finds the longest absence, the next fit date and who is back within two weeks", () => {
    const rows = [
      row(1, "injured", 55),
      row(2, "injured", 21),
      row(3, "injured", 17), // reads "2 weeks"
      row(6, "injured", 18), // reads "3 weeks"
      row(4, "returning", null, "2030-09-16"),
      row(5, "returning", null, "2030-09-05"),
    ];
    expect(injurySummary(rows, new Set([2]))).toEqual({
      out: 4,
      inXi: 1,
      returning: 2,
      nextFit: "5 Sep",
      longest: { name: "P1", text: "8 weeks" },
      backSoon: 1,
    });
  });

  it("takes the longest absence the table can show, passing over one with no known length", () => {
    const rows = [row(1, "injured", 2_900_000), row(2, "injured", 21)];
    expect(injurySummary(rows, new Set()).longest).toEqual({ name: "P2", text: "3 weeks" });
  });

  it("is empty-handed with nobody injured", () => {
    expect(injurySummary([], new Set())).toEqual({
      out: 0,
      inXi: 0,
      returning: 0,
      nextFit: null,
      longest: null,
      backSoon: 0,
    });
  });
});

describe("areaRows", () => {
  const area = (a: string, players: number, out: number, returning = 0) => ({ area: a, players, out, returning });

  it("counts players back in training as available and colours by the share out", () => {
    const rows = areaRows([area("GK", 3, 0), area("DEF", 8, 2, 1), area("MID", 3, 1), area("ATT", 0, 0)]);
    expect(rows.map((r) => [r.area, r.available, r.pct, r.tone])).toEqual([
      ["GK", 3, 100, "ok"],
      ["DEF", 6, 75, "warn"],
      ["MID", 2, 67, "bad"],
      ["ATT", 0, 0, "bad"],
    ]);
    expect(rows[1].title).toBe(
      "Defenders: 6 of 8 in the first team available (by best position), 1 of them back in training, not fully fit; 2 injured",
    );
    expect(rows[3].title).toBe("Attackers: none in the first team (by best position)");
  });

  it("is red when nobody in an area is available", () => {
    expect(areaRows([area("GK", 1, 1)])[0].tone).toBe("bad");
  });
});
