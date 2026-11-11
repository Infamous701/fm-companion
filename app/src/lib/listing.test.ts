import { describe, expect, it } from "vitest";
import type { Filter } from "../bindings";
import { describeListing, filterToToggles, isListingWord, togglesToFilter, wordsToValues, type Toggle } from "./listing";

const toggles = (...t: Toggle[]) => new Set<Toggle>(t);
const inList = (...values: string[]): Filter => ({ field: "listing", op: "in", value: values });

describe("listing toggles", () => {
  it("are no filter by default: none picked, or all three", () => {
    expect(togglesToFilter(toggles())).toBeNull();
    expect(togglesToFilter(toggles("transfer", "loan", "none"))).toBeNull();
  });

  it("become one 'is one of', counting a player listed for both under either toggle", () => {
    expect(togglesToFilter(toggles("transfer"))).toEqual(inList("transfer", "both"));
    expect(togglesToFilter(toggles("loan"))).toEqual(inList("loan", "both"));
    expect(togglesToFilter(toggles("transfer", "loan"))).toEqual(inList("transfer", "loan", "both"));
    expect(togglesToFilter(toggles("none"))).toEqual(inList("none"));
    expect(togglesToFilter(toggles("loan", "none"))).toEqual(inList("none", "loan", "both"));
  });

  it("read back from a filter, so the sheet shows what the command bar set", () => {
    expect([...filterToToggles(inList("transfer", "both"))]).toEqual(["transfer"]);
    expect([...filterToToggles(inList("transfer", "loan", "both"))].sort()).toEqual(["loan", "transfer"]);
    expect([...filterToToggles(inList("none"))]).toEqual(["none"]);
    expect([...filterToToggles({ field: "listing", op: "eq", value: "loan" })]).toEqual(["loan"]);
    expect(filterToToggles(undefined).size).toBe(0);
    expect(filterToToggles({ field: "ca", op: "gte", value: 1 }).size).toBe(0);
  });

  it("round-trip every combination", () => {
    const all: Toggle[] = ["transfer", "loan", "none"];
    for (let mask = 1; mask < 7; mask++) {
      const picked = toggles(...all.filter((_, i) => mask & (1 << i)));
      expect(filterToToggles(togglesToFilter(picked) ?? undefined)).toEqual(picked);
    }
  });

  it("are described for a chip", () => {
    expect(describeListing(["transfer", "both"])).toBe("Listed for: Transfer");
    expect(describeListing(["transfer", "loan", "both"])).toBe("Listed for: Transfer, Loan");
    expect(describeListing(["none"])).toBe("Listed for: Not listed");
    expect(describeListing(["both"])).toBe("Listed for: Transfer and Loan");
    expect(describeListing(["none", "transfer", "loan", "both"])).toBe("Listed for: anything");
  });
});

describe("listing words", () => {
  it("map to values", () => {
    expect(wordsToValues(["transfer"])).toEqual({ values: ["transfer", "both"] });
    expect(wordsToValues(["loan"])).toEqual({ values: ["loan", "both"] });
    expect(wordsToValues(["transfer", "loan"])).toEqual({ values: ["transfer", "loan", "both"] });
    expect(wordsToValues(["none"])).toEqual({ values: ["none"] });
    expect(wordsToValues(["both"])).toEqual({ values: ["both"] });
    expect(wordsToValues(["either"])).toEqual({ values: ["transfer", "loan", "both"] });
  });

  it("report the words they do not know", () => {
    expect(wordsToValues(["transfer", "swap"])).toEqual({ unknown: ["swap"] });
  });

  it("tell a value from the next field", () => {
    expect(isListingWord("loan")).toBe(true);
    expect(isListingWord("transfer,loan")).toBe(true);
    expect(isListingWord("pa")).toBe(false);
    expect(isListingWord("club")).toBe(false);
  });
});
