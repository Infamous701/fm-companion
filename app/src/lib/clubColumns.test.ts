import { describe, expect, it } from "vitest";
import { CLUB_COLUMNS, CLUB_DEFAULT_SORT, DEFAULT_CLUB_SHOWN, isShownList } from "./clubColumns";

describe("the club list's columns", () => {
  it("have unique keys and positive widths, the club first", () => {
    const keys = CLUB_COLUMNS.map((c) => c.key);
    expect(new Set(keys).size).toBe(keys.length);
    expect(keys[0]).toBe("name");
    expect(CLUB_COLUMNS.every((c) => c.width > 0 && c.label !== "")).toBe(true);
  });

  it("sort by a column that is shown, best known first by default", () => {
    expect(CLUB_COLUMNS.map((c) => c.key)).toContain(CLUB_DEFAULT_SORT.field);
    expect(CLUB_DEFAULT_SORT).toEqual({ field: "reputation", desc: true });
  });

  it("start the numbers with the biggest, except age (youngest first)", () => {
    expect(CLUB_COLUMNS.filter((c) => c.numeric && c.key !== "first_team_avg_age").every((c) => c.firstDesc)).toBe(true);
    // the facility levels show words but sort by their number, best first
    expect(["training_facilities", "youth_facilities", "academy_coaching", "youth_recruitment"].every((k) => CLUB_COLUMNS.find((c) => c.key === k)?.firstDesc)).toBe(true);
    expect(CLUB_COLUMNS.find((c) => c.key === "first_team_avg_age")?.firstDesc).toBeFalsy();
  });
});

describe("the shown columns", () => {
  it("are the club and its first team by default, the details only when added", () => {
    expect(DEFAULT_CLUB_SHOWN).toEqual(["name", "nation", "division", "reputation", "reputation_level", "first_team_players", "first_team_avg_ca", "first_team_avg_pa", "first_team_avg_age", "head_coach"]);
    expect(DEFAULT_CLUB_SHOWN).not.toContain("balance");
    expect(DEFAULT_CLUB_SHOWN.every((k) => CLUB_COLUMNS.some((c) => c.key === k))).toBe(true);
  });

  it("accept only a list of strings as a saved choice", () => {
    expect(isShownList(["name"])).toBe(true);
    expect(isShownList("name")).toBe(false);
    expect(isShownList([1])).toBe(false);
  });
});
