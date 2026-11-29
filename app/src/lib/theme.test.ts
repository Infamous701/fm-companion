import { describe, expect, it } from "vitest";
import { DEFAULT_THEME, THEMES, THEME_GROUPS, isTheme, resolveTheme } from "./theme";

describe("theme", () => {
  it("is dark unless the user chose otherwise", () => {
    expect(DEFAULT_THEME).toBe("dark");
  });
  it("accepts every listed theme and nothing else", () => {
    for (const t of THEMES) expect(isTheme(t.id)).toBe(true);
    expect(isTheme("sepia")).toBe(false);
    expect(isTheme("ember")).toBe(false);
    expect(isTheme(undefined)).toBe(false);
  });
  it("has unique ids and labels", () => {
    expect(new Set(THEMES.map((t) => t.id)).size).toBe(THEMES.length);
    expect(new Set(THEMES.map((t) => t.label)).size).toBe(THEMES.length);
  });
  it("puts every theme in a known group, and every group has themes", () => {
    const groups = THEME_GROUPS.map((g) => g.id) as string[];
    for (const t of THEMES) expect(groups).toContain(t.group);
    for (const g of groups) expect(THEMES.some((t) => t.group === g)).toBe(true);
  });
  it("System becomes light or dark from the device, and other themes stay as they are", () => {
    expect(resolveTheme("system", true)).toBe("light");
    expect(resolveTheme("system", false)).toBe("dark");
    expect(resolveTheme("slate", true)).toBe("slate");
    expect(resolveTheme("paper", false)).toBe("paper");
  });
});
