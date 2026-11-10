import { describe, expect, it } from "vitest";
import type { FieldDef } from "../bindings";
import { buildFilters, newRow, opsFor, parseAmount, toFilter, withField, type FilterRow } from "./filters";
import { DEFAULT_MONEY, type MoneySetting } from "./money";

const def = (key: string, kind: FieldDef["kind"], label = key): FieldDef => ({ key, kind, label, group: "g" });
const defs = new Map(
  [def("ca", "number", "Current ability"), def("value", "number", "Value"), def("club", "text", "Club"),
   def("expires", "date", "Contract expires"), def("female", "bool", "Female"), def("wage", "number", "Wage")]
    .map((d) => [d.key, d]),
);
const gbp: MoneySetting = { currency: "GBP", rates: { GBP: 1, EUR: 1.15, USD: 1.32 } };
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
    expect(toFilter(row("female", "eq", "true"), defs.get("female")!, gbp)).toEqual({ ok: true, filter: { field: "female", op: "eq", value: true } });
  });

  it("money is typed in the chosen currency and sent as pounds", () => {
    // 5M euros at 1.15 euros per pound is about 4.35M pounds
    const eur = DEFAULT_MONEY;
    expect(toFilter(row("value", "lte", "5m"), defs.get("value")!, eur)).toEqual({ ok: true, filter: { field: "value", op: "lte", value: 4_347_826 } });
    expect(toFilter(row("wage", "between", "10k", "20k"), defs.get("wage")!, gbp)).toEqual({
      ok: true,
      filter: { field: "wage", op: "between", value: [10_000, 20_000] },
    });
    expect(toFilter(row("value", "gte", "lots"), defs.get("value")!, eur)).toMatchObject({ ok: false });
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
