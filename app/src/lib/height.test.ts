import { describe, expect, it } from "vitest";
import { formatHeight, parseHeight } from "./height";

describe("height", () => {
  it("formats centimetres as feet and inches without 12-inch rollovers", () => {
    expect(formatHeight(180)).toBe(`5' 11"`);
    expect(formatHeight(183)).toBe(`6' 0"`);
    expect(formatHeight(188)).toBe(`6' 2"`);
    expect(formatHeight(170)).toBe(`5' 7"`);
    expect(formatHeight(198)).toBe(`6' 6"`);
    // 182.88 cm = 72 in -> 6' 0", never 5' 12"
    expect(formatHeight(182)).toBe(`6' 0"`);
  });

  it("parses feet & inches and centimetres into whole centimetres", () => {
    expect(parseHeight("6'2")).toBe(188);
    expect(parseHeight(`6' 2"`)).toBe(188);
    expect(parseHeight(`6'2"`)).toBe(188);
    expect(parseHeight("6’ 2”")).toBe(188);
    expect(parseHeight("6′2″")).toBe(188);
    expect(parseHeight("6ft 2in")).toBe(188);
    expect(parseHeight("6 ft 2")).toBe(188);
    expect(parseHeight("6 2")).toBe(188);
    expect(parseHeight("6'")).toBe(183);
    expect(parseHeight("6ft")).toBe(183);
    expect(parseHeight("5'11")).toBe(180);
    expect(parseHeight("185")).toBe(185);
    expect(parseHeight("185cm")).toBe(185);
    expect(parseHeight("185 cm")).toBe(185);
  });

  it("rejects invalid heights", () => {
    expect(parseHeight("")).toBeNull();
    expect(parseHeight("tall")).toBeNull();
    expect(parseHeight("6'12")).toBeNull();
    expect(parseHeight("6 15")).toBeNull();
    expect(parseHeight("0'5")).toBeNull();
    expect(parseHeight("0")).toBeNull();
    expect(parseHeight("-180")).toBeNull();
  });
});
