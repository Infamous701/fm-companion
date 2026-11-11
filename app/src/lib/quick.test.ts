import { describe, expect, it } from "vitest";
import type { Filter } from "../bindings";
import { addMonths, isActive, QUICK_FILTERS, toggleQuick } from "./quick";

const q = (id: string) => QUICK_FILTERS.find((x) => x.id === id)!;
const TODAY = "2030-06-21";

describe("quick filters", () => {
  it("add months, clamping to the end of a short month", () => {
    expect(addMonths("2030-06-21", 12)).toBe("2031-06-21");
    expect(addMonths("2030-11-30", 3)).toBe("2031-02-28");
    expect(addMonths("2028-01-31", 1)).toBe("2028-02-29");
    expect(addMonths("2030-01-15", -2)).toBe("2029-11-15");
    expect(addMonths("garbage", 1)).toBe("garbage");
  });

  it("are the five the panel offers, in order", () => {
    expect(QUICK_FILTERS.map((x) => x.label)).toEqual(["Wonderkids", "Free agents", "Transfer listed", "Listed for loan", "Listed (either)"]);
    expect(q("young").filters(TODAY)).toEqual([
      { field: "age", op: "lte", value: 21 },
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
    expect(on.filter((f) => f.field === "age")).toEqual([{ field: "age", op: "lte", value: 21 }]);
    expect(on).toHaveLength(2);
  });

  it("are active only when all of their filters are present", () => {
    expect(isActive(q("young"), TODAY, [{ field: "age", op: "lte", value: 21 }])).toBe(false);
    expect(isActive(q("young"), TODAY, q("young").filters(TODAY))).toBe(true);
  });
});
