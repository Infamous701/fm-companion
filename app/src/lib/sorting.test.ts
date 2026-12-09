import { describe, expect, it } from "vitest";
import type { Sort } from "../bindings";
import { clickSort, MAX_SORTS, parseSavedSorts, querySorts, sortLevel, sortsOf, usableSorts } from "./sorting";

const asc = (field: string): Sort => ({ field, desc: false });
const desc = (field: string): Sort => ({ field, desc: true });

describe("a plain click on a heading", () => {
  it("sorts by that column alone, in its first direction", () => {
    expect(clickSort([desc("pa"), asc("age")], "club", false, false)).toEqual([asc("club")]);
    expect(clickSort([asc("age")], "ca", false, true)).toEqual([desc("ca")]);
  });
  it("turns the first sort around and keeps the others", () => {
    expect(clickSort([desc("pa"), asc("age")], "pa", false, true)).toEqual([asc("pa"), asc("age")]);
    expect(clickSort([asc("pa")], "pa", false, true)).toEqual([desc("pa")]);
  });
  it("replaces everything when the column is a later sort", () => {
    expect(clickSort([desc("pa"), asc("age")], "age", false, false)).toEqual([asc("age")]);
  });
});

describe("Shift+click on a heading", () => {
  it("adds the column as the next sort, in its first direction", () => {
    expect(clickSort([desc("pa")], "ca", true, true)).toEqual([desc("pa"), desc("ca")]);
    expect(clickSort([desc("pa"), desc("ca")], "age", true, false)).toEqual([desc("pa"), desc("ca"), asc("age")]);
  });
  it("puts a fourth column in the last place", () => {
    const full = [desc("pa"), desc("ca"), asc("age")];
    expect(full).toHaveLength(MAX_SORTS);
    expect(clickSort(full, "club", true, false)).toEqual([desc("pa"), desc("ca"), asc("club")]);
  });
  it("turns a column that is a sort around, then takes it out", () => {
    const list = [desc("pa"), desc("ca")];
    const turned = clickSort(list, "ca", true, true);
    expect(turned).toEqual([desc("pa"), asc("ca")]);
    expect(clickSort(turned, "ca", true, true)).toEqual([desc("pa")]);
  });
  it("lets the first sort go: the next one becomes the first", () => {
    expect(clickSort([asc("pa"), desc("ca")], "pa", true, true)).toEqual([desc("ca")]);
  });
  it("never leaves nothing: the only sort is turned back instead", () => {
    expect(clickSort([asc("pa")], "pa", true, true)).toEqual([desc("pa")]);
  });
  it("does not change the list it was given", () => {
    const list = [desc("pa")];
    clickSort(list, "ca", true, true);
    expect(list).toEqual([desc("pa")]);
  });
});

describe("a saved sort", () => {
  it("is read from a list", () => {
    expect(parseSavedSorts([desc("pa"), asc("age")])).toEqual([desc("pa"), asc("age")]);
  });
  it("is read from the single sort an older version saved", () => {
    expect(parseSavedSorts({ field: "ca", desc: true })).toEqual([desc("ca")]);
  });
  it("is cut to three", () => {
    expect(parseSavedSorts([desc("a"), desc("b"), desc("c"), desc("d")])).toHaveLength(3);
  });
  it("is nothing when it is not a sort, is empty, or names a column twice", () => {
    for (const bad of [null, undefined, "ca", 5, [], [{ field: "ca" }], [desc("ca"), asc("ca")]]) {
      expect(parseSavedSorts(bad)).toBeNull();
    }
  });
});

describe("sorts and queries", () => {
  it("send the first as sort and the rest as then_by", () => {
    expect(querySorts([desc("pa"), asc("age"), desc("ca")])).toEqual({ sort: desc("pa"), then_by: [asc("age"), desc("ca")] });
    expect(querySorts([])).toEqual({ sort: null, then_by: [] });
  });
  it("come back from a query or a view", () => {
    expect(sortsOf({ sort: desc("pa"), then_by: [asc("age")] })).toEqual([desc("pa"), asc("age")]);
    expect(sortsOf({ sort: desc("pa") })).toEqual([desc("pa")]);
    expect(sortsOf({ sort: null, then_by: [asc("age")] })).toEqual([]);
  });
  it("give a column's place in the sort", () => {
    expect(sortLevel([desc("pa"), asc("age")], "age")).toBe(2);
    expect(sortLevel([desc("pa")], "age")).toBe(0);
  });
});

describe("usableSorts", () => {
  const known = (f: string) => ["reputation", "name", "balance"].includes(f);
  const fallback = { field: "reputation", desc: true };
  it("keeps sorts on fields the list has", () => {
    expect(usableSorts([{ field: "balance", desc: false }, { field: "name", desc: false }], known, fallback)).toEqual([
      { field: "balance", desc: false },
      { field: "name", desc: false },
    ]);
  });
  it("drops a sort on a field this build does not have, keeping the rest", () => {
    expect(usableSorts([{ field: "transfer_available", desc: true }, { field: "name", desc: false }], known, fallback)).toEqual([
      { field: "name", desc: false },
    ]);
  });
  it("falls back to the default when nothing is left", () => {
    expect(usableSorts([{ field: "transfer_available", desc: true }], known, fallback)).toEqual([fallback]);
    expect(usableSorts([], known, fallback)).toEqual([fallback]);
  });
});
