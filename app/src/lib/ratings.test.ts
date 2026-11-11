import { describe, expect, it } from "vitest";
import { abilityBand, positionGroup } from "./ratings";

describe("ratings", () => {
  it("group positions the way a pitch is read", () => {
    expect(positionGroup("GK")).toBe("gk");
    for (const p of ["DL", "DC", "DR", "WBL", "WBR", "SW"]) expect(positionGroup(p)).toBe("def");
    for (const p of ["DM", "ML", "MC", "MR"]) expect(positionGroup(p)).toBe("mid");
    for (const p of ["AML", "AMC", "AMR", "ST"]) expect(positionGroup(p)).toBe("att");
  });

  it("band abilities at the edges", () => {
    expect([1, 99, 100, 129, 130, 149, 150, 169, 170, 200].map(abilityBand)).toEqual([
      "v1", "v1", "v2", "v2", "v3", "v3", "v4", "v4", "v5", "v5",
    ]);
  });
});
