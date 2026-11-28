import { describe, expect, it } from "vitest";
import { teamLabels, teamTypeName } from "./teamType";

describe("teamTypeName", () => {
  it("names the codes read off the divisions", () => {
    expect(teamTypeName(0)).toBe("First team");
    expect(teamTypeName(1)).toBe("Reserves");
    expect(teamTypeName(3)).toBe("B team");
    expect(teamTypeName(13)).toBe("B team");
    expect(teamTypeName(14)).toBe("2nd team");
    expect(teamTypeName(15)).toBe("2nd team");
    expect(teamTypeName(16)).toBe("2nd team");
    expect(teamTypeName(17)).toBe("3rd team");
    expect(teamTypeName(9)).toBe("U23");
    expect(teamTypeName(10)).toBe("U21");
    expect(teamTypeName(18)).toBe("U20");
    expect(teamTypeName(11)).toBe("U19");
    expect(teamTypeName(36)).toBe("U19");
    expect(teamTypeName(12)).toBe("U18");
  });

  it("calls any other code an other team", () => {
    expect(teamTypeName(21)).toBe("Other team");
    expect(teamTypeName(99)).toBe("Other team");
  });
});

describe("teamLabels", () => {
  it("is the plain name for a club's single teams", () => {
    expect(teamLabels([0, 10, 12])).toEqual(["First team", "U21", "U18"]);
  });

  it("numbers a name that repeats, from the second one", () => {
    expect(teamLabels([0, 11, 36, 15, 16])).toEqual(["First team", "U19", "U19 2", "2nd team", "2nd team 2"]);
  });
});
