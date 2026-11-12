import { describe, expect, it } from "vitest";
import { allKeys, PLAYER_GROUPS, STAFF_GROUPS } from "./groups";
import { SHORT_ATTRIBUTE, shortHeading } from "./shortNames";

const duplicates = (a: string[]) => a.filter((k, i) => a.indexOf(k) !== i);

describe("short attribute headings", () => {
  it("exist for every player and staff attribute, and for nothing else", () => {
    const keys = new Set([...allKeys(PLAYER_GROUPS), ...allKeys(STAFF_GROUPS)]);
    expect([...keys].filter((k) => !(k in SHORT_ATTRIBUTE))).toEqual([]);
    expect(Object.keys(SHORT_ATTRIBUTE).filter((k) => !keys.has(k))).toEqual([]);
  });
  it("are different for every player attribute, and for every staff attribute", () => {
    for (const groups of [PLAYER_GROUPS, STAFF_GROUPS]) {
      expect(duplicates(allKeys(groups).map((k) => SHORT_ATTRIBUTE[k]))).toEqual([]);
    }
  });
  it("are short, and never the same as another column's heading", () => {
    for (const s of Object.values(SHORT_ATTRIBUTE)) expect(s.length).toBeLessThanOrEqual(4);
    // the best-position column is headed "Pos"
    expect(Object.values(SHORT_ATTRIBUTE)).not.toContain("Pos");
  });
  it("are found from a field key", () => {
    expect(shortHeading("attr.finishing")).toBe("Fin");
    expect(shortHeading("attr.off_the_ball")).toBe("OtB");
    expect(shortHeading("pos.ST")).toBeNull();
    expect(shortHeading("attr.not_an_attribute")).toBeNull();
    expect(shortHeading("ca")).toBeNull();
  });
});
