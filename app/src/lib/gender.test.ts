import { describe, expect, it } from "vitest";
import { isGender, withGender } from "./gender";

const pa = { field: "pa", op: "gte", value: 150 } as const;

describe("global gender", () => {
  it("adds nothing for both", () => {
    expect(withGender([pa], "both")).toEqual([pa]);
  });
  it("adds a gender condition for male or female", () => {
    expect(withGender([pa], "male")).toEqual([pa, { field: "female", op: "eq", value: false }]);
    expect(withGender([], "female")).toEqual([{ field: "female", op: "eq", value: true }]);
  });
  it("drops a leftover gender filter so the global setting decides", () => {
    const old = { field: "female", op: "eq", value: true } as const;
    expect(withGender([pa, old], "male")).toEqual([pa, { field: "female", op: "eq", value: false }]);
    expect(withGender([old], "both")).toEqual([]);
  });
  it("recognises only the three choices", () => {
    expect(isGender("male")).toBe(true);
    expect(isGender("other")).toBe(false);
    expect(isGender(null)).toBe(false);
  });
});
