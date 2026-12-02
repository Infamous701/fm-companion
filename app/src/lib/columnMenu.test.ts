import { describe, expect, it } from "vitest";
import type { FieldDef } from "../bindings";
import { columnOffer, groupFields, menuFields, offeredFields, searchFields, shownIn, sortedGroups, type MenuField } from "./columnMenu";

const f = (key: string, label: string, group: string): MenuField => ({ key, label, group });
const FIELDS = [
  f("age", "Age", "Identity"),
  f("best_position", "Pos", "Ability"),
  f("ca", "CA", "Ability"),
  f("attr.passing", "Passing", "Attributes"),
  f("attr.off_the_ball", "Off the Ball", "Attributes"),
  f("attr.pace", "Pace", "Attributes"),
  f("pos.ST", "ST", "Positions"),
  f("personality.ambition", "Ambition (hidden)", "Personality"),
];
const keys = (l: MenuField[]) => l.map((x) => x.key);

describe("groups", () => {
  it("keep the order they first appear in, with their fields", () => {
    const g = groupFields(FIELDS);
    expect(g.map((x) => x.group)).toEqual(["Identity", "Ability", "Attributes", "Positions", "Personality"]);
    expect(keys(g[2].fields)).toEqual(["attr.passing", "attr.off_the_ball", "attr.pace"]);
  });
  it("count how many fields are shown", () => {
    const g = groupFields(FIELDS)[2];
    expect(shownIn(g, ["age", "attr.pace", "attr.passing"])).toBe(2);
    expect(shownIn(g, [])).toBe(0);
  });
});

describe("search", () => {
  it("finds nothing for an empty search", () => {
    expect(searchFields(FIELDS, "  ")).toEqual([]);
  });
  it("puts an exact heading, then one starting with the text, before one that only contains it", () => {
    // ST is exactly "st"; Pos only has it inside the field's own name (best_position)
    expect(keys(searchFields(FIELDS, "st"))).toEqual(["pos.ST", "best_position"]);
    expect(keys(searchFields(FIELDS, "pa"))).toEqual(["attr.passing", "attr.pace"]);
  });
  it("matches a word inside a heading, and ignores case", () => {
    expect(keys(searchFields(FIELDS, "BALL"))).toEqual(["attr.off_the_ball"]);
  });
  it("needs every word to fit", () => {
    expect(keys(searchFields(FIELDS, "off ball"))).toEqual(["attr.off_the_ball"]);
    expect(searchFields(FIELDS, "off pace")).toEqual([]);
  });
  it("finds a group's fields by the group's name", () => {
    expect(keys(searchFields(FIELDS, "personality"))).toEqual(["personality.ambition"]);
    expect(keys(searchFields(FIELDS, "attributes"))).toEqual(["attr.passing", "attr.off_the_ball", "attr.pace"]);
  });
  it("finds a field by its full name where the heading is short", () => {
    const names = new Map([["best_position", "Best position"]]);
    expect(keys(searchFields(FIELDS, "position", names))).toEqual(["best_position", "pos.ST"]);
  });
});

describe("the menu's fields", () => {
  it("leave out the pinned column and use the given headings", () => {
    const defs: FieldDef[] = [
      { key: "name", label: "Name", group: "Identity", kind: "text" },
      { key: "age", label: "Age", group: "Identity", kind: "number" },
    ];
    expect(menuFields(defs, "name", (d) => d.label.toUpperCase())).toEqual([{ key: "age", label: "AGE", group: "Identity" }]);
  });
});

describe("offering a column for a filter", () => {
  it("names the field's heading when it is not a column yet", () => {
    expect(columnOffer("attr.pace", ["age"], FIELDS)).toBe("Pace");
    expect(columnOffer("best_position", [], FIELDS)).toBe("Pos");
  });
  it("offers nothing when it already is a column", () => {
    expect(columnOffer("attr.pace", ["age", "attr.pace"], FIELDS)).toBeNull();
  });
  it("offers nothing for a field that cannot be a column (or the pinned one)", () => {
    expect(columnOffer("name", [], FIELDS)).toBeNull();
    expect(columnOffer("nope", [], FIELDS)).toBeNull();
  });
});

describe("the fields a row of chips offers", () => {
  const offer = (field: string) => columnOffer(field, ["age"], FIELDS);
  it("are the distinct ones that are not columns yet, in chip order", () => {
    expect(offeredFields(["attr.pace", "age", "ca", "attr.pace", "name"], offer)).toEqual(["attr.pace", "ca"]);
  });
  it("are none when every chip's field is a column or cannot be", () => {
    expect(offeredFields(["age", "name"], offer)).toEqual([]);
  });
  it("expands role_any.* chips into their individual unshown role columns", () => {
    const roleMenu = [
      f("role_pa.Full-Back", "Full-Back (PA)", "Roles (PA)"),
      f("role_pa.Wing-Back", "Wing-Back (PA)", "Roles (PA)"),
    ];
    expect(columnOffer("role_any_pa.DL.Full-Back|Wing-Back", [], roleMenu)).toBe("Full-Back (PA), Wing-Back (PA)");
    expect(columnOffer("role_any_pa.DL.Full-Back|Wing-Back", ["role_pa.Full-Back"], roleMenu)).toBe("Wing-Back (PA)");
    expect(columnOffer("role_any_pa.DL.Full-Back|Wing-Back", ["role_pa.Full-Back", "role_pa.Wing-Back"], roleMenu)).toBeNull();
  });
});

describe("acronyms in the menu", () => {
  const withShort = [
    { ...f("attr.finishing", "Finishing", "Attributes"), short: "Fin" },
    { ...f("attr.first_touch", "First Touch", "Attributes"), short: "Fir" },
    { ...f("attr.passing", "Passing", "Attributes"), short: "Pas" },
    f("age", "Age", "Identity"),
  ];
  it("come from the catalogue only for the fields that have one", () => {
    const defs: FieldDef[] = [
      { key: "attr.finishing", label: "finishing", group: "Attributes", kind: "number" },
      { key: "age", label: "Age", group: "Identity", kind: "number" },
    ];
    const out = menuFields(defs, "name", (d) => d.label, (d) => (d.key === "attr.finishing" ? "Fin" : null));
    expect(out[0].short).toBe("Fin");
    expect("short" in out[1]).toBe(false);
  });
  it("are found by a search, an exact acronym first", () => {
    expect(keys(searchFields(withShort, "fin"))).toEqual(["attr.finishing"]);
    expect(keys(searchFields(withShort, "fir"))).toEqual(["attr.first_touch"]);
    expect(keys(searchFields(withShort, "pas"))).toEqual(["attr.passing"]);
  });
  it("rank an exact acronym before a heading that only starts with the text", () => {
    const list = [{ ...f("attr.x", "Fine Tuning", "A"), short: "FiT" }, { ...f("attr.y", "Other", "A"), short: "Fin" }];
    expect(keys(searchFields(list, "fin"))).toEqual(["attr.y", "attr.x"]);
  });
});

describe("sorted groups", () => {
  const groups = groupFields([
    f("attr.pace", "Pace", "Attributes"),
    f("attr.agility", "Agility", "Attributes"),
    f("attr.first_touch", "First Touch", "Attributes"),
    f("attr.1v1", "1v1", "Attributes"),
    f("age", "age", "Identity"),
    f("nation", "Nation", "Identity"),
    f("height", "Height", "Identity"),
  ]);
  it("put each group's fields in alphabetical order, ignoring case", () => {
    const s = sortedGroups(groups);
    expect(s[0].fields.map((x) => x.label)).toEqual(["1v1", "Agility", "First Touch", "Pace"]);
    expect(s[1].fields.map((x) => x.label)).toEqual(["age", "Height", "Nation"]);
  });
  it("keep the groups in their order and do not change the list they were given", () => {
    const s = sortedGroups(groups);
    expect(s.map((g) => g.group)).toEqual(["Attributes", "Identity"]);
    expect(groups[0].fields[0].label).toBe("Pace");
  });
});

describe("a group in a fixed order", () => {
  const groups = groupFields([
    f("pos.ST", "ST", "Positions"),
    f("pos.DC", "DC", "Positions"),
    f("pos.AML", "AML", "Positions"),
    f("pos.GK", "GK", "Positions"),
    f("pos.XX", "XX", "Positions"),
    f("attr.pace", "Pace", "Attributes"),
    f("attr.agility", "Agility", "Attributes"),
  ]);
  const fixed = { Positions: ["pos.GK", "pos.DC", "pos.AML", "pos.ST"] };
  it("puts the listed keys first, in the listed order, then the rest A to Z", () => {
    const s = sortedGroups(groups, fixed);
    expect(s[0].fields.map((x) => x.key)).toEqual(["pos.GK", "pos.DC", "pos.AML", "pos.ST", "pos.XX"]);
  });
  it("leaves the other groups A to Z", () => {
    expect(sortedGroups(groups, fixed)[1].fields.map((x) => x.label)).toEqual(["Agility", "Pace"]);
  });
});
