import { describe, expect, it } from "vitest";
import type { FieldDef, Shortlist } from "../bindings";
import {
  defaultList,
  defaultListName,
  listIdOf,
  listKey,
  listNameProblem,
  membership,
  nextShortlistId,
  resolveListName,
  starAction,
  starTitle,
  usesShortlist,
  withNewExtras,
} from "./shortlist";

const list = (id: number, name: string, is_default = false): Shortlist => ({ id, name, players: 0, staff: 0, gone: 0, created_at: "2026-11-17 10:00:00", is_default });
// the default list comes first, as the database returns them
const LISTS = [list(3, "Shortlist", true), list(7, "January targets"), list(9, "Goalkeepers")];
const listDef = (id: number, label: string): FieldDef => ({ key: `list.${id}`, label, group: "Shortlists", kind: "bool" });
const DEFS: FieldDef[] = [
  { key: "ca", label: "Current ability", group: "Ability", kind: "number" },
  { key: "shortlisted", label: "On a shortlist", group: "Shortlist", kind: "bool" },
  listDef(3, "Shortlist"),
  listDef(7, "January targets"),
  listDef(8, "Jan backups"),
  listDef(9, "Goalkeepers"),
];

describe("list fields", () => {
  it("names a list by its id, and reads the id back", () => {
    expect(listKey(12)).toBe("list.12");
    expect(listIdOf("list.12")).toBe(12);
    for (const bad of ["shortlisted", "list.", "list.x", "list.0", "list.-1", "list.1.5", "lists.3"]) expect(listIdOf(bad)).toBeNull();
  });

  it("says whether filters need reading again after a star or note changes", () => {
    expect(usesShortlist([{ field: "ca", op: "gte", value: 150 }])).toBe(false);
    expect(usesShortlist([{ field: "shortlisted", op: "eq", value: true }])).toBe(true);
    expect(usesShortlist([{ field: "list.7", op: "eq", value: false }])).toBe(true);
    expect(usesShortlist([{ field: "note", op: "contains", value: "loan" }])).toBe(true);
  });
});

describe("membership", () => {
  it("lists each person's lists, oldest list first, each once", () => {
    const m = membership([
      { uid: 5, list: 9, added_at: "2026-11-17 10:00:00" },
      { uid: 2, list: 7, added_at: "2026-11-17 10:00:00" },
      { uid: 5, list: 3, added_at: "2026-11-17 10:00:00" },
      { uid: 5, list: 3, added_at: "2026-11-17 10:00:00" },
    ]);
    expect(m.get(5)).toEqual([3, 9]);
    expect(m.get(2)).toEqual([7]);
    expect(m.get(1)).toBeUndefined();
  });
});

describe("the star", () => {
  it("adds someone on no list to the default list, removes someone on only that, and opens the menu for anyone else", () => {
    expect(starAction([], 3)).toBe("add");
    expect(starAction([3], 3)).toBe("remove");
    expect(starAction([7], 3)).toBe("menu");
    expect(starAction([3, 7], 3)).toBe("menu");
    expect(starAction([], null)).toBe("add");
    expect(starAction([3], null)).toBe("menu");
  });

  it("finds the default list, wherever it is in the list", () => {
    expect(defaultList(LISTS)?.id).toBe(3);
    expect(defaultList([list(7, "January targets"), list(9, "Goalkeepers", true)])?.id).toBe(9);
    // before the lists are read, or if none is flagged, the first
    expect(defaultList([list(7, "January targets")])?.id).toBe(7);
    expect(defaultList([])).toBeNull();
  });

  it("says what a click does and which lists the person is on, the default list first", () => {
    expect(defaultListName(LISTS)).toBe("Shortlist");
    expect(defaultListName([])).toBe("Shortlist");
    expect(defaultListName([list(7, "January targets"), list(9, "Goalkeepers", true)])).toBe("Goalkeepers");
    expect(starTitle([], LISTS)).toBe("Add to Shortlist. Right-click to choose a list.");
    expect(starTitle([], LISTS, true)).toBe("Add to Shortlist (S). Right-click to choose a list.");
    expect(starTitle([], [list(7, "Targets", true)])).toBe("Add to Targets. Right-click to choose a list.");
    expect(starTitle([3], LISTS)).toBe("On Shortlist. Click to remove. Right-click to choose lists.");
    expect(starTitle([3], LISTS, true)).toBe("On Shortlist. Click to remove (S). Right-click to choose lists.");
    expect(starTitle([9, 3], LISTS)).toBe("On Shortlist, Goalkeepers. Click to choose lists.");
    expect(starTitle([7], LISTS)).toBe("On January targets. Click to choose lists.");
    // a list deleted a moment ago is left out
    expect(starTitle([42], LISTS)).toBe("On a shortlist. Click to choose lists.");
  });
});

describe("list names", () => {
  it("refuses an empty, too long or already used name (ignoring case), but not a list's own", () => {
    expect(listNameProblem("  ", LISTS)).toBe("A list needs a name.");
    expect(listNameProblem("x".repeat(61), LISTS)).toBe("A list name can be at most 60 characters.");
    expect(listNameProblem("x".repeat(60), LISTS)).toBeNull();
    expect(listNameProblem(" goalkeepers ", LISTS)).toBe("There is already a list called goalkeepers.");
    expect(listNameProblem("GOALKEEPERS", LISTS, 9)).toBeNull();
    expect(listNameProblem("Wonderkids", LISTS)).toBeNull();
  });

  it("finds the list a typed name means: exact, or the only one it starts", () => {
    const key = (w: string) => {
      const r = resolveListName(w, DEFS);
      return "def" in r ? r.def.key : r.error;
    };
    expect(key("shortlist")).toBe("list.3");
    expect(key("january")).toBe("list.7");
    expect(key("January targets")).toBe("list.7");
    expect(key("januarytargets")).toBe("list.7");
    expect(key("gk")).toBe('there is no shortlist called "gk"');
    expect(key("goal")).toBe("list.9");
    expect(key("jan")).toBe('"jan" could be January targets, Jan backups');
    expect(key("")).toBe('there is no shortlist called ""');
    expect(resolveListName("x", DEFS.slice(0, 2))).toEqual({ error: "there are no shortlists yet" });
  });
});

describe("a scoped table's extra columns", () => {
  it("adds a new default extra column to a saved layout once, and never brings back one that was hidden", () => {
    const saved = ["name", "age", "note"];
    // "added" is new: it joins the saved columns; "note" is already there
    expect(withNewExtras(saved, ["added", "note"], [])).toEqual(["name", "age", "note", "added"]);
    // both were offered before (and "added" hidden since): the saved layout stands
    expect(withNewExtras(saved, ["added", "note"], ["added", "note"])).toEqual(saved);
    // a layout that was never saved starts with the defaults, which already hold the extras
    expect(withNewExtras(["name", "added", "note"], ["added", "note"], [])).toEqual(["name", "added", "note"]);
    expect(withNewExtras(saved, [], [])).toEqual(saved);
  });
});

describe("lists panel keyboard navigation", () => {
  it("moves between All shortlisted (null) and list ids on arrow, Home, and End keys", () => {
    const ids = [3, 7, 9];
    expect(nextShortlistId(ids, null, "ArrowDown")).toBe(3);
    expect(nextShortlistId(ids, 3, "ArrowDown")).toBe(7);
    expect(nextShortlistId(ids, 9, "ArrowDown")).toBe(9);
    expect(nextShortlistId(ids, 7, "ArrowUp")).toBe(3);
    expect(nextShortlistId(ids, 3, "ArrowUp")).toBeNull();
    expect(nextShortlistId(ids, null, "ArrowUp")).toBeNull();
    expect(nextShortlistId(ids, 7, "Home")).toBeNull();
    expect(nextShortlistId(ids, null, "End")).toBe(9);
    expect(nextShortlistId(ids, 3, "Enter")).toBeUndefined();
  });
});
