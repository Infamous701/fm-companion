import { describe, expect, it } from "vitest";
import { clampPage, pageCount, pageForKey, pageWindow, stepProfile } from "./paging";

const key = (k: string, mods: Partial<{ ctrlKey: boolean; altKey: boolean; metaKey: boolean }> = {}) => ({
  key: k,
  ctrlKey: false,
  altKey: false,
  metaKey: false,
  ...mods,
});

describe("page counts", () => {
  it("rounds up and always has a page", () => {
    expect(pageCount(0, 50)).toBe(1);
    expect(pageCount(50, 50)).toBe(1);
    expect(pageCount(51, 50)).toBe(2);
    expect(pageCount(8214, 100)).toBe(83);
  });
  it("keeps a page number inside the list", () => {
    expect(clampPage(-3, 10)).toBe(0);
    expect(clampPage(99, 10)).toBe(9);
    expect(clampPage(4.7, 10)).toBe(4);
    expect(clampPage(5, 0)).toBe(0);
  });
});

describe("page buttons", () => {
  it("shows every page when there are few", () => {
    expect(pageWindow(0, 1)).toEqual([0]);
    expect(pageWindow(2, 5)).toEqual([0, 1, 2, 3, 4]);
  });
  it("leaves out long runs", () => {
    expect(pageWindow(99, 200)).toEqual([0, 1, "gap", 98, 99, 100, "gap", 198, 199]);
    expect(pageWindow(20, 40)).toEqual([0, 1, "gap", 19, 20, 21, "gap", 38, 39]);
    expect(pageWindow(0, 40)).toEqual([0, 1, "gap", 38, 39]);
    expect(pageWindow(39, 40)).toEqual([0, 1, "gap", 38, 39]);
  });
  it("shows a single page rather than a gap that hides only one", () => {
    expect(pageWindow(4, 40)).toEqual([0, 1, 2, 3, 4, 5, "gap", 38, 39]);
    expect(pageWindow(35, 40)).toEqual([0, 1, "gap", 34, 35, 36, 37, 38, 39]);
  });
});

describe("keyboard paging", () => {
  it("steps with [ and ], and stops at the ends", () => {
    expect(pageForKey(key("]"), 3, 10)).toBe(4);
    expect(pageForKey(key("["), 3, 10)).toBe(2);
    expect(pageForKey(key("["), 0, 10)).toBe(0);
    expect(pageForKey(key("]"), 9, 10)).toBe(9);
  });
  it("goes to the first and last page with Ctrl+Home and Ctrl+End", () => {
    expect(pageForKey(key("Home", { ctrlKey: true }), 5, 10)).toBe(0);
    expect(pageForKey(key("End", { ctrlKey: true }), 5, 10)).toBe(9);
  });
  it("ignores everything else", () => {
    expect(pageForKey(key("Home"), 5, 10)).toBeNull();
    expect(pageForKey(key("a"), 5, 10)).toBeNull();
    expect(pageForKey(key("]", { altKey: true }), 5, 10)).toBeNull();
    expect(pageForKey(key("]", { ctrlKey: true }), 5, 10)).toBeNull();
  });
});

describe("profile arrows", () => {
  it("moves within the page", () => {
    expect(stepProfile(1, 3, 50, 0, 4)).toEqual({ kind: "row", index: 4 });
    expect(stepProfile(-1, 3, 50, 0, 4)).toEqual({ kind: "row", index: 2 });
  });
  it("continues onto the next page at the end of a page", () => {
    expect(stepProfile(1, 49, 50, 0, 4)).toEqual({ kind: "page", page: 1, open: "first" });
  });
  it("continues onto the previous page at the start of a page", () => {
    expect(stepProfile(-1, 0, 50, 2, 4)).toEqual({ kind: "page", page: 1, open: "last" });
  });
  it("stops at the first and the last player", () => {
    expect(stepProfile(-1, 0, 50, 0, 4)).toBeNull();
    expect(stepProfile(1, 49, 50, 3, 4)).toBeNull();
    expect(stepProfile(1, 9, 10, 0, 1)).toBeNull();
  });
  it("does nothing for a player who is not on this page", () => {
    expect(stepProfile(1, -1, 50, 1, 4)).toBeNull();
    expect(stepProfile(1, 0, 0, 0, 1)).toBeNull();
  });
});
