import { describe, expect, it } from "vitest";
import {
  clampWidth,
  dropBefore,
  isOrder,
  isWidths,
  MAX_WIDTH,
  MIN_WIDTH,
  moveBefore,
  normalizeOrder,
  shiftColumn,
  totalWidth,
  widthOf,
} from "./columns";

const ALL = ["name", "age", "club", "ca", "pa"];

describe("saved order", () => {
  it("is kept when it is complete", () => {
    expect(normalizeOrder(["name", "pa", "ca", "club", "age"], ALL)).toEqual(["name", "pa", "ca", "club", "age"]);
  });
  it("drops unknown and repeated columns", () => {
    expect(normalizeOrder(["name", "gone", "ca", "ca", "age", "club", "pa"], ALL)).toEqual(["name", "ca", "age", "club", "pa"]);
  });
  it("adds columns it did not know at the end", () => {
    expect(normalizeOrder(["name", "pa", "ca"], ALL)).toEqual(["name", "pa", "ca", "age", "club"]);
  });
  it("puts the pinned column first, and uses the default when nothing is saved", () => {
    expect(normalizeOrder(["ca", "name", "age"], ALL)).toEqual(["name", "ca", "age", "club", "pa"]);
    expect(normalizeOrder(null, ALL)).toEqual(ALL);
    expect(normalizeOrder([], ALL)).toEqual(ALL);
  });
});

describe("moving a column", () => {
  it("goes in front of another", () => {
    expect(moveBefore(ALL, "pa", "age")).toEqual(["name", "pa", "age", "club", "ca"]);
    expect(moveBefore(ALL, "age", "pa")).toEqual(["name", "club", "ca", "age", "pa"]);
  });
  it("goes to the end", () => {
    expect(moveBefore(ALL, "age", null)).toEqual(["name", "club", "ca", "pa", "age"]);
  });
  it("never moves the pinned column, and nothing goes in front of it", () => {
    expect(moveBefore(ALL, "name", "pa")).toEqual(ALL);
    expect(moveBefore(ALL, "pa", "name")).toEqual(["name", "pa", "age", "club", "ca"]);
  });
  it("leaves the order alone when nothing changes", () => {
    expect(moveBefore(ALL, "age", "age")).toBe(ALL);
    expect(moveBefore(ALL, "age", "club")).toBe(ALL);
    expect(moveBefore(ALL, "nothing", "club")).toBe(ALL);
  });
  it("shifts one place at a time and stops at the ends", () => {
    expect(shiftColumn(ALL, "club", -1)).toEqual(["name", "club", "age", "ca", "pa"]);
    expect(shiftColumn(ALL, "club", 1)).toEqual(["name", "age", "ca", "club", "pa"]);
    expect(shiftColumn(ALL, "age", -1)).toBe(ALL);
    expect(shiftColumn(ALL, "pa", 1)).toBe(ALL);
    expect(shiftColumn(ALL, "name", 1)).toBe(ALL);
  });
  it("turns a drop on a header's half into a position", () => {
    expect(dropBefore(ALL, "club", "before")).toBe("club");
    expect(dropBefore(ALL, "club", "after")).toBe("ca");
    expect(dropBefore(ALL, "pa", "after")).toBeNull();
  });
});

describe("widths", () => {
  it("are kept between the limits", () => {
    expect(clampWidth(10)).toBe(MIN_WIDTH);
    expect(clampWidth(5000)).toBe(MAX_WIDTH);
    expect(clampWidth(123.6)).toBe(124);
  });
  it("use the saved width, else the default, else a fallback", () => {
    expect(widthOf({ club: 300 }, "club")).toBe(300);
    expect(widthOf({}, "club")).toBeGreaterThan(MIN_WIDTH);
    expect(widthOf({}, "something_new")).toBeGreaterThanOrEqual(MIN_WIDTH);
  });
  it("add up", () => {
    expect(totalWidth(["a", "b"], { a: 100, b: 150 })).toBe(250);
  });
});

describe("saved layout shapes", () => {
  it("recognises its own", () => {
    expect(isOrder(["name", "age"])).toBe(true);
    expect(isOrder(["name", 3])).toBe(false);
    expect(isOrder(null)).toBe(false);
    expect(isWidths({ name: 200 })).toBe(true);
    expect(isWidths({ name: "wide" })).toBe(false);
    expect(isWidths([200])).toBe(false);
  });
});
