import { describe, expect, it } from "vitest";
import { STAFF_COLUMNS, STAFF_DEFAULT_SORT, staffTableWidth } from "./staffColumns";

describe("the staff list's columns", () => {
  it("have unique keys and positive widths, the name first", () => {
    const keys = STAFF_COLUMNS.map((c) => c.key);
    expect(new Set(keys).size).toBe(keys.length);
    expect(keys[0]).toBe("name");
    expect(STAFF_COLUMNS.every((c) => c.width > 0 && c.label !== "")).toBe(true);
  });

  it("sort by a column that is shown, best first by default", () => {
    expect(STAFF_COLUMNS.map((c) => c.key)).toContain(STAFF_DEFAULT_SORT.field);
    expect(STAFF_DEFAULT_SORT).toEqual({ field: "ca", desc: true });
  });

  it("start the numbers that matter with the biggest", () => {
    const first = (k: string) => STAFF_COLUMNS.find((c) => c.key === k)?.firstDesc;
    expect([first("ca"), first("pa"), first("wage")]).toEqual([true, true, true]);
    expect(first("name")).toBeUndefined();
  });

  it("show the gender after the age", () => {
    const keys = STAFF_COLUMNS.map((c) => c.key);
    expect(keys.indexOf("female")).toBe(keys.indexOf("age") + 1);
    expect(STAFF_COLUMNS.find((c) => c.key === "female")?.label).toBe("Gender");
  });

  it("show the preferred job after the contract job", () => {
    const keys = STAFF_COLUMNS.map((c) => c.key);
    expect(keys.indexOf("preferred_job")).toBe(keys.indexOf("job_type") + 1);
  });

  it("add up to the width the table needs", () => {
    expect(staffTableWidth()).toBe(STAFF_COLUMNS.reduce((n, c) => n + c.width, 0));
    expect(staffTableWidth([{ key: "a", label: "A", width: 10 }, { key: "b", label: "B", width: 5 }])).toBe(15);
  });
});
