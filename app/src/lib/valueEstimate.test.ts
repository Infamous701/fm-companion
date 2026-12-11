import { describe, expect, it } from "vitest";
import { rangeFactor, valueKind, valueNote, valueRange, valueText, valueTitle } from "./valueEstimate";

const p = (value: number | null, value_estimate = false, value_as_of: string | null = null) => ({ value, value_estimate, value_as_of });
const money = (pounds: number) => `£${Math.round(pounds / 1e6)}M`;

describe("valueKind", () => {
  it("tells the game's value, the last one it gave, the app's estimate and none apart", () => {
    expect(valueKind(p(1_000_000))).toBe("game");
    expect(valueKind(p(86_600_000, true, "2030-07-10"))).toBe("last");
    expect(valueKind(p(49_000_000, true))).toBe("estimate");
    expect(valueKind(p(null))).toBe("none");
  });
});

describe("the figure", () => {
  it("shows the app's estimate as a range around it", () => {
    expect(valueRange(160_000_000, 90)).toEqual([100_000_000, 256_000_000]);
    expect(valueText("estimate", 160_000_000, 90, money)).toBe("£100M – £256M");
  });
  it("narrows the range from CA 100, where the estimate is closer", () => {
    expect([rangeFactor(60), rangeFactor(99), rangeFactor(100), rangeFactor(195)]).toEqual([1.6, 1.6, 1.5, 1.5]);
    expect(valueText("estimate", 150_000_000, 190, money)).toBe("£100M – £225M");
  });
  it("shows a list one figure, the estimate after a ~", () => {
    expect(valueText("estimate", 160_000_000, 90, money, true)).toBe("~£160M");
    expect(valueText("last", 86_600_000, 190, money, true)).toBe("£87M");
  });
  it("shows the game's value, and the last one it gave, as one figure", () => {
    expect(valueText("last", 86_600_000, 190, money)).toBe("£87M");
    expect(valueText("game", 1_000_000, 190, money)).toBe("£1M");
  });
});

describe("the words", () => {
  it("says which figure it is", () => {
    expect(valueNote("estimate", null)).toBe("estimate");
    expect(valueNote("last", "2030-07-10")).toBe("last, Jul 2030");
    expect(valueNote("game", null)).toBeNull();
  });
  it("explains a not-for-sale figure in the tooltip, and nothing for the game's own value", () => {
    expect(valueTitle("last", "2030-07-10")).toBe(
      "Not for sale: the game shows no value for him. This is the last value it gave him, on 10 Jul 2030.",
    );
    expect(valueTitle("estimate", null, "£160M")).toMatch(
      /^Not for sale: the game shows no value for him\. This is FM Companion's estimate, .* club's other players\. .* two in three .* range; the best guess is £160M\.$/,
    );
    expect(valueTitle("estimate", null, "£160M", "£100M – £256M")).toMatch(
      /club's other players\. About two in three such estimates land within £100M – £256M\.$/,
    );
    expect(valueTitle("game", null)).toBeUndefined();
  });
});
