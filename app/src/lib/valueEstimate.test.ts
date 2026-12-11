import { describe, expect, it } from "vitest";
import { rangeFactor, valueFigure, valueKind, valueLabel, valueNote, valueRange, valueTooltip } from "./valueEstimate";

const p = (value: number | null, value_estimate = false) => ({ value, value_estimate });
const money = (pounds: number) => `£${Math.round(pounds / 1e6)}M`;

describe("valueKind", () => {
  it("tells the game's value, the app's estimate and none apart", () => {
    expect(valueKind(p(1_000_000))).toBe("game");
    expect(valueKind(p(49_000_000, true))).toBe("estimate");
    expect(valueKind(p(null))).toBe("none");
  });
});

describe("the figure", () => {
  it("is one figure everywhere, the estimate after a ~", () => {
    expect(valueFigure("estimate", 160_000_000, money)).toBe("~£160M");
    expect(valueFigure("game", 1_000_000, money)).toBe("£1M");
  });
  it("reads as words where there is no tooltip", () => {
    expect(valueLabel("estimate", 160_000_000, money, true)).toBe("NFS ~£160M");
    expect(valueLabel("game", 1_000_000, money)).toBe("£1M");
    expect(valueLabel("none", null, money, true)).toBe("Not for sale");
    expect(valueLabel("none", null, money)).toBeNull();
  });
  it("ranges an estimate around it, narrower from CA 100, where the estimate is closer", () => {
    expect(valueRange(160_000_000, 90)).toEqual([100_000_000, 256_000_000]);
    expect([rangeFactor(60), rangeFactor(99), rangeFactor(100), rangeFactor(195)]).toEqual([1.6, 1.6, 1.5, 1.5]);
  });
});

describe("the words", () => {
  it("says it is an estimate", () => {
    expect(valueNote("estimate")).toBe("estimate");
    expect(valueNote("game")).toBeNull();
  });
  it("explains a not-for-sale figure in the tooltip, with the estimate's range, and nothing for the game's value", () => {
    expect(valueTooltip("estimate", 160_000_000, 90, money)).toBe(
      "Not for sale: FM shows no value for him. This is the app's estimate: likely £100M – £256M.",
    );
    expect(valueTooltip("estimate", 150_000_000, 190, money)).toBe(
      "Not for sale: FM shows no value for him. This is the app's estimate: likely £100M – £225M.",
    );
    expect(valueTooltip("none", null, null, money)).toBe("Not for sale: FM shows no value for him.");
    expect(valueTooltip("game", 1_000_000, 190, money)).toBeUndefined();
  });
});
