import { describe, expect, it } from "vitest";
import { teamTypeName } from "./teamType";

describe("teamTypeName", () => {
  it("names the three kinds of team", () => {
    expect(teamTypeName(0)).toBe("First team");
    expect(teamTypeName(3)).toBe("Reserve team");
    expect(teamTypeName(10)).toBe("Youth team");
    expect(teamTypeName(12)).toBe("Youth team");
  });
});
