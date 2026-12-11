import type { DepthEntry, OtherPosition, SlotPick } from "../bindings";
import { noClubScanButton } from "./squad";
import { describe, expect, it } from "vitest";
import { DEFAULT_MONEY, type MoneySetting } from "./money";
import { POSITION_SPOTS } from "./pitch";
import { awayCount, awayText, awayTitle, bestAtHome, NO_XI_TEXT, noXiPicked, NOT_PICKED_TEXT, notPicked, loanedInText, loanedInTitle, filterDepth, coverLabel, DEPTH_SHOWN, depthEntryTeamLabel, depthRows, depthTeamGroups, filterDepthByStatus, filterDepthByTeams, keepSlot, ageFromText, emptyTargetsText, filtersActive, FILTER_TOGGLES, gapLabel, isTargetFilters, limitFromText, NO_DEPTH_STATUS, NO_FILTERS, roleTarget, otherTarget, resolvePick, slotTarget, targetHint, targetFilters, targetPlayersAsk, TARGETS_SHOWN, toggleDepthTeam, toggleRole, limitsKey, limitAmount, limitText, unreadBudgetNote, OPTION_MODES, savedLabel, scoreHeading, tacticSourceText, shortRoleName, slotEmptyText, slotSpots, sortDepth, SQUAD_VIEWS, suggestedLimits, type Target } from "./squad";

describe("slotSpots", () => {
  it("puts a lone position on its spot", () => {
    expect(slotSpots(["GK"])).toEqual([POSITION_SPOTS.GK]);
  });

  it("spreads two centre-backs 15 either side of the middle, right-to-left like FM", () => {
    const [a, b] = slotSpots(["DC", "DC"]);
    expect([a.x, b.x]).toEqual([65, 35]);
    expect(a.y).toBe(POSITION_SPOTS.DC.y);
    expect(b.y).toBe(POSITION_SPOTS.DC.y);
  });

  it("spreads three centre-backs 25 apart, right-to-left", () => {
    expect(slotSpots(["DC", "DC", "DC"]).map((s) => s.x)).toEqual([75, 50, 25]);
  });

  it("keeps each position's copies in the order of the slots, among other positions", () => {
    const spots = slotSpots(["GK", "DC", "ST", "DC"]);
    expect(spots.map((s) => s.x)).toEqual([50, 65, 50, 35]);
  });

  it("never leaves the pitch", () => {
    for (const s of slotSpots(["WBL", "WBL", "WBR", "WBR", "AML", "AMR"])) {
      expect(s.x).toBeGreaterThanOrEqual(5);
      expect(s.x).toBeLessThanOrEqual(95);
    }
  });

  it("spaces a 5-defender back line (DR + 3 DC + DL) evenly without overlap and clears GK", () => {
    const spots = slotSpots(["GK", "DR", "DC", "DC", "DC", "DL", "MC", "MC", "AMR", "AML", "ST"]);
    const [gk, dr, rcb, cb, lcb, dl] = spots;
    expect([dl.x, lcb.x, cb.x, rcb.x, dr.x]).toEqual([11, 30, 50, 70, 89]);
    expect(dr.y).toBeLessThan(cb.y);
    expect(gk.y - cb.y).toBeGreaterThanOrEqual(15);
  });

  it("moves a central midfielder and a defensive one apart when the shape has both", () => {
    const [mc, dm] = slotSpots(["MC", "DM"]);
    expect(dm.y - mc.y).toBeGreaterThanOrEqual(20);
    expect(slotSpots(["MC"])[0]).toEqual(POSITION_SPOTS.MC);
    expect(slotSpots(["DM"])[0]).toEqual(POSITION_SPOTS.DM);
  });
});

describe("labels", () => {
  it("names the cover verdicts", () => {
    expect(coverLabel("Covered", 1)).toBe("Strong depth");
    expect(coverLabel("Thin", 1)).toBe("Thin depth");
    expect(coverLabel("None", 1)).toBe("No depth");
  });

  it("says how many backups a doubled position needs", () => {
    expect(coverLabel("Thin", 2)).toBe("Thin depth (2 needed)");
    expect(coverLabel("Covered", 2)).toBe("Strong depth (2 needed)");
    expect(coverLabel("None", 2)).toBe("No depth");
  });

  it("says why a slot is empty", () => {
    expect(slotEmptyText()).toBe("Nobody rated 15+ here");
  });

  it("tells a slot FM leaves empty from one nobody can play", () => {
    const one = { starter: null, depth: [{ uid: 1 }] } as never;
    const nobody = { starter: null, depth: [] } as never;
    const filled = { starter: { uid: 1 }, depth: [{ uid: 1 }] } as never;
    expect(notPicked(one, "mine")).toBe(true);
    expect(notPicked(one, "best")).toBe(false);
    expect(notPicked(nobody, "mine")).toBe(false);
    expect(notPicked(filled, "mine")).toBe(false);
    expect(NOT_PICKED_TEXT).toBe("Not picked");
  });

  it("knows when FM has no XI picked at all", () => {
    const empty = { selection: "mine" as const, has_picked_xi: false, slots: [{ starter: null }, { starter: null }] };
    expect(noXiPicked(empty)).toBe(true);
    expect(noXiPicked({ ...empty, selection: "best" })).toBe(false);
    expect(noXiPicked({ ...empty, has_picked_xi: true })).toBe(false);
    expect(noXiPicked({ ...empty, slots: [{ starter: null }, { starter: { uid: 1 } as never }] })).toBe(false);
    expect(noXiPicked({ ...empty, slots: [] })).toBe(false);
    expect(NO_XI_TEXT).toBe("No XI picked in FM");
  });
});

describe("keepSlot", () => {
  const slots = [
    { index: 0, position: "GK" },
    { index: 1, position: "DC" },
    { index: 2, position: "DC" },
    { index: 3, position: "ST" },
  ];
  it("keeps the same position when the shape changes", () => {
    expect(keepSlot(slots, "ST")).toBe(3);
  });
  it("takes the first slot of a position used twice", () => {
    expect(keepSlot(slots, "DC")).toBe(1);
  });
  it("starts at the first slot when the position is not in the shape", () => {
    expect(keepSlot(slots, "AMC")).toBe(0);
    expect(keepSlot(slots, null)).toBe(0);
  });
});

describe("depthRows", () => {
  const rows = Array.from({ length: 9 }, (_, i) => i);
  it("shows the first few", () => {
    expect(DEPTH_SHOWN).toBe(5);
    expect(depthRows(rows, false)).toEqual([0, 1, 2, 3, 4]);
  });
  it("shows everyone when asked", () => {
    expect(depthRows(rows, true)).toEqual(rows);
  });
  it("leaves a short list alone", () => {
    expect(depthRows([1, 2], false)).toEqual([1, 2]);
  });
});

describe("squad depth team pills", () => {
  const sample = [
    { uid: 1, first_team: true, team_type: 0 },
    { uid: 2, first_team: false, team_type: 11 },
    { uid: 3, first_team: false, team_type: 3 },
    { uid: 4, first_team: false, team_type: 36 },
    { uid: 5, first_team: false, team_type: 10 },
  ];

  it("maps team_type to readable names with first_team fallback", () => {
    expect(depthEntryTeamLabel({ first_team: true, team_type: 0 })).toBe("First team");
    expect(depthEntryTeamLabel({ first_team: false, team_type: 3 })).toBe("B team");
    expect(depthEntryTeamLabel({ first_team: false, team_type: 10 })).toBe("U21");
    expect(depthEntryTeamLabel({ first_team: false, team_type: 11 })).toBe("U19");
    expect(depthEntryTeamLabel({ first_team: false, team_type: null })).toBe("Youth / B team");
  });

  it("groups and orders only the teams present in the depth list", () => {
    expect(depthTeamGroups(sample)).toEqual([
      { label: "First team", count: 1 },
      { label: "B team", count: 1 },
      { label: "U21", count: 1 },
      { label: "U19", count: 2 },
    ]);
  });

  it("filters by selected teams and falls back to all when none match", () => {
    expect(filterDepthByTeams(sample, []).map((x) => x.uid)).toEqual([1, 2, 3, 4, 5]);
    expect(filterDepthByTeams(sample, ["First team", "U21"]).map((x) => x.uid)).toEqual([1, 5]);
    expect(filterDepthByTeams(sample, ["U19"]).map((x) => x.uid)).toEqual([2, 4]);
    expect(filterDepthByTeams(sample, ["U18"]).map((x) => x.uid)).toEqual([1, 2, 3, 4, 5]);
    expect(toggleDepthTeam(["First team"], "U21")).toEqual(["First team", "U21"]);
    expect(toggleDepthTeam(["First team", "U21"], "First team")).toEqual(["U21"]);
  });

  it("filters squad depth by contract ending window, transfer listed, and loan listed", () => {
    const entries = [
      { uid: 1, contract_expires: "2026-12-01", transfer_listed: true, listed_for_loan: false },
      { uid: 2, contract_expires: "2027-06-30", transfer_listed: false, listed_for_loan: true },
      { uid: 3, contract_expires: "2029-06-30", transfer_listed: false, listed_for_loan: false },
    ];
    expect(filterDepthByStatus(entries, NO_DEPTH_STATUS, "2026-07-20").map((x) => x.uid)).toEqual([1, 2, 3]);
    expect(
      filterDepthByStatus(entries, { ...NO_DEPTH_STATUS, contract_ending: true, contract_ending_months: 6 }, "2026-07-20").map((x) => x.uid),
    ).toEqual([1]);
    expect(
      filterDepthByStatus(entries, { ...NO_DEPTH_STATUS, contract_ending: true, contract_ending_months: 12 }, "2026-07-20").map((x) => x.uid),
    ).toEqual([1, 2]);
    expect(filterDepthByStatus(entries, { ...NO_DEPTH_STATUS, transfer_listed: true }, "2026-07-20").map((x) => x.uid)).toEqual([1]);
    expect(filterDepthByStatus(entries, { ...NO_DEPTH_STATUS, loan_listed: true }, "2026-07-20").map((x) => x.uid)).toEqual([2]);
    expect(
      filterDepthByStatus(entries, { ...NO_DEPTH_STATUS, transfer_listed: true, loan_listed: true }, "2026-07-20").map((x) => x.uid),
    ).toEqual([1, 2]);
  });
});

describe("tacticSourceText", () => {
  it("explains that the tactic is read live from the game", () => {
    expect(tacticSourceText({ from_game: true, saved_at: null })).toContain("unsaved changes included");
    expect(tacticSourceText({ from_game: false, saved_at: null })).toContain("unsaved changes included");
    expect(tacticSourceText(null)).toBe("");
  });
});

describe("savedLabel", () => {
  it("says when the save was written, in the viewer's time zone", () => {
    expect(savedLabel("2026-11-19T09:23:44Z", "UTC")).toBe("Saved 19 Nov, 09:23");
    expect(savedLabel("2026-11-19T09:23:44Z", "Asia/Kolkata")).toBe("Saved 19 Nov, 14:53");
  });
  it("says nothing it does not know", () => {
    expect(savedLabel(null)).toBe("");
    expect(savedLabel("whenever")).toBe("");
  });
});

describe("the Now | At PA view", () => {
  it("offers current ability first, then forecast and potential", () => {
    expect(SQUAD_VIEWS.map((v) => v.value)).toEqual(["now", "forecast", "pa"]);
    expect(SQUAD_VIEWS.map((v) => v.label)).toEqual(["CA", "Forecast", "PA"]);
  });
  it("names the score column for what it shows", () => {
    expect(scoreHeading(false)).toBe("Score");
    expect(scoreHeading(true)).toBe("Score at PA");
  });
});

describe("every position on the pitch", () => {
  const view = {
    slots: [
      { index: 0, position: "GK" },
      { index: 1, position: "ST" },
    ],
    other_positions: [{ position: "AMC" }, { position: "DM" }],
  };
  it("resolves a slot, or an unused position that is still unused", () => {
    expect(resolvePick(view, { index: 1, position: "ST", other: false })).toEqual({ kind: "slot", index: 1 });
    expect(resolvePick(view, { index: 0, position: "AMC", other: true })).toEqual({ kind: "other", position: "AMC" });
  });
  it("falls back to the slot when the position has since entered the formation", () => {
    const next = { slots: [{ index: 0, position: "GK" }, { index: 1, position: "AMC" }], other_positions: [{ position: "ST" }] };
    expect(resolvePick(next, { index: 0, position: "AMC", other: true })).toEqual({ kind: "slot", index: 1 });
  });
  it("follows a slot whose position has left the formation to its dim spot", () => {
    const next = { slots: [{ index: 0, position: "GK" }, { index: 1, position: "ST" }], other_positions: [{ position: "AMC" }] };
    expect(resolvePick(next, { index: 1, position: "AMC", other: false })).toEqual({ kind: "other", position: "AMC" });
  });
  it("falls back to the first slot when nothing matches", () => {
    expect(resolvePick(view, { index: 5, position: "DR", other: false })).toEqual({ kind: "slot", index: 0 });
    expect(resolvePick(view, { index: 0, position: null, other: true })).toEqual({ kind: "slot", index: 0 });
  });

  const entry = (uid: number, role: string, score: number) => ({ uid, name: `P ${uid}`, short_name: `P${uid}`, role, score }) as never;
  it("scores a slot's targets in the starter's role against his score", () => {
    const slot = { index: 0, position: "ST", starter: entry(1, "Poacher", 15.5) } as unknown as SlotPick;
    expect(slotTarget(slot)).toEqual({ position: "ST", role: "Poacher", bar: 15.5, who: "P1" });
    expect(targetHint(slotTarget(slot), false)).toContain("above P1 in his role (Poacher), judged today");
  });
  it("scores an unused position's targets in each one's best role against our best there", () => {
    const o = { position: "AMC", depth: [entry(2, "Shadow Striker", 16.2), entry(3, "Advanced Playmaker", 15.1)] } as unknown as OtherPosition;
    expect(otherTarget(o)).toEqual({ position: "AMC", role: null, bar: 16.2, who: "P2" });
    expect(targetHint(otherTarget(o), true)).toBe("Players elsewhere rated 15+ at AMC who score above P2, your best here (16.2), each in his best role there, judged at PA.");
  });
  it("scores a picked role against the club's best in it", () => {
    const rows = [entry(7, "Poacher", 15.9), entry(8, "Poacher", 15.0)] as never[];
    const t = roleTarget("ST", "Poacher", rows);
    expect(t).toEqual({ position: "ST", role: "Poacher", bar: 15.9, who: "P7", picked: true });
    expect(targetHint(t, false)).toBe("Players elsewhere rated 15+ at ST who score above P7 (15.9), your best here as Poacher, judged today.");
    const none = roleTarget("ST", "Poacher", []);
    expect(none.bar).toBeNull();
    expect(targetHint(none, true)).toContain("Your club has no player rated 15+ at ST to beat as Poacher.");
  });
  it("has no bar when the club has nobody there", () => {
    const empty = otherTarget({ position: "WBL", depth: [] });
    expect(empty).toEqual({ position: "WBL", role: null, bar: null, who: null });
    expect(targetHint(empty, false)).toContain("Your club has no player to beat here.");
    expect(slotTarget({ index: 0, position: "DC", starter: null } as unknown as SlotPick).bar).toBeNull();
  });
  it("scores an empty slot of the user's XI against the club's best there, in the slot's role", () => {
    const slot = { index: 0, position: "ST", role: "Centre Forward", starter: null, depth: [entry(4, "Centre Forward", 17.3), entry(5, "Centre Forward", 15.8)] } as unknown as SlotPick;
    const t = slotTarget(slot);
    expect(t).toEqual({ position: "ST", role: "Centre Forward", bar: 17.3, who: "P4", picked: true });
    expect(targetHint(t, false)).toBe("Players elsewhere rated 15+ at ST who score above P4 (17.3), your best here as Centre Forward, judged today.");
  });
});

describe("filters on the targets", () => {
  it("reads an age from a box", () => {
    expect(ageFromText("21")).toEqual({ age: 21 });
    expect(ageFromText(" 30 ")).toEqual({ age: 30 });
    expect(ageFromText("")).toEqual({ age: null });
    for (const bad of ["x", "12", "61", "21.5"]) expect("err" in ageFromText(bad)).toBe(true);
  });
  it("knows when a filter is on", () => {
    expect(filtersActive(NO_FILTERS)).toBe(false);
    expect(filtersActive({ ...NO_FILTERS, max_age: 23 })).toBe(true);
    expect(filtersActive({ ...NO_FILTERS, transfer_listed: true })).toBe(true);
    expect(filtersActive({ ...NO_FILTERS, loan_listed: true })).toBe(true);
  });
  it("accepts only what it saved itself", () => {
    expect(isTargetFilters(NO_FILTERS)).toBe(true);
    expect(isTargetFilters({ ...NO_FILTERS, min_age: "x" })).toBe(false);
    expect(isTargetFilters({ ...NO_FILTERS, contract_ending_months: 9 })).toBe(false);
    expect(isTargetFilters(null)).toBe(false);
    expect(isTargetFilters({ min_age: null })).toBe(false);
  });
  it("accepts only ages the boxes could have saved", () => {
    expect(isTargetFilters({ ...NO_FILTERS, min_age: 14, max_age: 60 })).toBe(true);
    expect(isTargetFilters({ ...NO_FILTERS, min_age: 21, max_age: 21 })).toBe(true);
    expect(isTargetFilters({ ...NO_FILTERS, min_age: 5 })).toBe(false);
    expect(isTargetFilters({ ...NO_FILTERS, max_age: 99 })).toBe(false);
    expect(isTargetFilters({ ...NO_FILTERS, min_age: 25, max_age: 20 })).toBe(false);
  });
  it("blames the filters for an empty list only when someone would show without them", () => {
    const any: Target = { position: "GK", role: null, roles: [], bar: 15.9, who: "Rose" };
    const base = { filtered: false, target: any, realistic: false };
    const nng = "No-Nonsense Goalkeeper";
    expect(emptyTargetsText({ ...base, filtered: true })).toBe("Nobody matches these filters.");
    expect(emptyTargetsText(base)).toBe("No one elsewhere is better than Rose here.");
    expect(emptyTargetsText({ ...base, realistic: true })).toBe("No one within your limits is better than Rose.");
    expect(emptyTargetsText({ ...base, target: { ...any, role: nng, roles: [nng] } })).toBe(
      "No one elsewhere is better than Rose in his role (No-Nonsense Goalkeeper).",
    );
    expect(emptyTargetsText({ ...base, target: { ...any, role: nng, roles: [nng], picked: true } })).toBe(
      "No one elsewhere is better than Rose as No-Nonsense Goalkeeper.",
    );
    expect(emptyTargetsText({ ...base, target: { ...any, roles: [nng, "Goalkeeper"] } })).toBe("No one elsewhere is better than Rose in these roles.");
    expect(emptyTargetsText({ ...base, target: { ...any, who: null } })).toBe("No one elsewhere is better than your best at GK.");
    expect(emptyTargetsText({ ...base, target: { ...any, bar: null } })).toBe("Nobody elsewhere is rated 15+ here.");
    expect(emptyTargetsText({ ...base, target: { ...any, bar: null }, realistic: true })).toBe("Nobody within your limits is rated 15+ here.");
  });
  it("offers wonderkids, contract ending, transfer listed, loan listed and fit only", () => {
    expect(FILTER_TOGGLES.map((t) => t.label)).toEqual(["Wonderkids", "Contract ending", "Transfer listed", "Loan listed", "Fit only"]);
  });
});

describe("better options", () => {
  const gbp: MoneySetting = { ...DEFAULT_MONEY, currency: "GBP", period: "week", rates: { ...DEFAULT_MONEY.rates, GBP: 1, EUR: 2 } };
  const eur: MoneySetting = { ...gbp, currency: "EUR" };

  it("offers the best anywhere first, then what is realistic", () => {
    expect(OPTION_MODES.map((m) => m.value)).toEqual(["anywhere", "realistic"]);
    expect(OPTION_MODES.map((m) => m.label)).toEqual(["Best available", "Realistic"]);
  });

  it("reads a limit typed in the chosen currency as pounds", () => {
    expect(limitFromText("5m", "value", gbp)).toEqual({ pounds: 5_000_000 });
    expect(limitFromText("10M", "value", eur)).toEqual({ pounds: 5_000_000 });
    expect(limitFromText("200k", "wage", gbp)).toEqual({ pounds: 200_000 });
    expect(limitFromText("130k", "wage", { ...gbp, period: "month" })).toEqual({ pounds: 30_000 });
    expect(limitFromText("5.2m", "wage", { ...gbp, period: "year" })).toEqual({ pounds: 100_000 });
    // Value limits are unaffected by wage period.
    expect(limitFromText("5m", "value", { ...gbp, period: "year" })).toEqual({ pounds: 5_000_000 });
  });

  it("treats an empty box as no limit and a bad one as an error", () => {
    expect(limitFromText("", "value", gbp)).toEqual({ pounds: null });
    expect(limitFromText("  ", "wage", gbp)).toEqual({ pounds: null });
    const bad = limitFromText("lots", "value", gbp);
    expect("err" in bad && bad.err).toContain("500K or 5M");
  });

  it("writes a limit back the way the user types it", () => {
    expect(limitText(5_000_000, "value", gbp)).toBe("5M");
    expect(limitText(5_000_000, "value", eur)).toBe("10M");
    expect(limitText(null, "value", gbp)).toBe("");
    expect(limitFromText(limitText(26_000_000, "value", eur), "value", eur)).toEqual({ pounds: 26_000_000 });
  });

  it("shows a limit as exactly as the search uses it, not rounded to FM's short form", () => {
    // FM shows 26.4M as "26M"; a box saying "up to 26M" let a 26.3M player through
    expect(limitText(26_400_000, "value", gbp)).toBe("26.4M");
    expect(limitText(26_430_000, "value", gbp)).toBe("26.43M");
    expect(limitText(259_841, "value", gbp)).toBe("259.84K");
    expect(limitText(950, "wage", gbp)).toBe("950");
    expect(limitAmount(999_999)).toBe("1M");
    expect(limitAmount(1_250_000_000)).toBe("1.25B");
    expect(limitAmount(-5_000_000)).toBe("-5M");
    // what the box shows reads back as (about) the same limit
    expect(limitFromText(limitText(26_430_000, "value", gbp), "value", gbp)).toEqual({ pounds: 26_430_000 });
  });

  it("says so when the club's budget could not be read and no value limit is set", () => {
    expect(unreadBudgetNote(true, { value: null, wage: 900_000 })).toMatch(/Couldn't read your club's budget/);
    expect(unreadBudgetNote(true, { value: 5_000_000, wage: null })).toBeNull(); // a limit typed by the user
    expect(unreadBudgetNote(false, { value: null, wage: null })).toBeNull(); // read, but the club has no money
  });

  it("starts from the club's balance and its top wage", () => {
    expect(suggestedLimits(26_000_000, 1_200_000)).toEqual({ value: 26_000_000, wage: 1_200_000 });
    expect(suggestedLimits(-5, null)).toEqual({ value: null, wage: null });
    expect(suggestedLimits(null, 900_000)).toEqual({ value: null, wage: 900_000 });
  });

  it("shows how far above the starter a player is", () => {
    expect(gapLabel(16.5, 15.8)).toBe("+0.7");
    expect(gapLabel(16.75, 15)).toBe("+1.75");
    expect(gapLabel(16, null)).toBe("");
  });

  it("lists fifteen targets and links the rest to Players", () => {
    expect(TARGETS_SHOWN).toBe(15);
  });

  it("builds the Players filters for a slot", () => {
    const l = { value: 26_000_000, wage: 345_000 };
    expect(targetFilters("DC", false, l)).toEqual([{ field: "pos.DC", op: "gte", value: 15 }]);
    expect(targetFilters("AMR", true, l)).toEqual([
      { field: "pos.AMR", op: "gte", value: 15 },
      { field: "value_max_or_null", op: "lte", value: 26_000_000 },
      { field: "wage_max_or_null", op: "lte", value: 345_000 },
    ]);
    expect(targetFilters("GK", true, { value: null, wage: 345_000 })).toEqual([
      { field: "pos.GK", op: "gte", value: 15 },
      { field: "wage_max_or_null", op: "lte", value: 345_000 },
    ]);
  });

  it("adds role score, column, age, wonderkid, and listing filters for See all in Players", () => {
    const l = { value: 26_000_000, wage: 345_000 };
    expect(
      targetPlayersAsk(
        { position: "ST", role: "Poacher", bar: 17.44 },
        true,
        l,
        { min_age: 18, max_age: 24, contract_ending: false, contract_ending_months: 12, transfer_listed: true, loan_listed: true, wonderkid: true, fit_only: false },
        false,
      ),
    ).toEqual({
      filters: [
        { field: "pos.ST", op: "gte", value: 15 },
        { field: "value_max_or_null", op: "lte", value: 26_000_000 },
        { field: "wage_max_or_null", op: "lte", value: 345_000 },
        { field: "role.ST.Poacher", op: "gte", value: 17.44 },
        { field: "age", op: "gte", value: 18 },
        { field: "age", op: "lte", value: 20 },
        { field: "pa", op: "gte", value: 150 },
        { field: "listing", op: "in", value: ["transfer", "loan", "both"] },
      ],
      columns: ["role.ST.Poacher"],
    });

    expect(
      targetPlayersAsk(
        { position: "DC", role: "Ball-Playing Centre-Back", bar: 18.2 },
        false,
        l,
        { ...NO_FILTERS, contract_ending: true, contract_ending_months: 6, transfer_listed: true },
        true,
        { club_uid: 868, is_women: false, game_date: "2026-07-20" },
      ),
    ).toEqual({
      filters: [
        { field: "pos.DC", op: "gte", value: 15 },
        { field: "club_uid", op: "ne", value: 868 },
        { field: "female", op: "eq", value: false },
        { field: "role_pa.DC.Ball-Playing Centre-Back", op: "gte", value: 18.2 },
        { field: "expires", op: "between", value: ["2026-07-20", "2027-01-20"] },
        { field: "listing", op: "in", value: ["transfer", "both"] },
      ],
      columns: ["role_pa.DC.Ball-Playing Centre-Back"],
    });

    expect(
      targetPlayersAsk(
        { position: "ST", role: "Poacher", bar: 16.5 },
        false,
        l,
        { ...NO_FILTERS, loan_listed: true },
        false,
        { club_uid: 868, is_women: false, game_date: "2026-07-20" },
        true,
      ),
    ).toEqual({
      filters: [
        { field: "pos.ST", op: "gte", value: 15 },
        { field: "club_uid", op: "ne", value: 868 },
        { field: "female", op: "eq", value: false },
        { field: "role_forecast.ST.Poacher", op: "gte", value: 16.5 },
        { field: "listing", op: "in", value: ["loan", "both"] },
      ],
      columns: ["role_forecast.ST.Poacher"],
    });
  });

  it("forwards fit_only as an injury filter", () => {
    const ask = targetPlayersAsk(
      { position: "ST", role: "Poacher", bar: 16 },
      false,
      { value: null, wage: null },
      { ...NO_FILTERS, fit_only: true },
      false,
    );
    expect(ask.filters).toContainEqual({ field: "injury", op: "in", value: ["returning", "fit"] });
  });

  it("sorts Squad Depth rows by each column with nulls last", () => {
    const row = (uid: number, score: number, age: number | null, ability: number, contract_expires: string | null) =>
      ({ uid, score, age, ability, value: null, wage: null, contract_expires }) as unknown as DepthEntry;
    const rows = [row(1, 15.0, 28, 140, "2028-06-30"), row(2, 17.5, 20, 155, null), row(3, 16.0, null, 150, "2027-06-30")];
    expect(sortDepth(rows, "score", true).map((r) => r.uid)).toEqual([2, 3, 1]);
    expect(sortDepth(rows, "age", false).map((r) => r.uid)).toEqual([2, 1, 3]);
    expect(sortDepth(rows, "contract", false).map((r) => r.uid)).toEqual([3, 1, 2]);
    expect(sortDepth(rows, "ability", true).map((r) => r.uid)).toEqual([2, 3, 1]);
  });

  it("keeps the limits per club", () => {
    expect(limitsKey(100)).toBe("squad.limits.100");
    expect(limitsKey(100)).not.toBe(limitsKey(101));
  });
});

describe("shortRoleName", () => {
  it("abbreviates multi-word roles to initials and single-word roles to 3 letters", () => {
    expect(shortRoleName("Ball-Playing Goalkeeper")).toBe("BPG");
    expect(shortRoleName("Box-to-Box Midfielder")).toBe("BBM");
    expect(shortRoleName("Inside Forward")).toBe("IF");
    expect(shortRoleName("Deep-Lying Playmaker")).toBe("DLP");
    expect(shortRoleName("Poacher")).toBe("POA");
    expect(shortRoleName("Winger")).toBe("WIN");
  });
});

describe("multi-role transfer targets", () => {
  it("toggles roles on and off, returning empty for any role", () => {
    expect(toggleRole([], "Poacher")).toEqual(["Poacher"]);
    expect(toggleRole(["Poacher"], "Target Forward")).toEqual(["Poacher", "Target Forward"]);
    expect(toggleRole(["Poacher", "Target Forward"], "Poacher")).toEqual(["Target Forward"]);
    expect(toggleRole(["Target Forward"], "Target Forward")).toEqual([]);
  });

  it("describes 2 and 3+ selected roles in targetHint", () => {
    expect(
      targetHint({ position: "ST", role: null, roles: ["Poacher", "Target Forward"], bar: 16.8, who: "Isak" }, false),
    ).toBe("Players elsewhere rated 15+ at ST who score above Isak (16.8) in Poacher or Target Forward, judged today.");
    expect(
      targetHint(
        { position: "ST", role: null, roles: ["Poacher", "Target Forward", "Centre Forward"], bar: 16.8, who: "Isak" },
        true,
      ),
    ).toBe("Players elsewhere rated 15+ at ST who score above Isak (16.8) in 3 selected roles, judged at PA.");
    expect(
      targetHint({ position: "ST", role: null, roles: ["Poacher", "Target Forward"], bar: null, who: null }, false),
    ).toBe("Players elsewhere rated 15+ at ST, best of Poacher or Target Forward, judged today. Your club has no player to beat here.");
  });

  it("adds OR role filter and all selected role columns in targetPlayersAsk", () => {
    const ask = targetPlayersAsk(
      { position: "ST", role: null, roles: ["Poacher", "Target Forward"], bar: 16.5 },
      false,
      { value: null, wage: null },
      NO_FILTERS,
      false,
      { club_uid: 868, is_women: false, game_date: "2026-07-20" },
    );
    expect(ask.filters).toEqual([
      { field: "pos.ST", op: "gte", value: 15 },
      { field: "club_uid", op: "ne", value: 868 },
      { field: "female", op: "eq", value: false },
      { field: "role_any.ST.Poacher|Target Forward", op: "gte", value: 16.5 },
    ]);
    expect(ask.columns).toEqual(["role.ST.Poacher", "role.ST.Target Forward"]);

    const anyAsk = targetPlayersAsk(
      { position: "ST", role: null, roles: [], bar: 16.5 },
      false,
      { value: null, wage: null },
      NO_FILTERS,
      true,
      { club_uid: 868, is_women: false, game_date: "2026-07-20" },
    );
    expect(anyAsk.filters).toContainEqual({ field: "role_any_pa.ST", op: "gte", value: 16.5 });
    expect(anyAsk.columns).toBeUndefined();
  });
});

describe("players out on loan in the depth", () => {
  const row = (uid: number, extra: Record<string, unknown> = {}) => ({
    uid,
    first_team: true,
    team_type: 0,
    contract_expires: "2030-06-30",
    transfer_listed: false,
    listed_for_loan: false,
    on_loan_at: null as string | null,
    loan_until: null as string | null,
    score: 20 - uid,
    short_name: "P" + uid,
    ...extra,
  });
  const depth = [
    row(1),
    row(2, { on_loan_at: "Luton Town", loan_until: "2027-06-30" }),
    row(3, { first_team: false, team_type: 10 }),
    row(4, { on_loan_at: "Genk", loan_until: null, transfer_listed: true }),
  ];

  it("hides loanees unless asked, keeping the ranked order", () => {
    expect(filterDepth(depth, [], NO_DEPTH_STATUS).map((e) => e.uid)).toEqual([1, 3]);
    expect(filterDepth(depth, [], { ...NO_DEPTH_STATUS, on_loan: true }).map((e) => e.uid)).toEqual([1, 2, 3, 4]);
    expect(filterDepth(depth, ["U21"], { ...NO_DEPTH_STATUS, on_loan: true }).map((e) => e.uid)).toEqual([2, 3, 4]);
    expect(filterDepth(depth, [], { ...NO_DEPTH_STATUS, on_loan: true, transfer_listed: true }).map((e) => e.uid)).toEqual([4]);
  });

  it("leaves loanees out of the team pills and the bar to beat", () => {
    expect(depthTeamGroups(depth)).toEqual([
      { label: "First team", count: 1 },
      { label: "U21", count: 1 },
    ]);
    expect(awayCount(depth)).toBe(2);
    expect(bestAtHome([depth[1], depth[0]])?.uid).toBe(1);
  });

  it("says where a loanee is and when he is back", () => {
    expect(awayText(depth[1])).toBe("At Luton Town");
    expect(awayText(depth[3])).toBe("At Genk");
  });
});

describe("awayTitle", () => {
  it("gives the full day a loanee is back", () => {
    expect(awayTitle({ loan_until: "2027-05-31" })).toBe("Out on loan until 31 May 2027: not counted as cover");
    expect(awayTitle({ loan_until: null })).toBe("Out on loan: not counted as cover");
  });
});

describe("loanedInText", () => {
  it("names the club a player loaned in belongs to, the date in the tooltip", () => {
    expect(loanedInText({ loaned_from: "F.C. Barcelona" })).toBe("On loan from F.C. Barcelona");
    expect(loanedInText({ loaned_from: "" })).toBe("On loan");
    expect(loanedInText({ loaned_from: null })).toBeNull();
    expect(loanedInTitle({ loan_until: "2027-06-30" })).toBe("Loan until 30 Jun 2027");
  });
});

describe("noClubScanButton", () => {
  it("offers a scan when the game can be read", () => {
    expect(noClubScanButton({ running: false }, true)).toEqual({ label: "Scan again", disabled: false });
    expect(noClubScanButton(null, true)).toEqual({ label: "Scan again", disabled: false });
  });
  it("is disabled while a scan runs, or when the game cannot be read", () => {
    expect(noClubScanButton({ running: true }, true)).toEqual({ label: "Scanning…", disabled: true });
    expect(noClubScanButton({ running: false }, false)).toEqual({ label: "Scan again", disabled: true });
  });
});
