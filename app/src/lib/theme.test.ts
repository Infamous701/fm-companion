import { describe, expect, it } from "vitest";
import { DEFAULT_THEME, isTheme } from "./theme";

describe("theme", () => {
  it("is dark unless the user chose otherwise", () => {
    expect(DEFAULT_THEME).toBe("dark");
  });
  it("accepts only the two themes", () => {
    expect(isTheme("dark") && isTheme("light")).toBe(true);
    expect(isTheme("sepia")).toBe(false);
    expect(isTheme(undefined)).toBe(false);
  });
});
