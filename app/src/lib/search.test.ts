import { describe, expect, it } from "vitest";
import type { FieldDef, PersonHit } from "../bindings";
import { classify, CLUB_LIMIT, clubMeta, countText, DROPDOWN_LIMIT, filterTrouble, nameFilter, SEARCH_CAP, STAFF_LIMIT, visibleClubs, visibleHits, visiblePlaces } from "./search";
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
  it("keeps staff only for the staff section (people who are both count in each)", () => {
    expect(visibleHits(hits, "both", "staff").shown.map((h) => h.uid)).toEqual([2, 3]);
    expect(visibleHits(hits, "female", "staff").shown.map((h) => h.uid)).toEqual([3]);
    const many = Array.from({ length: 10 }, (_, i) => hit(i, "staff"));
    expect(visibleHits(many, "both", "staff").shown).toHaveLength(STAFF_LIMIT);
    expect(visibleHits(many, "both", "staff").total).toBe(10);
  });
  it("keeps clubs of the chosen gender and every nation", () => {
    const places = [
      { kind: "club", uid: 1, name: "Arsenal", is_female: false, nation: "England", division: "Premier League" },
      { kind: "club", uid: 2, name: "Arsenal Women", is_female: true, nation: "England", division: "WSL" },
      { kind: "nation", uid: 3, name: "Argentina", is_female: null, nation: null, division: null },
    ];
    expect(visiblePlaces(places, "both").map((p) => p.uid)).toEqual([1, 2, 3]);
    expect(visiblePlaces(places, "male").map((p) => p.uid)).toEqual([1, 3]);
    expect(visiblePlaces(places, "female").map((p) => p.uid)).toEqual([2, 3]);
  });
  it("lists a few clubs, counts them, and counts the ones the Gender setting hides", () => {
    const club = (uid: number, is_female = false) => ({ kind: "club", uid, name: `C${uid}`, is_female, nation: null, division: null });
    const places = [...Array.from({ length: 8 }, (_, i) => club(i)), club(20, true), { kind: "nation", uid: 9, name: "N", is_female: null, nation: null, division: null }];
    const v = visibleClubs(places, "male");
    expect(v.shown).toHaveLength(CLUB_LIMIT);
    expect([v.total, v.hidden, v.capped]).toEqual([8, 1, false]);
    expect(visibleClubs(places, "both").hidden).toBe(0);
    expect(visibleClubs(Array.from({ length: SEARCH_CAP }, (_, i) => club(i)), "both").capped).toBe(true);
  });
  it("describes a club by side, nation and division", () => {
    const p = { kind: "club", uid: 1, name: "Arsenal", is_female: false, nation: "England", division: "Premier League" };
    expect(clubMeta(p)).toBe("England · Premier League");
    expect(clubMeta({ ...p, is_female: true, division: null })).toBe("Women · England");
    expect(countText(12, false)).toBe("12");
    expect(countText(50, true)).toBe("50+");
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
