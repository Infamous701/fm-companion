import { describe, expect, it } from "vitest";
import { abilityBand, isTopRating, positionGroup, ratingBand } from "./ratings";

describe("ratings", () => {
  it("group positions the way a pitch is read", () => {
    expect(positionGroup("GK")).toBe("gk");
    for (const p of ["DL", "DC", "DR", "WBL", "WBR", "SW"]) expect(positionGroup(p)).toBe("def");
    for (const p of ["DM", "ML", "MC", "MR"]) expect(positionGroup(p)).toBe("mid");
    for (const p of ["AML", "AMC", "AMR", "ST"]) expect(positionGroup(p)).toBe("att");
  });

  it("band abilities at the edges", () => {
    expect([1, 49, 50, 99, 100, 139, 140, 169, 170, 200].map(abilityBand)).toEqual([
      "v1", "v1", "v2", "v2", "v3", "v3", "v4", "v4", "v5", "v5",
    ]);
  });

  it("mark only the highest rating, 20, as the top", () => {
    expect([18, 19, 20].map(isTopRating)).toEqual([false, false, true]);
  });

  it("band 1-20 ratings (attributes, positions, personality) at the edges", () => {
    expect([0, 1, 5, 6, 10, 11, 14, 15, 17, 18, 20].map(ratingBand)).toEqual([
      "v1", "v1", "v1", "v2", "v2", "v3", "v3", "v4", "v4", "v5", "v5",
    ]);
  });
});
