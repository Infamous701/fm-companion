import { describe, expect, it } from "vitest";
import type { FieldDef } from "../bindings";
import { PLAYER_GROUPS } from "./groups";
import { playerSets, setState, toggleSet, type ColumnSet } from "./columnSets";

const def = (key: string): FieldDef => ({ key, label: key, group: "G", kind: "number" });
const group = (title: string) => PLAYER_GROUPS.find((g) => g.title === title)!.keys;
const allDefs = [
  ...PLAYER_GROUPS.flatMap((g) => g.keys.map((k) => def(`attr.${k}`))),
  def("pos.GK"),
  def("pos.ST"),
  def("pos.DC"),
  def("ca"),
];

describe("the player sets", () => {
  const sets = playerSets(allDefs);
  it("are Technical, Mental, Physical, Goalkeeping and position ratings", () => {
    expect(sets.map((s) => s.label)).toEqual(["Technical", "Mental", "Physical", "Goalkeeping", "Position ratings"]);
  });
  it("hold FM's attributes for each group, as attribute columns", () => {
    expect(sets[0].keys).toEqual(group("Technical").map((k) => `attr.${k}`));
    expect(sets[2].keys).toContain("attr.pace");
    expect(sets[3].keys).toContain("attr.reflexes");
  });
  it("hold the position ratings the database has", () => {
    expect(sets[4].keys).toEqual(["pos.GK", "pos.ST", "pos.DC"]);
  });
  it("leave out fields the database does not have, and drop a set that ends up empty", () => {
    const few = playerSets([def("attr.pace"), def("attr.strength")]);
    expect(few.map((s) => s.label)).toEqual(["Physical"]);
    expect(few[0].keys).toEqual(["attr.pace", "attr.strength"]);
  });
});

describe("clicking a set", () => {
  const set: ColumnSet = { id: "p", label: "P", keys: ["attr.a", "attr.b", "attr.c"] };
  it("says how much of it is shown", () => {
    expect(setState(["name"], set)).toBe("none");
    expect(setState(["attr.b"], set)).toBe("some");
    expect(setState(["attr.c", "attr.a", "attr.b"], set)).toBe("all");
  });
  it("adds all of it when none or some is shown, after what is shown", () => {
    expect(toggleSet(["name", "ca"], set)).toEqual(["name", "ca", "attr.a", "attr.b", "attr.c"]);
    expect(toggleSet(["attr.b", "ca"], set)).toEqual(["attr.b", "ca", "attr.a", "attr.c"]);
  });
  it("takes all of it away when all is shown, and nothing else", () => {
    expect(toggleSet(["name", "attr.a", "ca", "attr.b", "attr.c"], set)).toEqual(["name", "ca"]);
  });
});
