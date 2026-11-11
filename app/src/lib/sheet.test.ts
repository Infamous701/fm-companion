import { describe, expect, it } from "vitest";
import type { FieldDef, Filter } from "../bindings";
import { DEFAULT_MONEY } from "./money";
import { boundValue, boxText, selectableFields, withBound, withOnly } from "./sheet";

const f = (field: string, op: Filter["op"], value: Filter["value"]): Filter => ({ field, op, value });

describe("filter sheet", () => {
  it("reads a min and a max box from gte, lte, between or an exact value", () => {
    const list = [f("age", "gte", 16), f("age", "lte", 21), f("ca", "between", [140, 160]), f("pa", "eq", 170)];
    expect([boundValue(list, "age", "min"), boundValue(list, "age", "max")]).toEqual([16, 21]);
    expect([boundValue(list, "ca", "min"), boundValue(list, "ca", "max")]).toEqual([140, 160]);
    expect([boundValue(list, "pa", "min"), boundValue(list, "pa", "max")]).toEqual([170, 170]);
    expect(boundValue(list, "wage", "min")).toBeUndefined();
  });

  it("sets a bound in place, adds a new one last, and clears one", () => {
    const list = [f("age", "gte", 16), f("pa", "gte", 150)];
    expect(withBound(list, "age", "min", 17)).toEqual([f("age", "gte", 17), f("pa", "gte", 150)]);
    expect(withBound(list, "age", "max", 21)).toEqual([f("age", "gte", 16), f("pa", "gte", 150), f("age", "lte", 21)]);
    expect(withBound(list, "age", "min", null)).toEqual([f("pa", "gte", 150)]);
    expect(withBound([], "age", "max", null)).toEqual([]);
  });

  it("splits a between or an exact value, so the other bound survives", () => {
    expect(withBound([f("ca", "between", [140, 160])], "ca", "max", 170)).toEqual([f("ca", "gte", 140), f("ca", "lte", 170)]);
    expect(withBound([f("ca", "between", [140, 160])], "ca", "min", null)).toEqual([f("ca", "lte", 160)]);
    expect(withBound([f("pa", "eq", 170)], "pa", "min", 160)).toEqual([f("pa", "gte", 160), f("pa", "lte", 170)]);
  });

  it("replaces every filter on a field with one, keeping its place", () => {
    const list = [f("club", "contains", "ars"), f("pa", "gte", 150), f("club", "ne", "Chelsea")];
    expect(withOnly(list, "club", f("club", "eq", "Arsenal"))).toEqual([f("club", "eq", "Arsenal"), f("pa", "gte", 150)]);
    expect(withOnly(list, "club", null)).toEqual([f("pa", "gte", 150)]);
    expect(withOnly([f("pa", "gte", 1)], "female", f("female", "eq", true))).toEqual([f("pa", "gte", 1), f("female", "eq", true)]);
  });

  it("shows money in the chosen currency, abbreviated", () => {
    const value: FieldDef = { key: "value", label: "Value", kind: "number", group: "g" };
    const age: FieldDef = { key: "age", label: "Age", kind: "number", group: "g" };
    expect(boxText(value, 4_347_826, DEFAULT_MONEY)).toBe("5M");
    expect(boxText(age, 21, DEFAULT_MONEY)).toBe("21");
    expect(boxText(age, undefined, DEFAULT_MONEY)).toBe("");
  });
});

describe("fields the sheet offers", () => {
  it("leaves out the foot columns that repeat the attributes of the same name", () => {
    const d = (key: string): FieldDef => ({ key, label: key, kind: "number", group: "g" });
    const keys = selectableFields([d("ca"), d("left_foot"), d("attr.left_foot"), d("right_foot"), d("attr.right_foot")]).map((x) => x.key);
    expect(keys).toEqual(["ca", "attr.left_foot", "attr.right_foot"]);
  });

  it("leaves out the sweeper rating, which no player has", () => {
    const d = (key: string): FieldDef => ({ key, label: key, kind: "number", group: "g" });
    expect(selectableFields([d("pos.GK"), d("pos.SW"), d("pos.ST")]).map((x) => x.key)).toEqual(["pos.GK", "pos.ST"]);
  });
});
