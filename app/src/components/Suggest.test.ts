import { describe, expect, it } from "vitest";
import { withPicked } from "./Suggest";

describe("picking a suggestion", () => {
  it("replaces the whole text when there is one value", () => {
    expect(withPicked("ars", "Arsenal")).toBe("Arsenal");
  });
  it("replaces only the part after the last comma", () => {
    expect(withPicked("Arsenal, che", "Chelsea")).toBe("Arsenal, Chelsea");
    expect(withPicked("Brazil,sp", "Spain")).toBe("Brazil, Spain");
  });
});
