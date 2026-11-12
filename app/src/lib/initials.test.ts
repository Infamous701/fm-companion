import { describe, expect, it } from "vitest";
import { initials } from "./initials";

describe("initials", () => {
  it("takes the first letter of the first and the last word", () => {
    expect(initials("Kian Hartung")).toBe("KH");
    expect(initials("Eiður Orri Ragnarsson")).toBe("ER");
    expect(initials("Lam Cheng I")).toBe("LI");
  });

  it("takes two letters of a single name", () => {
    expect(initials("Pedri")).toBe("PE");
    expect(initials("Rafa")).toBe("RA");
  });

  it("gives one letter when that is all there is", () => {
    expect(initials("X")).toBe("X");
  });

  it("keeps accented and non-latin letters whole", () => {
    expect(initials("Ørjan Åsen")).toBe("ØÅ");
    expect(initials("Łukasz Żak")).toBe("ŁŻ");
    expect(initials("李 明")).toBe("李明");
  });

  it("ignores punctuation and extra spaces", () => {
    expect(initials("  N'Golo   Kanté ")).toBe("NK");
    expect(initials("(Unknown) -")).toBe("UN");
  });

  it("is empty when the name has no letters", () => {
    expect(initials("")).toBe("");
    expect(initials("123 -")).toBe("");
  });
});
