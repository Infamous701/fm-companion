import { describe, expect, it } from "vitest";
import { CLUB_COLUMNS, CLUB_DEFAULT_SORT, DEFAULT_CLUB_SHOWN, clubTableWidth, isShownList, shownClubColumns, toggleClubColumn } from "./clubColumns";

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

  it("start the numbers with the biggest, except age (youngest first), and add up to the table width", () => {
    expect(CLUB_COLUMNS.filter((c) => c.numeric && c.key !== "first_team_avg_age").every((c) => c.firstDesc)).toBe(true);
    // the facility levels show words but sort by their number, best first
    expect(["training_facilities", "youth_facilities", "academy_coaching", "youth_recruitment"].every((k) => CLUB_COLUMNS.find((c) => c.key === k)?.firstDesc)).toBe(true);
    expect(CLUB_COLUMNS.find((c) => c.key === "first_team_avg_age")?.firstDesc).toBeFalsy();
    expect(clubTableWidth()).toBe(CLUB_COLUMNS.reduce((n, c) => n + c.width, 0));
  });
});

describe("choosing the shown columns", () => {
  it("shows the club and its first team by default, the details only when ticked", () => {
    const keys = shownClubColumns(DEFAULT_CLUB_SHOWN).map((c) => c.key);
    expect(keys).toEqual(["name", "nation", "division", "reputation", "reputation_level", "first_team_players", "first_team_avg_ca", "first_team_avg_pa", "first_team_avg_age", "head_coach"]);
    expect(keys).not.toContain("balance");
    expect(DEFAULT_CLUB_SHOWN.every((k) => CLUB_COLUMNS.some((c) => c.key === k))).toBe(true);
  });

  it("keeps table order and always the name, ignoring unknown keys", () => {
    expect(shownClubColumns(["head_coach", "nope", "reputation"]).map((c) => c.key)).toEqual(["name", "reputation", "head_coach"]);
    expect(shownClubColumns(["balance", "nation"]).map((c) => c.key)).toEqual(["name", "nation", "balance"]);
    expect(shownClubColumns([]).map((c) => c.key)).toEqual(["name"]);
  });

  it("ticks and unticks a column, but never the name", () => {
    expect(toggleClubColumn(["name", "division"], "division")).toEqual(["name"]);
    expect(toggleClubColumn(["name"], "head_coach")).toEqual(["name", "head_coach"]);
    expect(toggleClubColumn(["name", "division"], "name")).toEqual(["name", "division"]);
  });

  it("accepts only a list of strings as a saved choice", () => {
    expect(isShownList(["name"])).toBe(true);
    expect(isShownList("name")).toBe(false);
    expect(isShownList([1])).toBe(false);
  });
});
