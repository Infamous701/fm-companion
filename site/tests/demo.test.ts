import { describe, expect, it } from "vitest";
import { DEMO_PLAYERS } from "../src/data/demoPlayers";
import {
  filterAndSortDemo,
  parseDemoSearch,
  projectedAttrs,
  type DemoQuery,
} from "../src/lib/demoEngine";

const baseQuery = (overrides: Partial<DemoQuery> = {}): DemoQuery => ({
  text: "",
  group: "all",
  quicks: [],
  sortBy: "pa",
  sortDesc: true,
  mode: "now",
  ...overrides,
});

describe("demoEngine", () => {
  it("parses FM Companion typed filter syntax alongside plain text", () => {
    expect(parseDemoSearch("pa 175- age -20 pos st")).toEqual({
      paMin: 175,
      ageMax: 20,
      pos: "ST",
      freeText: [],
    });
    expect(parseDemoSearch("free ca 150-160 krol")).toEqual({
      free: true,
      caMin: 150,
      caMax: 160,
      freeText: ["krol"],
    });
  });

  it("filters by typed syntax, quick filters, and position group", () => {
    const youngSt = filterAndSortDemo(DEMO_PLAYERS, baseQuery({ text: "pa 180- age -20 pos st" }));
    expect(youngSt.length).toBeGreaterThanOrEqual(2);
    expect(youngSt.every((p) => p.pa >= 180 && p.age <= 20 && p.positions.includes("ST"))).toBe(true);

    const frees = filterAndSortDemo(DEMO_PLAYERS, baseQuery({ quicks: ["free"] }));
    expect(frees.length).toBeGreaterThanOrEqual(3);
    expect(frees.every((p) => p.club === null)).toBe(true);

    const gks = filterAndSortDemo(DEMO_PLAYERS, baseQuery({ group: "GK" }));
    expect(gks.length).toBeGreaterThanOrEqual(3);
    expect(gks.every((p) => p.group === "GK")).toBe(true);

    const expiring = filterAndSortDemo(DEMO_PLAYERS, baseQuery({ quicks: ["expiring"] }));
    expect(expiring.length).toBeGreaterThanOrEqual(3);
    expect(expiring.every((p) => p.contractExpires !== null && p.contractExpires <= "2027-09-15")).toBe(true);
  });

  it("sorts players ascending and descending by numeric columns", () => {
    const byAgeAsc = filterAndSortDemo(DEMO_PLAYERS, baseQuery({ sortBy: "age", sortDesc: false }));
    for (let i = 1; i < byAgeAsc.length; i++) {
      expect(byAgeAsc[i].age).toBeGreaterThanOrEqual(byAgeAsc[i - 1].age);
    }

    const byCaDesc = filterAndSortDemo(DEMO_PLAYERS, baseQuery({ sortBy: "ca", sortDesc: true }));
    for (let i = 1; i < byCaDesc.length; i++) {
      expect(byCaDesc[i].ca).toBeLessThanOrEqual(byCaDesc[i - 1].ca);
    }
  });

  it("projects attributes upward for high-headroom youngsters in PA mode", () => {
    const youngster = DEMO_PLAYERS.find((p) => p.id === 1)!; // CA 141, PA 184
    const now = projectedAttrs(youngster, "now");
    const atPa = projectedAttrs(youngster, "pa");
    expect(now.finishing).toBe(youngster.attrs.finishing);
    expect(atPa.finishing).toBeGreaterThan(now.finishing);
    expect(atPa.pace).toBeLessThanOrEqual(20);
  });
});
