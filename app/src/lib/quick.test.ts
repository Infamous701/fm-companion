import { describe, expect, it } from "vitest";
import type { Filter } from "../bindings";
import { DEFAULT_MONEY, formatMoney, type MoneySetting } from "./money";
import {
  activeContractWindow,
  activeGrowthThreshold,
  activeRisingStaffGap,
  addMonths,
  CLUB_QUICK_FILTERS,
  isActive,
  isAvailable,
  niceMoneyPounds,
  QUICK_FILTERS,
  setContractEndingWindow,
  setGrowthThreshold,
  setRisingStaffGap,
  STAFF_QUICK_FILTERS,
  toggleQuick,
  type QuickContext,
} from "./quick";

const q = (id: string) => QUICK_FILTERS.find((x) => x.id === id)!;
const TODAY: QuickContext = { today: "2030-06-21", myClubUid: 100 };
const NO_CLUB: QuickContext = { today: "2030-06-21", myClubUid: null };

describe("quick filters", () => {
  it("add months, clamping to the end of a short month", () => {
    expect(addMonths("2030-06-21", 12)).toBe("2031-06-21");
    expect(addMonths("2030-11-30", 3)).toBe("2031-02-28");
    expect(addMonths("2028-01-31", 1)).toBe("2028-02-29");
    expect(addMonths("2030-01-15", -2)).toBe("2029-11-15");
    expect(addMonths("garbage", 1)).toBe("garbage");
  });

  it("are the eight the panel offers, in order", () => {
    expect(QUICK_FILTERS.map((x) => x.label)).toEqual([
      "My team",
      "Exclude my team",
      "Wonderkids",
      "High growth",
      "Free agents",
      "Contract ending",
      "Transfer listed",
      "Listed for loan",
    ]);
    expect(q("exclude-my-team").filters(TODAY)).toEqual([{ field: "club_uid", op: "ne", value: 100 }]);
    expect(q("contract-ending").filters(TODAY)).toEqual([
      { field: "expires", op: "between", value: ["2030-06-21", "2031-06-21"] },
    ]);
    expect(q("contract-ending").filters({ today: "", myClubUid: 100 })).toBeNull();
    expect(isAvailable(q("contract-ending"), { today: "", myClubUid: 100 })).toBe(false);
    expect(isAvailable(q("young"), { today: "", myClubUid: null })).toBe(true);
    expect(isAvailable(q("free"), { today: "", myClubUid: null })).toBe(true);
    expect(isAvailable(q("listed"), { today: "", myClubUid: null })).toBe(true);
    expect(q("young").filters(TODAY)).toEqual([
      { field: "age", op: "lte", value: 20 },
      { field: "pa", op: "gte", value: 150 },
    ]);
  });

  it("turn on and off, leaving other filters alone", () => {
    const other: Filter = { field: "ca", op: "gte", value: 150 };
    const on = toggleQuick(q("free"), TODAY, [other]);
    expect(on).toEqual([other, { field: "has_contract", op: "eq", value: false }]);
    expect(isActive(q("free"), TODAY, on)).toBe(true);
    expect(toggleQuick(q("free"), TODAY, on)).toEqual([other]);
  });

  it("replace a filter on the same field and condition instead of duplicating it", () => {
    const mine: Filter = { field: "age", op: "lte", value: 19 };
    const on = toggleQuick(q("young"), TODAY, [mine]);
    expect(on.filter((f) => f.field === "age")).toEqual([{ field: "age", op: "lte", value: 20 }]);
    expect(on).toHaveLength(2);
  });

  it("are active only when all of their filters are present", () => {
    expect(isActive(q("young"), TODAY, [{ field: "age", op: "lte", value: 20 }])).toBe(false);
    expect(isActive(q("young"), TODAY, q("young").filters(TODAY)!)).toBe(true);
  });

  it("supports 6m, 1y, and 2y contract-ending windows and toggles them off cleanly", () => {
    const on12 = toggleQuick(q("contract-ending"), TODAY, []);
    expect(activeContractWindow(TODAY, on12)).toBe(12);
    expect(isActive(q("contract-ending"), TODAY, on12)).toBe(true);

    const on6 = setContractEndingWindow(TODAY, 6, on12);
    expect(on6).toEqual([{ field: "expires", op: "between", value: ["2030-06-21", "2030-12-21"] }]);
    expect(activeContractWindow(TODAY, on6)).toBe(6);
    expect(isActive(q("contract-ending"), TODAY, on6)).toBe(true);

    const on24 = setContractEndingWindow(TODAY, 24, on6);
    expect(on24).toEqual([{ field: "expires", op: "between", value: ["2030-06-21", "2032-06-21"] }]);
    expect(activeContractWindow(TODAY, on24)).toBe(24);
    expect(isActive(q("contract-ending"), TODAY, on24)).toBe(true);

    // Clicking Contract ending while 2y is active turns it off
    expect(toggleQuick(q("contract-ending"), TODAY, on24)).toEqual([]);
    // Turning it back on with remembered 6m window applies 6m directly
    const backOn6 = toggleQuick(q("contract-ending"), TODAY, [], 6);
    expect(activeContractWindow(TODAY, backOn6)).toBe(6);
  });

  it("supports +15, +20, +30, and +40 high-growth thresholds and toggles off cleanly", () => {
    const on20 = toggleQuick(q("high-growth"), TODAY, []);
    expect(on20).toEqual([{ field: "forecast_growth", op: "gte", value: 20 }]);
    expect(activeGrowthThreshold(on20)).toBe(20);
    expect(isActive(q("high-growth"), TODAY, on20)).toBe(true);

    const on40 = setGrowthThreshold(40, on20);
    expect(on40).toEqual([{ field: "forecast_growth", op: "gte", value: 40 }]);
    expect(activeGrowthThreshold(on40)).toBe(40);
    expect(isActive(q("high-growth"), TODAY, on40)).toBe(true);

    expect(toggleQuick(q("high-growth"), TODAY, on40)).toEqual([]);
    const backOn15 = toggleQuick(q("high-growth"), TODAY, [], 12, 15);
    expect(activeGrowthThreshold(backOn15)).toBe(15);
  });

  it("stacks Transfer listed and Listed for loan together (OR) and unstacks individually", () => {
    const transfer = toggleQuick(q("listed"), TODAY, []);
    expect(transfer).toEqual([{ field: "listing", op: "in", value: ["transfer", "both"] }]);
    expect(isActive(q("listed"), TODAY, transfer)).toBe(true);
    expect(isActive(q("loan"), TODAY, transfer)).toBe(false);

    const both = toggleQuick(q("loan"), TODAY, transfer);
    expect(both).toEqual([{ field: "listing", op: "in", value: ["transfer", "loan", "both"] }]);
    expect(isActive(q("listed"), TODAY, both)).toBe(true);
    expect(isActive(q("loan"), TODAY, both)).toBe(true);

    const loanOnly = toggleQuick(q("listed"), TODAY, both);
    expect(loanOnly).toEqual([{ field: "listing", op: "in", value: ["loan", "both"] }]);
    expect(isActive(q("listed"), TODAY, loanOnly)).toBe(false);
    expect(isActive(q("loan"), TODAY, loanOnly)).toBe(true);

    expect(toggleQuick(q("loan"), TODAY, loanOnly)).toEqual([]);
  });

  it("offers the eight staff quick filters including rising staff, coach mentals, youth specialist, and top scouts", () => {
    expect(STAFF_QUICK_FILTERS.map((x) => x.label)).toEqual([
      "My team",
      "Exclude my team",
      "Rising staff",
      "Free agents",
      "Contract ending",
      "Elite coach mentals",
      "Youth specialist",
      "Top scouts",
    ]);
    const sq = (id: string) => STAFF_QUICK_FILTERS.find((x) => x.id === id)!;
    const rising20 = toggleQuick(sq("rising-staff"), TODAY, []);
    expect(rising20).toEqual([
      { field: "age", op: "lte", value: 44 },
      { field: "pa", op: "gte", value: 140 },
      { field: "pa_gap", op: "gte", value: 20 },
    ]);
    expect(activeRisingStaffGap(rising20)).toBe(20);
    expect(isActive(sq("rising-staff"), TODAY, rising20)).toBe(true);
    const rising40 = setRisingStaffGap(40, rising20);
    expect(activeRisingStaffGap(rising40)).toBe(40);
    expect(toggleQuick(sq("rising-staff"), TODAY, rising40)).toEqual([]);
    const mentals = toggleQuick(sq("staff-mentals"), TODAY, []);
    expect(mentals).toEqual([
      { field: "attr.determination", op: "gte", value: 15 },
      { field: "attr.motivating", op: "gte", value: 15 },
      { field: "attr.authority", op: "gte", value: 15 },
    ]);
    expect(isActive(sq("staff-mentals"), TODAY, mentals)).toBe(true);
    expect(sq("staff-youth").filters(TODAY)).toEqual([
      { field: "attr.working_with_youngsters", op: "gte", value: 15 },
      { field: "personality.professionalism", op: "gte", value: 15 },
    ]);
    expect(sq("staff-scouts").filters(TODAY)).toEqual([
      { field: "attr.judging_player_ability", op: "gte", value: 15 },
      { field: "attr.judging_player_potential", op: "gte", value: 15 },
    ]);
  });

  it("offers club quick filters for vacant managers, youth factories, loan destinations, debt, and cash rich", () => {
    expect(CLUB_QUICK_FILTERS.map((x) => x.label)).toEqual([
      "Vacant manager",
      "Youth factories",
      "Loan destinations",
      "In debt",
      "Cash rich",
    ]);
    const cq = (id: string) => CLUB_QUICK_FILTERS.find((x) => x.id === id)!;
    const vacant = toggleQuick(cq("club-vacant"), TODAY, []);
    expect(vacant).toEqual([
      { field: "has_head_coach", op: "eq", value: false },
      { field: "first_team_players", op: "gte", value: 15 },
    ]);
    expect(isActive(cq("club-vacant"), TODAY, vacant)).toBe(true);
    expect(toggleQuick(cq("club-vacant"), TODAY, vacant)).toEqual([]);
    expect(cq("club-youth").filters(TODAY)).toEqual([
      { field: "youth_recruitment", op: "gte", value: 15 },
      { field: "academy_coaching", op: "gte", value: 14 },
      { field: "youth_facilities", op: "gte", value: 14 },
    ]);
    expect(cq("club-loan").filters(TODAY)).toEqual([
      { field: "training_facilities", op: "gte", value: 16 },
      { field: "professional_status", op: "eq", value: 1 },
    ]);
    expect(cq("club-debt").filters(TODAY)).toEqual([{ field: "balance", op: "lte", value: -1 }]);
    const eurRich = cq("club-rich").filters({ ...TODAY, money: DEFAULT_MONEY })!;
    expect(eurRich).toEqual([{ field: "balance", op: "gte", value: niceMoneyPounds(50_000_000, DEFAULT_MONEY) }]);
    expect(formatMoney(eurRich[0].value as number, DEFAULT_MONEY)).toBe("€50M");
    const gbp: MoneySetting = { ...DEFAULT_MONEY, currency: "GBP" };
    expect(cq("club-rich").filters({ ...TODAY, money: gbp })).toEqual([{ field: "balance", op: "gte", value: 50_000_000 }]);
    const jpy: MoneySetting = { ...DEFAULT_MONEY, currency: "JPY" };
    expect(formatMoney(niceMoneyPounds(50_000_000, jpy), jpy)).toBe("¥10B");

    // In debt and Cash rich are mutually exclusive
    const debt = toggleQuick(cq("club-debt"), TODAY, []);
    const switchedToRich = toggleQuick(cq("club-rich"), TODAY, debt);
    expect(switchedToRich).toEqual(eurRich);
    expect(isActive(cq("club-debt"), TODAY, switchedToRich)).toBe(false);
    expect(isActive(cq("club-rich"), TODAY, switchedToRich)).toBe(true);
    const switchedToDebt = toggleQuick(cq("club-debt"), TODAY, switchedToRich);
    expect(switchedToDebt).toEqual([{ field: "balance", op: "lte", value: -1 }]);
  });

  it("makes My team and Exclude my team mutually exclusive", () => {
    const mine = toggleQuick(q("mine"), TODAY, []);
    const excluded = toggleQuick(q("exclude-my-team"), TODAY, mine);
    expect(excluded).toEqual([{ field: "club_uid", op: "ne", value: 100 }]);
    expect(isActive(q("mine"), TODAY, excluded)).toBe(false);
    expect(isActive(q("exclude-my-team"), TODAY, excluded)).toBe(true);
    const backToMine = toggleQuick(q("mine"), TODAY, excluded);
    expect(backToMine).toEqual([{ field: "club_uid", op: "eq", value: 100 }]);
  });
});

describe("my team", () => {
  it("is everyone under contract at the manager’s club", () => {
    expect(q("mine").filters(TODAY)).toEqual([{ field: "club_uid", op: "eq", value: 100 }]);
    expect(isAvailable(q("mine"), TODAY)).toBe(true);
  });
  it("cannot be used when the club is not known: never on, and clicking it changes nothing", () => {
    const other: Filter = { field: "ca", op: "gte", value: 100 };
    expect(isAvailable(q("mine"), NO_CLUB)).toBe(false);
    expect(q("mine").unavailable).toBeTruthy();
    expect(isActive(q("mine"), NO_CLUB, [{ field: "club_uid", op: "eq", value: 100 }])).toBe(false);
    expect(toggleQuick(q("mine"), NO_CLUB, [other])).toEqual([other]);
  });
  it("turns on and off like the others", () => {
    const on = toggleQuick(q("mine"), TODAY, []);
    expect(isActive(q("mine"), TODAY, on)).toBe(true);
    expect(toggleQuick(q("mine"), TODAY, on)).toEqual([]);
  });
  it("is another club once the save’s club changes", () => {
    const on = toggleQuick(q("mine"), TODAY, []);
    expect(isActive(q("mine"), { ...TODAY, myClubUid: 101 }, on)).toBe(false);
  });
});
