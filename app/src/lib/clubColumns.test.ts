import { describe, expect, it } from "vitest";
import { CLUB_COLUMNS, CLUB_DEFAULT_SORT, clubTableWidth } from "./clubColumns";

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

  it("start the numbers with the biggest and add up to the table width", () => {
    expect(CLUB_COLUMNS.filter((c) => c.numeric).every((c) => c.firstDesc)).toBe(true);
    expect(clubTableWidth()).toBe(CLUB_COLUMNS.reduce((n, c) => n + c.width, 0));
  });
});
