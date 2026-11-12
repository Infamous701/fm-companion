import { describe, expect, it } from "vitest";
import type { FieldDef, PersonHit } from "../bindings";
import { classify, DROPDOWN_LIMIT, filterTrouble, nameFilter, SEARCH_CAP, visibleHits } from "./search";
import type { MoneySetting } from "./money";

const d = (key: string, label: string, kind: FieldDef["kind"] = "number") => ({ key, label, kind }) as unknown as FieldDef;
const DEFS = [d("pa", "Potential ability"), d("age", "Age"), d("attr.finishing", "Finishing"), d("attr.pace", "Pace"), d("club", "Club", "text")];
const gbp: MoneySetting = { currency: "GBP", rates: { GBP: 1, EUR: 1.15, USD: 1.32 }, period: "week" };

const hit = (uid: number, kind: string, is_female = false): PersonHit =>
  ({ uid, name: `P${uid}`, kind, age: 20, is_female, club: null, ca: 100, verification: null }) as PersonHit;

describe("search intent", () => {
  it("is empty for nothing", () => {
    expect(classify("   ", DEFS, gbp)).toEqual({ mode: "empty" });
  });
  it("reads a clean line of filters as filters", () => {
    const i = classify("pa 150- age -21", DEFS, gbp);
    expect(i.mode).toBe("filter");
  });
  it("looks up anything else as a name", () => {
    expect(classify("odegaard", DEFS, gbp)).toMatchObject({ mode: "name", text: "odegaard" });
    // a name that starts like a field, or a field with a name after it, is not a filter
    expect(classify("fin", DEFS, gbp)).toMatchObject({ mode: "name", text: "fin" });
    expect(classify("pace smith", DEFS, gbp)).toMatchObject({ mode: "name", text: "pace smith" });
  });
  it("strips p: and # from a name", () => {
    expect(classify("p:smith", DEFS, gbp)).toMatchObject({ mode: "name", text: "smith" });
    expect(classify("#85139014", DEFS, gbp)).toMatchObject({ mode: "name", text: "85139014" });
  });
});

describe("filter trouble", () => {
  const trouble = (line: string) => {
    const i = classify(line, DEFS, gbp);
    return filterTrouble(line, DEFS, i.mode === "name" ? i.parsed : null);
  };
  it("explains a line that starts like a filter", () => {
    expect(trouble("pa high")).toEqual(["Potential ability: enter a number"]);
    expect(trouble("age")).toEqual(["Age: a value is missing"]);
  });
  it("says nothing about a plain name", () => {
    expect(trouble("odegaard")).toEqual([]);
    expect(trouble("p:smith")).toEqual([]);
  });
});

describe("visible hits", () => {
  const hits = [hit(1, "player"), hit(2, "staff"), hit(3, "player_staff", true), hit(4, "player", true)];
  it("keeps players only", () => {
    expect(visibleHits(hits, "both").shown.map((h) => h.uid)).toEqual([1, 3, 4]);
  });
  it("follows the global gender", () => {
    expect(visibleHits(hits, "male").shown.map((h) => h.uid)).toEqual([1]);
    expect(visibleHits(hits, "female").shown.map((h) => h.uid)).toEqual([3, 4]);
  });
  it("lists a few and counts them all", () => {
    const many = Array.from({ length: 20 }, (_, i) => hit(i, "player"));
    const v = visibleHits(many, "both");
    expect(v.shown).toHaveLength(DROPDOWN_LIMIT);
    expect(v.total).toBe(20);
    expect(v.capped).toBe(false);
    expect(visibleHits(Array.from({ length: SEARCH_CAP }, (_, i) => hit(i, "player")), "both").capped).toBe(true);
  });
  it("builds the see-all filter", () => {
    expect(nameFilter("smith")).toEqual({ field: "name", op: "contains", value: "smith" });
  });
});

describe("a line of columns", () => {
  it("is a search that adds columns, alone or with filters", () => {
    const i = classify("col fin,pace", DEFS, gbp);
    expect(i.mode).toBe("filter");
    expect(i.mode === "filter" && i.parsed.columns).toEqual(["attr.finishing", "attr.pace"]);
    expect(classify("pa 150- col fin", DEFS, gbp).mode).toBe("filter");
  });
  it("is a name when the columns are wrong, so a player called Col can still be found", () => {
    expect(classify("col zzz", DEFS, gbp).mode).toBe("name");
    expect(classify("col", DEFS, gbp).mode).toBe("name");
    expect(classify("col smith", DEFS, gbp).mode).toBe("name");
  });
});
