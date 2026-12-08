import { describe, expect, it } from "vitest";
import type { SeasonLine } from "../bindings";
import {
  GOALKEEPING_GROUP,
  OUTFIELD_GROUPS,
  averageRating,
  agesIn,
  agoLabel,
  canPer90,
  defaultAgo,
  groupsFor,
  isStatMode,
  kindLabel,
  minutesText,
  seasonLabel,
  statValue,
  totalOf,
  type StatDef,
} from "./seasonStats";

function line(over: Partial<SeasonLine> = {}): SeasonLine {
  return {
    season: 2030,
    ago: 0,
    calendar: false,
    kind: 1,
    club_uid: 1,
    club: "Aveley",
    starts: 3,
    subs: 0,
    goals: 0,
    assists: 0,
    player_of_match: 0,
    yellows: 0,
    reds: 0,
    rated_apps: 3,
    rating_sum: 207,
    fouls: 1,
    fouls_against: 0,
    detail: null,
    ...over,
  };
}

/** Pharrell Johnson's 2030/31 League Two line (the Performance screen, 2030-09-01). */
const johnson = line({
  detail: {
    minutes: 265,
    passes_attempted: 150,
    passes_completed: 127,
    key_headers: 7,
    interceptions: 11,
    headers_attempted: 12,
    headers_won: 12,
    clearances: 9,
    sprints: 1,
    distance: 269,
    progressive_passes: 16,
    possession_won: 41,
    possession_lost: 28,
    tackles_attempted: 1,
    tackles_won: 0,
  },
});

const def = (label: string): StatDef => [...OUTFIELD_GROUPS, GOALKEEPING_GROUP].flatMap((g) => g.stats).find((s) => s.label === label)!;

describe("season stats", () => {
  it("names seasons and kinds", () => {
    expect(seasonLabel(2030)).toBe("2030/31");
    expect(seasonLabel(2099)).toBe("2099/00");
    expect(seasonLabel(2031, true)).toBe("2031");
    expect([kindLabel(1), kindLabel(2), kindLabel(5)]).toEqual(["League", "Cups", "Other"]);
  });

  it("opens on this season once he has played in it, else last season", () => {
    const lines = [line({ season: 2029, ago: 1 }), line({ season: 2030 })];
    expect(agesIn(lines)).toEqual([0, 1]);
    expect(defaultAgo(lines)).toBe(0);
    expect(defaultAgo([line({ season: 2029, ago: 1 })])).toBe(1);
    expect(defaultAgo([])).toBeNull();
  });

  it("names each season by its league's calendar", () => {
    // March 2031: he left a Brazilian club (2031 this season, 2030 last) for an English one (2030/31 this season)
    const lines = [
      line({ season: 2031, calendar: true, club_uid: 2 }),
      line({ season: 2030, calendar: true, ago: 1, club_uid: 2 }),
      line({ season: 2030 }),
    ];
    expect(agoLabel(lines, 0)).toBe("2031 · 2030/31");
    expect(agoLabel(lines, 1)).toBe("2030");
    expect(agoLabel([line({ season: 2030 }), line({ season: 2030, kind: 2 })], 0)).toBe("2030/31");
  });

  it("averages ratings as the game does", () => {
    expect(averageRating({ rated_apps: 3, rating_sum: 207 })).toBe(6.9);
    expect(averageRating({ rated_apps: 47, rating_sum: 3317 })).toBe(7.06);
    expect(averageRating({ rated_apps: 0, rating_sum: 0 })).toBeNull();
  });

  it("matches the Performance screen per 90 minutes", () => {
    const { record } = totalOf([johnson]);
    expect(canPer90(record)).toBe(true);
    expect(statValue(def("Passes completed"), record, "per90").text).toBe("43.13");
    expect(statValue(def("Key headers"), record, "per90").text).toBe("2.38");
    expect(statValue(def("Progressive passes"), record, "per90").text).toBe("5.43");
    expect(statValue(def("Possession won"), record, "per90").text).toBe("13.92");
    expect(statValue(def("Possession lost"), record, "per90").text).toBe("9.51");
    expect(statValue(def("Distance"), record, "per90").text).toBe("0.9 km");
    expect(statValue(def("Fouls"), record, "per90").text).toBe("0.34");
    expect(statValue(def("Header success"), record, "per90").text).toBe("100%");
    expect(statValue(def("Tackle success"), record, "per90").text).toBe("0%");
    expect(statValue(def("Interceptions"), record, "total").text).toBe("11");
    expect(statValue(def("Distance"), record, "total").text).toBe("2.7 km");
  });

  it("shows totals when there are too few minutes for per 90", () => {
    const { record } = totalOf([line({ detail: { minutes: 12, key_passes: 2 } })]);
    expect(canPer90(record)).toBe(false);
    expect(statValue(def("Key passes"), record, "per90").text).toBe("2");
    expect(statValue(def("Cross completion"), record, "total").text).toBe("–");
  });

  it("adds every club's lines, detail only when all have it", () => {
    const a = line({ goals: 2, detail: { minutes: 300, xg: 140 } });
    const b = line({ club: "Rochdale", kind: 2, goals: 1, detail: { minutes: 90, xg: 35 } });
    const t = totalOf([a, b]);
    expect([t.record.goals, t.record.minutes, t.hasDetail]).toEqual([3, 390, true]);
    expect(statValue(def("xG"), t.record, "total").text).toBe("1.75");
    expect(totalOf([a, line()]).hasDetail).toBe(false);
    expect(totalOf([]).hasDetail).toBe(false);
  });

  /** Reggie Rose's 2030/31 League Two line: xG prevented -0.27 per 90 on the Performance screen. */
  it("works out a goalkeeper's saves and xG prevented", () => {
    const rose = line({ detail: { minutes: 270, goals_conceded: 3, clean_sheets: 2, saves_held: 13, saves_parried: 4, saves_tipped: 2, xgot_faced: 218 } });
    const { record } = totalOf([rose]);
    expect(groupsFor(record, "DC")[0].title).toBe("Goalkeeping");
    expect(groupsFor(record, "DC").map((g) => g.title)).toEqual(["Goalkeeping", "Possession and physical"]);
    expect(statValue(def("Saves"), record, "total").text).toBe("19");
    expect(statValue(def("Clean sheets"), record, "per90").text).toBe("2");
    expect(statValue(def("Save rate"), record, "total").text).toBe("86%");
    expect(statValue(def("xG prevented"), record, "per90").text).toBe("-0.27");
    expect(statValue(def("xG prevented"), record, "total").text).toBe("-0.82");
    expect(groupsFor(totalOf([johnson]).record, "DC")).toBe(OUTFIELD_GROUPS);
    expect(groupsFor({}, "GK")[0]).toBe(GOALKEEPING_GROUP);
  });

  it("formats minutes and checks the saved mode", () => {
    expect(minutesText(2975)).toBe("2,975 min");
    expect(minutesText(undefined)).toBe("–");
    expect([isStatMode("per90"), isStatMode("total"), isStatMode("x")]).toEqual([true, true, false]);
  });
});
