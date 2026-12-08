import { describe, expect, it } from "vitest";
import type { FieldDef } from "../bindings";
import { PLAYER_GROUPS } from "./groups";
import { clubSets, playerSets, setState, staffSets, toggleSet, type ColumnSet } from "./columnSets";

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
  const sets = playerSets([...allDefs, ...["adaptability", "ambition"].map((p) => ({ ...def(`personality.${p}`), group: "Personality" }))]);
  const keysOf = (label: string) => sets.find((s) => s.label === label)?.keys ?? [];
  it("are Technical, Set Pieces, Mental, Physical, Goalkeeping, Personality and position ratings", () => {
    expect(sets.map((s) => s.label)).toEqual([
      "Technical", "Set Pieces", "Mental", "Physical", "Goalkeeping", "Personality", "Position ratings",
    ]);
  });
  it("hold FM's attributes for each group, as attribute columns", () => {
    expect(keysOf("Technical")).toContain("attr.finishing");
    expect(keysOf("Physical")).toContain("attr.pace");
    expect(keysOf("Goalkeeping")).toContain("attr.reflexes");
  });
  it("take the set pieces out of Technical, into their own set", () => {
    expect(keysOf("Set Pieces")).toEqual(["attr.corners", "attr.free_kicks", "attr.long_throws", "attr.penalty_taking"]);
    for (const k of keysOf("Set Pieces")) expect(keysOf("Technical")).not.toContain(k);
    expect(keysOf("Technical")).toHaveLength(group("Technical").length - 4);
  });
  it("add passing, first touch and technique to Goalkeeping", () => {
    expect(keysOf("Goalkeeping")).toEqual([...group("Goalkeeping"), "passing", "first_touch", "technique"].map((k) => `attr.${k}`));
    // they stay in Technical too: a set is the same for every player
    expect(keysOf("Technical")).toEqual(expect.arrayContaining(["attr.passing", "attr.first_touch", "attr.technique"]));
  });
  it("hold the personality values the database has", () => {
    expect(keysOf("Personality")).toEqual(["personality.adaptability", "personality.ambition"]);
  });
  it("hold the position ratings the database has", () => {
    expect(keysOf("Position ratings")).toEqual(["pos.GK", "pos.ST", "pos.DC"]);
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

describe("staff column sets", () => {
  it("follows the staff filter panel's order (Personality before Medical), without the hidden group", () => {
    const defs = [def("attr.coaching_attacking"), def("attr.authority"), def("attr.physiotherapy"), def("attr.business"), { ...def("personality.ambition"), group: "Personality" }];
    const sets = staffSets(defs);
    expect(sets.map((s) => s.label)).toEqual(["Coaching", "Mental", "Personality", "Medical"]);
    expect(sets[0].keys).toEqual(["attr.coaching_attacking"]);
  });
});

describe("club column sets", () => {
  const club = (key: string, group: string): FieldDef => ({ key, label: key, group, kind: "number" });
  it("are the first team's figures, the facility levels and the money, as the club field list groups them", () => {
    const defs = [
      club("name", "Club"),
      club("reputation", "Club"),
      club("first_team_players", "Squad"),
      club("first_team_avg_ca", "Squad"),
      club("balance", "Finances"),
      club("transfer_available", "Finances"),
      club("transfer_budget", "Finances"),
      club("wage_budget", "Finances"),
      club("wage_payroll", "Finances"),
      club("training_facilities", "Facilities"),
      club("youth_facilities", "Facilities"),
    ];
    const sets = clubSets(defs);
    expect(sets.map((s) => s.label)).toEqual(["Squad", "Facilities", "Finances"]);
    expect(sets[0].keys).toEqual(["first_team_players", "first_team_avg_ca"]);
    expect(sets[1].keys).toEqual(["training_facilities", "youth_facilities"]);
    expect(sets[2].keys).toEqual(["balance", "transfer_available", "transfer_budget", "wage_budget", "wage_payroll"]);
  });
  it("leave out a group the database has no fields for", () => {
    expect(clubSets([club("first_team_players", "Squad")]).map((s) => s.label)).toEqual(["Squad"]);
    expect(clubSets([])).toEqual([]);
  });
});
