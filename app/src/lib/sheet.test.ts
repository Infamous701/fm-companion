import { describe, expect, it } from "vitest";
import type { FieldDef, Filter } from "../bindings";
import { DEFAULT_MONEY, type MoneySetting } from "./money";
import { parseValue } from "./filters";
import { PLAYER_GROUPS, allKeys } from "./groups";
import { attributeSections, boundPlaceholder, boundValue, boxText, columnFields, selectableFields, SET_PIECE_KEYS, withBound, withOnly } from "./sheet";

const f = (field: string, op: Filter["op"], value: Filter["value"]): Filter => ({ field, op, value });

describe("filter sheet", () => {
  it("reads a min and a max box from gte, lte, between or an exact value", () => {
    const list = [f("age", "gte", 16), f("age", "lte", 21), f("ca", "between", [140, 160]), f("pa", "eq", 170)];
    expect([boundValue(list, "age", "min"), boundValue(list, "age", "max")]).toEqual([16, 21]);
    expect([boundValue(list, "ca", "min"), boundValue(list, "ca", "max")]).toEqual([140, 160]);
    expect([boundValue(list, "pa", "min"), boundValue(list, "pa", "max")]).toEqual([170, 170]);
    expect(boundValue(list, "wage", "min")).toBeUndefined();
  });

  it("sets a bound in place, adds a new one last, and clears one", () => {
    const list = [f("age", "gte", 16), f("pa", "gte", 150)];
    expect(withBound(list, "age", "min", 17)).toEqual([f("age", "gte", 17), f("pa", "gte", 150)]);
    expect(withBound(list, "age", "max", 21)).toEqual([f("age", "gte", 16), f("pa", "gte", 150), f("age", "lte", 21)]);
    expect(withBound(list, "age", "min", null)).toEqual([f("pa", "gte", 150)]);
    expect(withBound([], "age", "max", null)).toEqual([]);
  });

  it("splits a between or an exact value, so the other bound survives", () => {
    expect(withBound([f("ca", "between", [140, 160])], "ca", "max", 170)).toEqual([f("ca", "gte", 140), f("ca", "lte", 170)]);
    expect(withBound([f("ca", "between", [140, 160])], "ca", "min", null)).toEqual([f("ca", "lte", 160)]);
    expect(withBound([f("pa", "eq", 170)], "pa", "min", 160)).toEqual([f("pa", "gte", 160), f("pa", "lte", 170)]);
  });

  it("replaces every filter on a field with one, keeping its place", () => {
    const list = [f("club", "contains", "ars"), f("pa", "gte", 150), f("club", "ne", "Chelsea")];
    expect(withOnly(list, "club", f("club", "eq", "Arsenal"))).toEqual([f("club", "eq", "Arsenal"), f("pa", "gte", 150)]);
    expect(withOnly(list, "club", null)).toEqual([f("pa", "gte", 150)]);
    expect(withOnly([f("pa", "gte", 1)], "female", f("female", "eq", true))).toEqual([f("pa", "gte", 1), f("female", "eq", true)]);
  });

  it("shows money in the chosen currency and wage period, abbreviated, and round-trips", () => {
    const value: FieldDef = { key: "value", label: "Value", kind: "number", group: "g" };
    const wage: FieldDef = { key: "wage", label: "Weekly wage, pounds", kind: "number", group: "g" };
    const age: FieldDef = { key: "age", label: "Age", kind: "number", group: "g" };
    expect(boxText(value, 4_295_164, DEFAULT_MONEY)).toBe("5M");
    expect(boxText(age, 21, DEFAULT_MONEY)).toBe("21");
    expect(boxText(age, undefined, DEFAULT_MONEY)).toBe("");

    const gbpYear: MoneySetting = { currency: "GBP", rates: { GBP: 1, EUR: 1.15, USD: 1.32 }, period: "year" };
    const gbpMonth: MoneySetting = { ...gbpYear, period: "month" };
    const eurYear: MoneySetting = { ...DEFAULT_MONEY, period: "year" };

    const parsedYear = parseValue(wage, "1M", gbpYear);
    expect(parsedYear).toEqual({ v: 19_231 });
    expect(boxText(wage, "v" in parsedYear ? parsedYear.v : undefined, gbpYear)).toBe("1M");

    const parsedMonth = parseValue(wage, "50K", gbpMonth);
    expect(parsedMonth).toEqual({ v: 11_538 });
    expect(boxText(wage, "v" in parsedMonth ? parsedMonth.v : undefined, gbpMonth)).toBe("50K");

    const parsedEurYear = parseValue(wage, "1M", eurYear);
    expect("v" in parsedEurYear && boxText(wage, parsedEurYear.v, eurYear)).toBe("1M");
    const parsedEurYear15 = parseValue(wage, "1.5M", eurYear);
    expect("v" in parsedEurYear15 && boxText(wage, parsedEurYear15.v, eurYear)).toBe("1.5M");
  });
});

describe("fields the Columns menu offers", () => {
  it("are the sheet's, plus gender, which is not a filter there but can be a column", () => {
    const d = (key: string): FieldDef => ({ key, label: key, kind: "bool", group: "g" });
    const defs = [d("ca"), d("female"), d("kind"), d("left_foot")];
    expect(selectableFields(defs).map((x) => x.key)).toEqual(["ca"]);
    expect(columnFields(defs).map((x) => x.key)).toEqual(["ca", "female"]);
  });
});

describe("fields the sheet offers", () => {
  it("leaves out the foot columns that repeat the attributes of the same name", () => {
    const d = (key: string): FieldDef => ({ key, label: key, kind: "number", group: "g" });
    const keys = selectableFields([d("ca"), d("left_foot"), d("attr.left_foot"), d("right_foot"), d("attr.right_foot")]).map((x) => x.key);
    expect(keys).toEqual(["ca", "attr.left_foot", "attr.right_foot"]);
  });

  it("leaves out the internal fields: kind, club id and team type", () => {
    const d = (key: string): FieldDef => ({ key, label: key, kind: "number", group: "g" });
    const keys = selectableFields([d("club"), d("kind"), d("club_uid"), d("team_type"), d("squad_number")]).map((x) => x.key);
    expect(keys).toEqual(["club", "squad_number"]);
  });

  it("leaves out the nation code, which repeats the nation", () => {
    const d = (key: string): FieldDef => ({ key, label: key, kind: "text", group: "g" });
    expect(selectableFields([d("nation"), d("nation_code"), d("club")]).map((x) => x.key)).toEqual(["nation", "club"]);
  });

  it("leaves out the sweeper rating, which no player has", () => {
    const d = (key: string): FieldDef => ({ key, label: key, kind: "number", group: "g" });
    expect(selectableFields([d("pos.GK"), d("pos.SW"), d("pos.ST")]).map((x) => x.key)).toEqual(["pos.GK", "pos.ST"]);
  });
});

describe("attribute sections of the sheet", () => {
  const sections = attributeSections(PLAYER_GROUPS);
  const keysOf = (title: string) => sections.find((g) => g.title === title)?.keys ?? [];

  it("take the set pieces out of Technical and show them right after it", () => {
    expect(sections.map((g) => g.title).slice(0, 3)).toEqual(["Technical", "Set Pieces", "Mental"]);
    expect(keysOf("Set Pieces")).toEqual(["corners", "free_kicks", "long_throws", "penalty_taking"]);
    for (const k of SET_PIECE_KEYS) expect(keysOf("Technical")).not.toContain(k);
    expect(keysOf("Technical")).toContain("finishing");
    expect(keysOf("Technical")).toHaveLength(10);
  });

  it("lose no attribute and repeat none", () => {
    const keys = allKeys(sections);
    expect(keys).toHaveLength(allKeys(PLAYER_GROUPS).length);
    expect(new Set(keys).size).toBe(keys.length);
    expect([...keys].sort()).toEqual([...allKeys(PLAYER_GROUPS)].sort());
  });

  it("leave the profile's own groups alone", () => {
    expect(PLAYER_GROUPS[0].title).toBe("Technical");
    expect(PLAYER_GROUPS[0].keys).toContain("corners");
    expect(PLAYER_GROUPS.map((g) => g.title)).not.toContain("Set Pieces");
  });

  it("uses fixed FM bounds as placeholders and keeps min/max for open-ended numbers", () => {
    const def = (key: string, kind: "number" | "date" = "number"): FieldDef => ({ key, label: key, group: "G", kind });
    expect(boundPlaceholder(def("attr.pace"), "min")).toBe("1");
    expect(boundPlaceholder(def("attr.pace"), "max")).toBe("20");
    expect(boundPlaceholder(def("pos.ST"), "max")).toBe("20");
    expect(boundPlaceholder(def("role.Poacher"), "min")).toBe("1");
    expect(boundPlaceholder(def("role_any.ST.Poacher|Target Forward"), "min")).toBe("1");
    expect(boundPlaceholder(def("role_any_pa.ST.Poacher"), "max")).toBe("20");
    expect(boundPlaceholder(def("role_any_forecast.AMC"), "max")).toBe("20");
    expect(boundPlaceholder(def("job.Scout"), "min")).toBe("1");
    expect(boundPlaceholder(def("job_pa.Scout"), "max")).toBe("20");
    expect(boundPlaceholder(def("will.Coach"), "min")).toBe("1");
    expect(boundPlaceholder(def("personality.ambition"), "max")).toBe("20");
    expect(boundPlaceholder(def("training_facilities"), "max")).toBe("20");
    expect(boundPlaceholder(def("ca"), "min")).toBe("1");
    expect(boundPlaceholder(def("pa"), "max")).toBe("200");
    expect(boundPlaceholder(def("first_team_avg_ca"), "max")).toBe("200");
    expect(boundPlaceholder(def("current_reputation"), "min")).toBe("0");
    expect(boundPlaceholder(def("world_reputation"), "max")).toBe("10000");
    expect(boundPlaceholder(def("age"), "min")).toBe("min");
    expect(boundPlaceholder(def("value"), "max")).toBe("max");
    expect(boundPlaceholder(def("expires", "date"), "min")).toBe("yyyy-mm-dd");
  });
});
