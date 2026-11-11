import { describe, expect, it } from "vitest";
import { titleCase } from "./titleCase";

describe("title case", () => {
  it("capitalises each word", () => {
    expect(titleCase("Potential ability")).toBe("Potential Ability");
    expect(titleCase("free agents")).toBe("Free Agents");
  });
  it("keeps small words lowercase, except at the start", () => {
    expect(titleCase("Off the ball")).toBe("Off the Ball");
    expect(titleCase("the ball")).toBe("The Ball");
    expect(titleCase("Listed for loan")).toBe("Listed for Loan");
  });
  it("leaves acronyms and bracketed notes alone", () => {
    expect(titleCase("Current ability (CA)")).toBe("Current Ability (CA)");
    expect(titleCase("Height (cm)")).toBe("Height (cm)");
    expect(titleCase("Personality (hidden)")).toBe("Personality (hidden)");
    expect(titleCase("GK rating")).toBe("GK Rating");
  });
  it("handles empty and spaced text", () => {
    expect(titleCase("")).toBe("");
    expect(titleCase("a  b")).toBe("A  B");
  });
});
