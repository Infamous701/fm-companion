import { describe, expect, it } from "vitest";
import type { FieldDef, Filter } from "../bindings";
import { buildFilters, chipsFor, describeFilter, fieldLabel, isFilterList, newRow, opsFor, parseAmount, rowFromFilter, toFilter, withField, type FilterRow } from "./filters";
import { DEFAULT_MONEY, type MoneySetting } from "./money";

const def = (key: string, kind: FieldDef["kind"], label = key): FieldDef => ({ key, kind, label, group: "g" });
const defs = new Map(
  [def("ca", "number", "Current ability"), def("value", "number", "Value"), def("club", "text", "Club"),
   def("expires", "date", "Contract expires"), def("female", "bool", "Gender"), def("height", "number", "Height (cm)"), def("morale", "number", "Morale (unverified)"), def("wage", "number", "Wage")]
    .map((d) => [d.key, d]),
);
const gbp: MoneySetting = { currency: "GBP", rates: { GBP: 1, EUR: 1.15, USD: 1.32 }, period: "week" };
const row = (field: string, op: FilterRow["op"], a: string, b = ""): FilterRow => ({ id: 1, field, op, a, b });

describe("amounts", () => {
  it("reads K, M and B suffixes, separators and currency signs", () => {
    expect(parseAmount("5m")).toBe(5_000_000);
    expect(parseAmount("350K")).toBe(350_000);
    expect(parseAmount("1.5m")).toBe(1_500_000);
    expect(parseAmount("€1,200")).toBe(1200);
    expect(parseAmount("2b")).toBe(2_000_000_000);
    expect(parseAmount("")).toBeNull();
    expect(parseAmount("five")).toBeNull();
    expect(parseAmount("1e6")).toBeNull();
    expect(parseAmount("-5m")).toBeNull();
    expect(parseAmount("-5m", true)).toBe(-5_000_000);
    expect(parseAmount("-€5m", true)).toBe(-5_000_000);
    expect(parseAmount("€-5m", true)).toBe(-5_000_000);
    expect(parseAmount("-0", true)).toBe(0);
  });
});

describe("operators", () => {
  it("offer only what suits the kind of field", () => {
    expect(opsFor("bool")).toEqual(["eq"]);
    expect(opsFor("text")).toContain("contains");
    expect(opsFor("number")).not.toContain("contains");
    expect(opsFor("date")).not.toContain("in");
  });

  it("are corrected when the field changes", () => {
    const r = row("club", "contains", "Ars");
    const toNumber = withField(r, defs.get("ca")!);
    expect(toNumber.op).toBe("gte"); // contains makes no sense for a number
    expect(toNumber.a).toBe("");
    expect(withField(row("ca", "between", "1", "2"), defs.get("expires")!).op).toBe("between"); // still valid
    expect(withField(r, defs.get("female")!)).toMatchObject({ op: "eq", a: "true" });
    expect(newRow(7, defs.get("ca")!)).toEqual({ id: 7, field: "ca", op: "gte", a: "", b: "" });
  });
});

describe("one filter", () => {
  it("numbers", () => {
    expect(toFilter(row("ca", "gte", "150"), defs.get("ca")!, gbp)).toEqual({ ok: true, filter: { field: "ca", op: "gte", value: 150 } });
    expect(toFilter(row("ca", "between", "140", "160"), defs.get("ca")!, gbp)).toEqual({
      ok: true,
      filter: { field: "ca", op: "between", value: [140, 160] },
    });
    expect(toFilter(row("ca", "in", "100, 120"), defs.get("ca")!, gbp)).toEqual({ ok: true, filter: { field: "ca", op: "in", value: [100, 120] } });
  });

  it("reports what is wrong, naming the field", () => {
    expect(toFilter(row("ca", "gte", "high"), defs.get("ca")!, gbp)).toEqual({ ok: false, why: "Current ability: enter a number" });
    expect(toFilter(row("ca", "between", "160", "140"), defs.get("ca")!, gbp)).toMatchObject({ ok: false });
    expect(toFilter(row("expires", "gte", "next year"), defs.get("expires")!, gbp)).toMatchObject({ ok: false });
    expect(toFilter(row("ca", "in", "1, x"), defs.get("ca")!, gbp)).toMatchObject({ ok: false });
  });

  it("text and dates and yes/no", () => {
    expect(toFilter(row("club", "contains", "  Ars "), defs.get("club")!, gbp)).toEqual({ ok: true, filter: { field: "club", op: "contains", value: "Ars" } });
    expect(toFilter(row("club", "in", "Arsenal, Chelsea"), defs.get("club")!, gbp)).toEqual({
      ok: true,
      filter: { field: "club", op: "in", value: ["Arsenal", "Chelsea"] },
    });
    expect(toFilter(row("expires", "lte", "2030-06-30"), defs.get("expires")!, gbp)).toEqual({ ok: true, filter: { field: "expires", op: "lte", value: "2030-06-30" } });
    expect(toFilter(row("expires", "eq", "2028-02-29"), defs.get("expires")!, gbp)).toEqual({ ok: true, filter: { field: "expires", op: "eq", value: "2028-02-29" } });
    expect(toFilter(row("expires", "gte", "2030-02-29"), defs.get("expires")!, gbp)).toEqual({
      ok: false,
      why: "Contract expires: not a valid calendar date",
    });
    expect(toFilter(row("expires", "lte", "2030-13-01"), defs.get("expires")!, gbp)).toEqual({
      ok: false,
      why: "Contract expires: not a valid calendar date",
    });
    expect(toFilter(row("expires", "between", "2031-06-30", "2030-06-30"), defs.get("expires")!, gbp)).toEqual({
      ok: false,
      why: "Contract expires: the start date is after the end date",
    });
    expect(toFilter(row("female", "eq", "true"), defs.get("female")!, gbp)).toEqual({ ok: true, filter: { field: "female", op: "eq", value: true } });
  });

  it("money is typed in the chosen currency and sent as pounds", () => {
    // 5M euros at 1.1641 euros per pound is about 4.30M pounds
    const eur = DEFAULT_MONEY;
    expect(toFilter(row("value", "lte", "5m"), defs.get("value")!, eur)).toEqual({ ok: true, filter: { field: "value", op: "lte", value: 4_295_164 } });
    expect(toFilter(row("wage", "between", "10k", "20k"), defs.get("wage")!, gbp)).toEqual({
      ok: true,
      filter: { field: "wage", op: "between", value: [10_000, 20_000] },
    });
    expect(toFilter(row("value", "gte", "lots"), defs.get("value")!, eur)).toMatchObject({ ok: false });
    expect(toFilter(row("value", "lte", "-5m"), defs.get("value")!, eur)).toMatchObject({ ok: false });
    const balance = def("balance", "number", "Balance, pounds");
    expect(toFilter(row("balance", "lte", "-5m"), balance, gbp)).toEqual({
      ok: true,
      filter: { field: "balance", op: "lte", value: -5_000_000 },
    });
    expect(describeFilter({ field: "balance", op: "lte", value: -5_000_000 }, balance, gbp)).toBe("Balance ≤ -£5M");
  });

  it("a club's transfer budgets are money; its wage budget and payroll are wages in the chosen period", () => {
    const available = def("transfer_available", "number", "Transfer available");
    expect(toFilter(row("transfer_available", "gte", "20m"), available, gbp)).toEqual({
      ok: true,
      filter: { field: "transfer_available", op: "gte", value: 20_000_000 },
    });
    expect(describeFilter({ field: "transfer_available", op: "gte", value: 20_000_000 }, available, gbp)).toBe("Transfer available ≥ £20M");
    // stored per week: 52K a year is 1K a week, and the chip reads back in the year
    const perYear: MoneySetting = { ...gbp, period: "year" };
    for (const key of ["wage_budget", "wage_payroll"]) {
      const d = def(key, "number", key === "wage_budget" ? "Wage budget" : "Payroll");
      expect(toFilter(row(key, "lte", "52k"), d, perYear)).toEqual({ ok: true, filter: { field: key, op: "lte", value: 1_000 } });
      expect(describeFilter({ field: key, op: "lte", value: 1_000 }, d, perYear)).toMatch(/≤ £52K\/yr$/);
    }
    expect(toFilter(row("transfer_budget", "gte", "-1m"), def("transfer_budget", "number", "Transfer budget"), gbp)).toMatchObject({ ok: false });
  });

  it("reads the injury time in days and words it back in its unit", () => {
    const out = def("injury_out", "number", "Out for");
    expect(toFilter(row("injury_out", "lte", "2w"), out, gbp)).toEqual({ ok: true, filter: { field: "injury_out", op: "lte", value: 14 } });
    expect(describeFilter({ field: "injury_out", op: "lte", value: 14 }, out, gbp)).toBe("Out for ≤ 2 weeks");
    expect(describeFilter({ field: "injury_out", op: "gte", value: 180 }, out, gbp)).toBe("Out for 6 months or more");
  });
});

describe("all rows", () => {
  it("skips blank rows, keeps valid ones and reports invalid ones by id", () => {
    const rows: FilterRow[] = [
      { id: 1, field: "ca", op: "gte", a: "150", b: "" },
      { id: 2, field: "club", op: "contains", a: "", b: "" }, // not filled in yet
      { id: 3, field: "ca", op: "lte", a: "abc", b: "" },
      { id: 4, field: "nope", op: "eq", a: "1", b: "" },
      { id: 5, field: "female", op: "eq", a: "false", b: "" },
    ];
    const r = buildFilters(rows, defs, gbp);
    expect(r.filters.map((f) => f.field)).toEqual(["ca", "female"]);
    expect([...r.errors.keys()]).toEqual([3, 4]);
    expect(r.errors.get(3)).toBe("Current ability: enter a number");
  });
});

describe("chips", () => {
  const eur = DEFAULT_MONEY;
  const f = (field: string, op: FilterRow["op"], value: Filter["value"]): Filter => ({ field, op, value });

  it("says first team only for team type 0", () => {
    const tt = def("team_type", "number", "Team type (0 first team)");
    expect(describeFilter(f("team_type", "eq", 0), tt, eur)).toBe("First team only");
    expect(describeFilter(f("team_type", "eq", 2), tt, eur)).toBe("Team type (0 first team) = 2");
  });

  it("name a job filter's job", () => {
    const job = def("job_type", "number", "Contract job type");
    const pref = def("preferred_job", "number", "Preferred job (index)");
    expect(describeFilter(f("job_type", "eq", 16), job, eur)).toBe("Job: Head Coach");
    expect(describeFilter(f("job_type", "in", [12, 50]), job, eur)).toBe("Job: Physio");
    expect(describeFilter(f("preferred_job", "eq", 4), pref, eur)).toBe("Preferred job: Scout");
    // a code without a name keeps the plain form
    expect(describeFilter(f("job_type", "eq", 999), job, eur)).toBe("Contract job type = 999");
  });

  it("name a club level filter in the game's words, as its column does", () => {
    const training = def("training_facilities", "number", "Training facilities");
    const level = def("reputation_level", "number", "Reputation level");
    expect(describeFilter(f("training_facilities", "in", [14, 15, 20]), training, eur)).toBe("Training facilities: Great, State of the Art");
    expect(describeFilter(f("reputation_level", "eq", 5), level, eur)).toBe("Reputation level: Worldwide");
    // typed numbers that cut a word in two keep the numbers, and say which words they reach
    expect(describeFilter(f("training_facilities", "gte", 15), training, eur)).toBe("Training facilities ≥ 15 (part of Great, Excellent, Superb, State of the Art)");
    // a min and max typed together are one chip
    const chips = chipsFor([f("training_facilities", "gte", 16), f("training_facilities", "lte", 19)], new Map([["training_facilities", training]]), eur);
    expect(chips.map((c) => c.text)).toEqual(["Training facilities: Excellent, Superb"]);
  });

  it("describe a filter as a short phrase", () => {
    expect(describeFilter(f("ca", "gte", 150), defs.get("ca")!, gbp)).toBe("CA ≥ 150");
    expect(describeFilter(f("ca", "between", [140, 160]), defs.get("ca")!, gbp)).toBe("CA 140–160");
    expect(describeFilter(f("club", "contains", "Ars"), defs.get("club")!, gbp)).toBe("Club contains “Ars”");
    expect(describeFilter(f("club", "in", ["Arsenal", "Chelsea"]), defs.get("club")!, gbp)).toBe("Club in Arsenal, Chelsea");
    expect(describeFilter(f("club", "contains", ["Arsenal", "Chelsea"]), defs.get("club")!, gbp)).toBe("Club contains “Arsenal” or “Chelsea”");
    expect(describeFilter(f("expires", "lte", "2031-06-30"), defs.get("expires")!, gbp)).toBe("Contract expires ≤ 30 Jun 2031");
    expect(describeFilter(f("female", "eq", true), defs.get("female")!, gbp)).toBe("Gender: Female");
    expect(describeFilter(f("female", "eq", false), defs.get("female")!, gbp)).toBe("Gender: Male");
  });

  it("show money in the chosen currency, whatever it was entered in", () => {
    const stored = f("value", "lte", 4_295_164); // pounds
    expect(describeFilter(stored, defs.get("value")!, eur)).toBe("Value ≤ €5M");
    expect(describeFilter(stored, defs.get("value")!, gbp)).toBe("Value ≤ £4.3M");
  });

  it("go back into a row for editing, and round-trip", () => {
    const stored = f("value", "between", [8_590_327, 12_885_491]);
    const row = rowFromFilter(3, stored, defs.get("value")!, eur);
    expect(row).toEqual({ id: 3, field: "value", op: "between", a: "10000000", b: "15000000" });
    expect(toFilter(row, defs.get("value")!, eur)).toEqual({ ok: true, filter: stored });
    const text = f("club", "in", ["Arsenal", "Chelsea"]);
    expect(rowFromFilter(1, text, defs.get("club")!, eur)).toMatchObject({ op: "in", a: "Arsenal, Chelsea" });
  });

  it("recognise a stored list of filters", () => {
    expect(isFilterList([f("ca", "gte", 1)])).toBe(true);
    expect(isFilterList([])).toBe(true);
    expect(isFilterList([{ field: "ca" }])).toBe(false);
    expect(isFilterList("x")).toBe(false);
  });
});

describe("chip grouping", () => {
  it("shows a field's min and max as one chip that removes both", () => {
    const list: Filter[] = [
      { field: "ca", op: "gte", value: 140 },
      { field: "female", op: "eq", value: true },
      { field: "ca", op: "lte", value: 160 },
      { field: "wage", op: "lte", value: 20_000 },
    ];
    const chips = chipsFor(list, defs, gbp);
    expect(chips.map((c) => [c.text, c.indexes])).toEqual([
      ["CA 140–160", [0, 2]],
      ["Gender: Female", [1]],
      ["Wage ≤ £20K/wk", [3]],
    ]);
  });

  it("shows wage chips with the active wage period suffix and strips Weekly", () => {
    const weeklyWage = def("wage", "number", "Weekly wage, pounds");
    const yearly: MoneySetting = { ...gbp, period: "year" };
    const monthly: MoneySetting = { ...gbp, period: "month" };
    expect(describeFilter({ field: "wage", op: "lte", value: 19_231 }, weeklyWage, yearly)).toBe("Wage ≤ £1M/yr");
    expect(describeFilter({ field: "wage", op: "between", value: [10_000, 20_000] }, weeklyWage, yearly)).toBe("Wage £520K–£1M/yr");
    expect(describeFilter({ field: "wage", op: "lte", value: 11_538 }, weeklyWage, monthly)).toBe("Wage ≤ £50K/mo");
    expect(describeFilter({ field: "wage_max_or_null", op: "lte", value: 19_231 }, weeklyWage, yearly)).toBe("Wage ≤ £1M/yr (or none)");
  });
});

describe("gender and units", () => {
  const f = (field: string, op: FilterRow["op"], value: Filter["value"]): Filter => ({ field, op, value });

  it("shows gender as a word, not as a yes/no", () => {
    expect(describeFilter(f("female", "eq", true), defs.get("female")!, gbp)).toBe("Gender: Female");
    expect(describeFilter(f("female", "eq", false), defs.get("female")!, gbp)).toBe("Gender: Male");
  });

  it("formats height in feet and inches and parses both ft/in and cm", () => {
    expect(describeFilter(f("height", "gte", 180), defs.get("height")!, gbp)).toBe(`Height ≥ 5' 11"`);
    expect(describeFilter(f("height", "between", [175, 190]), defs.get("height")!, gbp)).toBe(`Height 5' 9"–6' 3"`);
    expect(toFilter(row("height", "gte", "6'2"), defs.get("height")!, gbp)).toEqual({
      ok: true,
      filter: { field: "height", op: "gte", value: 188 },
    });
    expect(toFilter(row("height", "between", `5'10`, `6'4"`), defs.get("height")!, gbp)).toEqual({
      ok: true,
      filter: { field: "height", op: "between", value: [178, 193] },
    });
    expect(toFilter(row("height", "gte", "185"), defs.get("height")!, gbp)).toEqual({
      ok: true,
      filter: { field: "height", op: "gte", value: 185 },
    });
    expect(toFilter(row("height", "gte", "6'15"), defs.get("height")!, gbp)).toMatchObject({ ok: false });
  });

  it("keeps the unit in a field's name but drops the verification notes", () => {
    expect(fieldLabel("Height (cm)")).toBe("Height (cm)");
    expect(fieldLabel("Morale (unverified)")).toBe("Morale");
    expect(fieldLabel("ambition (hidden)")).toBe("Ambition");
    expect(fieldLabel("Value, pounds (unverified)")).toBe("Value");
    expect(fieldLabel("Team type (0 first team)")).toBe("Team type (0 first team)");
  });
});

describe("the my team chip", () => {
  const clubUid: FieldDef = { key: "club_uid", label: "Club id (internal)", group: "Contract", kind: "number" };
  const mine: Filter = { field: "club_uid", op: "eq", value: 100 };
  it("names the manager's club", () => {
    expect(describeFilter(mine, clubUid, DEFAULT_MONEY, { uid: 100, name: "Manchester City" })).toBe("My team: Manchester City");
    expect(describeFilter(mine, clubUid, DEFAULT_MONEY, { uid: 100, name: null })).toBe("My team");
    const excluded: Filter = { field: "club_uid", op: "ne", value: 100 };
    expect(describeFilter(excluded, clubUid, DEFAULT_MONEY, { uid: 100, name: "Manchester City" })).toBe("Exclude my team: Manchester City");
    expect(describeFilter(excluded, clubUid, DEFAULT_MONEY, { uid: 100, name: null })).toBe("Exclude my team");
  });
  it("shows the plain id for another club, or when the manager's club is not known", () => {
    expect(describeFilter(mine, clubUid, DEFAULT_MONEY, { uid: 101, name: "Real Madrid C.F." })).not.toContain("My team");
    expect(describeFilter(mine, clubUid, DEFAULT_MONEY)).not.toContain("My team");
  });
  it("is how the chip reads", () => {
    const chips = chipsFor([mine], new Map([["club_uid", clubUid]]), DEFAULT_MONEY, { uid: 100, name: "Manchester City" });
    expect(chips.map((c) => c.text)).toEqual(["My team: Manchester City"]);
  });

  it("renders chips for Transfer Targets internal value, wage, and realistic filters even though they are not in the catalogue", () => {
    const chips = chipsFor(
      [
        { field: "value_max_or_null", op: "lte", value: 25_770_982 },
        { field: "wage_max_or_null", op: "lte", value: 341_036 },
        { field: "realistic_for", op: "eq", value: 868 },
      ],
      new Map(),
      DEFAULT_MONEY,
      { uid: 868, name: "Paris Saint-Germain" },
    );
    expect(chips.map((c) => c.text)).toEqual([
      "Value ≤ €30M (or unknown)",
      "Wage ≤ €397K/wk (or none)",
      "Realistic for Paris Saint-Germain",
    ]);
  });

  it("renders chips for Transfer Targets internal multi-role OR filters", () => {
    const chips = chipsFor(
      [
        { field: "role_any.ST.Poacher|Target Forward", op: "gte", value: 15.6 },
        { field: "role_any_pa.ST.Centre Forward|Channel Forward|Deep-Lying Forward", op: "gte", value: 16.2 },
        { field: "role_any_forecast.AMC", op: "gte", value: 14.5 },
        { field: "role_any.Inside Forward|Winger", op: "gte", value: 15.0 },
      ],
      new Map(),
      DEFAULT_MONEY,
    );
    expect(chips.map((c) => c.text)).toEqual([
      "ST (Poacher / Target Forward) ≥ 15.6",
      "ST (Centre Forward / Channel Forward / Deep-Lying Forward PA) ≥ 16.2",
      "AMC (Any role 3Y) ≥ 14.5",
      "Inside Forward / Winger ≥ 15",
    ]);
  });
});

describe("caps chips", () => {
  const caps: FieldDef = { key: "caps", label: "Caps", kind: "number", group: "International" };
  it("read uncapped and capped in words, other limits as numbers", () => {
    expect(describeFilter({ field: "caps", op: "lte", value: 0 }, caps, DEFAULT_MONEY)).toBe("Uncapped");
    expect(describeFilter({ field: "caps", op: "gte", value: 1 }, caps, DEFAULT_MONEY)).toBe("Capped");
    expect(describeFilter({ field: "caps", op: "gte", value: 50 }, caps, DEFAULT_MONEY)).toMatch(/50/);
  });
});

describe("traits chips", () => {
  it("splits a traits filter into a chip per trait that replaces the filter when removed", () => {
    const defs = new Map<string, FieldDef>([
      ["traits", { key: "traits", label: "Traits", kind: "text", group: "Traits" }],
      ["ca", { key: "ca", label: "CA", kind: "number", group: "Ability" }],
    ]);
    const list: Filter[] = [{ field: "ca", op: "gte", value: 150 }, { field: "traits", op: "contains", value: ["curls_ball", "!stops_play"] }];
    const chips = chipsFor(list, defs, gbp);
    expect(chips.map((c) => [c.text, c.field, c.indexes, c.out ?? false])).toEqual([
      ["CA ≥ 150", "ca", [0], false],
      ["Curls Ball", "trait.curls_ball", [1], false],
      ["Not Stops Play", "trait.stops_play", [1], true],
    ]);
    expect(chips[1].without).toEqual({ field: "traits", op: "contains", value: ["!stops_play"] });
  });
});
