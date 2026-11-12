import { describe, expect, it } from "vitest";
import type { Filter, PresetDef, Sort } from "../bindings";
import { applyColumns, DEFAULT_SORT, isView, viewDef } from "./views";

const filter = (field: string, n: number): Filter => ({ field, op: "gte", value: n });
const sort: Sort = { field: "attr.pace", desc: true };

describe("making a view from the table", () => {
  it("keeps the shown columns in the table's order, hidden ones left out", () => {
    const v = viewDef([filter("ca", 100)], [sort], ["name", "ca", "attr.pace"], ["name", "age", "attr.pace", "club", "ca"]);
    expect(v.columns).toEqual(["name", "attr.pace", "ca"]);
    expect(v.filters).toEqual([filter("ca", 100)]);
    expect(v.sort).toEqual(sort);
  });
  it("always has Name first, even when the shown list lacks it", () => {
    expect(viewDef([], [sort], ["ca"], ["name", "ca"]).columns).toEqual(["name", "ca"]);
  });
  it("does not lose a shown column that is missing from the order", () => {
    expect(viewDef([], [sort], ["name", "ca", "x"], ["name", "ca"]).columns).toEqual(["name", "ca", "x"]);
  });
});

describe("applying a view's columns", () => {
  const known = new Set(["name", "age", "club", "ca", "attr.pace"]);
  const order = ["name", "age", "club", "ca", "pa", "attr.pace"];
  it("shows exactly the view's columns, first in its order, then the others in theirs", () => {
    const r = applyColumns(["name", "attr.pace", "ca"], order, known)!;
    expect(r.shown).toEqual(["name", "attr.pace", "ca"]);
    expect(r.order).toEqual(["name", "attr.pace", "ca", "age", "club", "pa"]);
  });
  it("drops a column the table no longer has, and repeats", () => {
    const r = applyColumns(["name", "attr.gone", "ca", "ca"], order, known)!;
    expect(r.shown).toEqual(["name", "ca"]);
  });
  it("puts Name first even when the view left it out", () => {
    expect(applyColumns(["ca", "age"], order, known)!.shown).toEqual(["name", "ca", "age"]);
  });
  it("leaves the table's columns alone for a view without any", () => {
    expect(applyColumns([], order, known)).toBeNull();
    expect(applyColumns(undefined, order, known)).toBeNull();
  });
});

describe("which view is showing", () => {
  const view: PresetDef = { filters: [filter("ca", 100)], sort, columns: ["name", "ca"] };
  it("is the one that matches on filters, sort and columns", () => {
    expect(isView(view, { ...view })).toBe(true);
  });
  it("is not it after a change to any of them", () => {
    expect(isView(view, { ...view, filters: [filter("ca", 120)] })).toBe(false);
    expect(isView(view, { ...view, sort: { field: "ca", desc: true } })).toBe(false);
    expect(isView(view, { ...view, columns: ["name", "ca", "age"] })).toBe(false);
  });
  it("ignores the columns of a view that has none, and treats no sort as the default", () => {
    const old: PresetDef = { filters: [], sort: null };
    expect(isView(old, { filters: [], sort: DEFAULT_SORT, columns: ["name", "age"] })).toBe(true);
    expect(isView(old, { filters: [filter("ca", 1)], sort: DEFAULT_SORT, columns: [] })).toBe(false);
  });
});

describe("views with several sorts", () => {
  const second: Sort = { field: "ca", desc: false };
  it("keep the first sort as sort and the others as then_by", () => {
    const v = viewDef([], [sort, second], ["name"], ["name"]);
    expect(v.sort).toEqual(sort);
    expect(v.then_by).toEqual([second]);
  });
  it("are the table's view only when every sort, in order, matches", () => {
    const view: PresetDef = { filters: [], sort, then_by: [second], columns: [] };
    expect(isView(view, { filters: [], sort, then_by: [second] })).toBe(true);
    expect(isView(view, { filters: [], sort })).toBe(false);
    expect(isView(view, { filters: [], sort: second, then_by: [sort] })).toBe(false);
    expect(isView(view, { filters: [], sort, then_by: [{ ...second, desc: true }] })).toBe(false);
  });
  it("are still matched by an older view with one sort", () => {
    const old: PresetDef = { filters: [], sort };
    expect(isView(old, viewDef([], [sort], ["name"], ["name"]))).toBe(true);
  });
});
