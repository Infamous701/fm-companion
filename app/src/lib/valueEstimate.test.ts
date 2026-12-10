import { describe, expect, it } from "vitest";
import { valueKind, valueNote, valuePrefix, valueTitle } from "./valueEstimate";

const p = (value: number | null, value_estimate = false, value_as_of: string | null = null) => ({ value, value_estimate, value_as_of });

describe("valueKind", () => {
  it("tells the game's value, the last one it gave, the app's estimate and none apart", () => {
    expect(valueKind(p(1_000_000))).toBe("game");
    expect(valueKind(p(86_600_000, true, "2030-07-10"))).toBe("last");
    expect(valueKind(p(49_000_000, true))).toBe("estimate");
    expect(valueKind(p(null))).toBe("none");
  });
});

describe("the words", () => {
  it("marks only the estimate with ~", () => {
    expect(valuePrefix("estimate")).toBe("~");
    expect(valuePrefix("last")).toBe("");
    expect(valuePrefix("game")).toBe("");
  });
  it("says which figure it is", () => {
    expect(valueNote("estimate", null)).toBe("estimate");
    expect(valueNote("last", "2030-07-10")).toBe("last, Jul 2030");
    expect(valueNote("game", null)).toBeNull();
  });
  it("explains a not-for-sale figure in the tooltip, and nothing for the game's own value", () => {
    expect(valueTitle("last", "2030-07-10")).toBe(
      "Not for sale: the game shows no value for him. This is the last value it gave him, on 10 Jul 2030.",
    );
    expect(valueTitle("estimate", null)).toMatch(/^Not for sale: the game shows no value for him\. This is FM Companion's estimate .* half or double/);
    expect(valueTitle("game", null)).toBeUndefined();
  });
});
