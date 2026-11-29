import { describe, expect, it } from "vitest";
import {
  DEFAULT_THEME,
  DEFAULT_THEME_PREFS,
  THEMES,
  THEME_GROUPS,
  isTheme,
  normalizeThemePrefs,
  pickPalette,
  resolveTheme,
  resolveThemePrefs,
  toggleAutoTheme,
} from "./theme";

describe("theme", () => {
  it("defaults to Void (dark) with auto off unless the user chose otherwise", () => {
    expect(DEFAULT_THEME).toBe("dark");
    expect(DEFAULT_THEME_PREFS).toEqual({
      auto: false,
      active: "dark",
      dark: "dark",
      light: "light",
    });
  });

  it("accepts every listed theme and nothing else", () => {
    for (const t of THEMES) expect(isTheme(t.id)).toBe(true);
    expect(isTheme("sepia")).toBe(false);
    expect(isTheme("graphite")).toBe(false);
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

  it("migrates legacy single-string themes and falls back cleanly on unknown values", () => {
    expect(normalizeThemePrefs("system")).toEqual({ auto: true, active: "dark", dark: "dark", light: "light" });
    expect(normalizeThemePrefs("frost")).toEqual({ auto: false, active: "frost", dark: "frost", light: "light" });
    expect(normalizeThemePrefs("mist")).toEqual({ auto: false, active: "mist", dark: "dark", light: "mist" });
    expect(normalizeThemePrefs("ember")).toEqual(DEFAULT_THEME_PREFS);
  });

  it("pairs chosen Dark and Light themes when System (Auto) is on, and keeps current screen when turned off", () => {
    let prefs = toggleAutoTheme(DEFAULT_THEME_PREFS, false);
    expect(prefs.auto).toBe(true);
    prefs = pickPalette(prefs, "frost");
    prefs = pickPalette(prefs, "sand");
    expect(resolveThemePrefs(prefs, false)).toBe("frost");
    expect(resolveThemePrefs(prefs, true)).toBe("sand");

    // Turning auto off while device is light keeps Warm Paper ("sand") on screen
    const manual = toggleAutoTheme(prefs, true);
    expect(manual.auto).toBe(false);
    expect(resolveThemePrefs(manual, false)).toBe("sand");
  });

  it("legacy resolveTheme still maps system to light or dark", () => {
    expect(resolveTheme("system", true)).toBe("light");
    expect(resolveTheme("system", false)).toBe("dark");
    expect(resolveTheme("slate", true)).toBe("slate");
    expect(resolveTheme("paper", false)).toBe("paper");
  });
});
