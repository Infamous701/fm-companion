import { describe, expect, it } from "vitest";
import type { FieldDef, Filter } from "../bindings";
import { activeCount, buildSections, clearSection, DEFAULT_OPEN, isOpen, isOpenMap, QUICK_SECTION, sectionOfField } from "./panel";

const d = (key: string, kind: FieldDef["kind"] = "number", group = "g"): FieldDef => ({ key, label: key, kind, group });
const CATALOGUE: FieldDef[] = [
  d("name", "text"), d("age"), d("nation", "text"), d("female", "bool"), d("height"),
  d("ca"), d("pa"), d("best_position", "text"), d("current_reputation"),
  d("club", "text"), d("value"), d("wage"), d("expires", "date"),
  d("listing", "text"), d("transfer_listed", "bool"), d("listed_for_loan", "bool"), d("listed_by_request", "bool"),
  d("attr.finishing"), d("attr.corners"), d("attr.pace"), d("pos.ST"), d("personality.ambition", "number", "Personality"),
  d("morale"), d("squad_number"),
  d("kind", "text"), d("club_uid"), d("team_type"), d("nation_code", "text"), d("pos.SW"), d("left_foot"),
];
const f = (field: string, op: Filter["op"], value: Filter["value"]): Filter => ({ field, op, value });

describe("panel sections", () => {
  const sections = buildSections(CATALOGUE);
  const titles = sections.map((s) => s.title);
  const keysOf = (t: string) => sections.find((s) => s.title === t)?.defs.map((x) => x.key) ?? [];

  it("follow the order of the sheet, leaving out the empty ones", () => {
    expect(titles).toEqual(["Player", "Ability", "Contract", "Availability", "Technical", "Set Pieces", "Physical", "Position ratings", "Personality (hidden)", "More"]);
  });

  it("put each field where the sheet did", () => {
    // gender is not in the panel: it is the global setting in the top bar
    expect(keysOf("Player")).toEqual(["name", "age", "nation", "height"]);
    expect(keysOf("Availability")).toEqual(["listing", "listed_by_request"]);
    expect(keysOf("Set Pieces")).toEqual(["attr.corners"]);
    expect(keysOf("Technical")).toEqual(["attr.finishing"]);
  });

  it("keep the fields that are not offered out of every section", () => {
    const all = sections.flatMap((s) => s.defs.map((x) => x.key));
    for (const hidden of ["kind", "club_uid", "team_type", "nation_code", "pos.SW", "left_foot", "transfer_listed", "listed_for_loan"]) {
      expect(all, hidden).not.toContain(hidden);
    }
    expect(keysOf("More")).toEqual(["morale", "squad_number"]);
  });

  it("show every field exactly once", () => {
    const all = sections.flatMap((s) => s.defs.map((x) => x.key));
    expect(new Set(all).size).toBe(all.length);
  });
});

describe("active filters per section", () => {
  const sections = buildSections(CATALOGUE);
  const section = (t: string) => sections.find((s) => s.title === t)!;

  it("count a field once however many conditions it has", () => {
    const filters = [f("age", "gte", 16), f("age", "lte", 21), f("name", "contains", "a"), f("ca", "gte", 100)];
    expect(activeCount(section("Player"), filters)).toBe(2);
    expect(activeCount(section("Ability"), filters)).toBe(1);
    expect(activeCount(section("Contract"), filters)).toBe(0);
  });

  it("count the transfer and loan flags under Listed for", () => {
    expect(activeCount(section("Availability"), [f("listing", "in", ["loan", "both"])])).toBe(1);
    expect(activeCount(section("Availability"), [f("transfer_listed", "eq", true), f("listed_for_loan", "eq", true)])).toBe(1);
    expect(sectionOfField(sections, "transfer_listed")).toBe("Availability");
  });

  it("find the section of a field, or none", () => {
    expect(sectionOfField(sections, "attr.pace")).toBe("Physical");
    expect(sectionOfField(sections, "pos.ST")).toBe("Position ratings");
    expect(sectionOfField(sections, "nope")).toBeNull();
    expect(sectionOfField(sections, "kind")).toBeNull();
  });

  it("clear one section and leave the rest", () => {
    const filters = [f("age", "gte", 16), f("ca", "gte", 100), f("age", "lte", 21), f("club", "contains", "Ars")];
    expect(clearSection(filters, section("Player"))).toEqual([f("ca", "gte", 100), f("club", "contains", "Ars")]);
    expect(clearSection(filters, section("Technical"))).toEqual(filters);
  });
});

describe("open and folded sections", () => {
  it("start with quick filters, player and ability open", () => {
    expect(DEFAULT_OPEN).toEqual([QUICK_SECTION, "Player", "Ability"]);
    expect(isOpen({}, "Player")).toBe(true);
    expect(isOpen({}, "Mental")).toBe(false);
  });

  it("follow what the user chose, over the default", () => {
    expect(isOpen({ Player: false, Mental: true }, "Player")).toBe(false);
    expect(isOpen({ Player: false, Mental: true }, "Mental")).toBe(true);
    expect(isOpen({ Player: false }, "Ability")).toBe(true);
  });

  it("read back a stored map, and refuse anything else", () => {
    expect(isOpenMap({ Player: true })).toBe(true);
    expect(isOpenMap({})).toBe(true);
    expect(isOpenMap({ Player: "yes" })).toBe(false);
    expect(isOpenMap([true])).toBe(false);
    expect(isOpenMap(null)).toBe(false);
  });
});
