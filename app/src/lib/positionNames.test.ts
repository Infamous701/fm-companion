import { describe, expect, it } from "vitest";
import { POSITION_SPOTS } from "./pitch";
import { POSITION_NAMES, positionName } from "./positionNames";

describe("position names", () => {
  it("names every position of the pitch", () => {
    for (const code of Object.keys(POSITION_SPOTS)) expect(POSITION_NAMES[code], code).toBeTruthy();
  });

  it("gives the full name of a code", () => {
    expect(positionName("ST")).toBe("Striker");
    expect(positionName("AMR")).toBe("Attacking Midfielder (Right)");
    expect(positionName("WBL")).toBe("Wing Back (Left)");
  });

  it("falls back to the code for one it does not know", () => {
    expect(positionName("XX")).toBe("XX");
  });
});
