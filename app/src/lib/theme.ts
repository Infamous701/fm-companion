// Void ("dark") is the default. The user's choice is remembered and applied before the first paint.
// Each palette is one block of colour tokens in tokens.css, selected by `data-theme` on <html>.
// Turning on `auto` ("System (Auto)") switches automatically between the user's chosen Dark and Light pair.

import { loadJson, saveJson } from "./persist";

export const DARK_THEMES = [
  { id: "dark", label: "Void", hint: "Default stealth", group: "dark" },
  { id: "slate", label: "Slate", hint: "Lifted cool slate", group: "dark" },
  { id: "frost", label: "Frost", hint: "Charcoal & ice blue", group: "dark" },
  { id: "pitch", label: "Pitch", hint: "Subtle turf", group: "dark" },
  { id: "board", label: "Tactics Board", hint: "Chalkboard & wood", group: "dark" },
  { id: "chalk", label: "Chalk", hint: "High contrast", group: "dark" },
] as const;

export const LIGHT_THEMES = [
  { id: "light", label: "Stone", hint: "Default airy light", group: "light" },
  { id: "mist", label: "Mist", hint: "Cool slate-blue", group: "light" },
  { id: "sand", label: "Warm Paper", hint: "Editorial cream", group: "light" },
  { id: "turf", label: "Daylight Pitch", hint: "Chalk & turf", group: "light" },
  { id: "whiteboard", label: "Whiteboard Gold", hint: "Dry-erase & wood", group: "light" },
  { id: "paper", label: "Paper", hint: "High contrast", group: "light" },
] as const;

export const THEMES = [
  { id: "system", label: "System", hint: "Follows device", group: "system" },
  ...DARK_THEMES,
  ...LIGHT_THEMES,
] as const;

export const THEME_GROUPS = [
  { id: "system", label: "Automatic" },
  { id: "dark", label: "Dark" },
  { id: "light", label: "Light" },
] as const;

export type DarkPalette = (typeof DARK_THEMES)[number]["id"];
export type LightPalette = (typeof LIGHT_THEMES)[number]["id"];
export type Palette = DarkPalette | LightPalette;
export type Theme = (typeof THEMES)[number]["id"];

/** Stored theme preference: either one fixed `active` palette, or `auto` switching between `dark` and `light`. */
export interface ThemePrefs {
  auto: boolean;
  active: Palette;
  dark: DarkPalette;
  light: LightPalette;
}

export const isDarkPalette = (v: unknown): v is DarkPalette => DARK_THEMES.some((t) => t.id === v);
export const isLightPalette = (v: unknown): v is LightPalette => LIGHT_THEMES.some((t) => t.id === v);
export const isPalette = (v: unknown): v is Palette => isDarkPalette(v) || isLightPalette(v);
export const isTheme = (v: unknown): v is Theme => THEMES.some((t) => t.id === v);

export const DEFAULT_THEME: Palette = "dark";

export const DEFAULT_THEME_PREFS: ThemePrefs = {
  auto: false,
  active: "dark",
  dark: "dark",
  light: "light",
};

export function isThemePrefs(v: unknown): v is ThemePrefs {
  if (!v || typeof v !== "object") return false;
  const o = v as Record<string, unknown>;
  return typeof o.auto === "boolean" && isPalette(o.active) && isDarkPalette(o.dark) && isLightPalette(o.light);
}

/** Converts either a saved ThemePrefs object or a legacy single-string theme into valid ThemePrefs. */
export function normalizeThemePrefs(raw: unknown): ThemePrefs {
  if (isThemePrefs(raw)) return raw;
  if (raw === "system") return { ...DEFAULT_THEME_PREFS, auto: true };
  if (isDarkPalette(raw)) return { auto: false, active: raw, dark: raw, light: DEFAULT_THEME_PREFS.light };
  if (isLightPalette(raw)) return { auto: false, active: raw, dark: DEFAULT_THEME_PREFS.dark, light: raw };
  return DEFAULT_THEME_PREFS;
}

/** Picks a swatch: updates `active` when manual, and always updates that group's preferred Dark/Light slot. */
export function pickPalette(prefs: ThemePrefs, palette: Palette): ThemePrefs {
  if (isDarkPalette(palette)) {
    return {
      ...prefs,
      active: prefs.auto ? prefs.active : palette,
      dark: palette,
    };
  }
  return {
    ...prefs,
    active: prefs.auto ? prefs.active : palette,
    light: palette,
  };
}

/** Toggles automatic OS following; turning it off keeps whichever palette was currently on screen. */
export function toggleAutoTheme(prefs: ThemePrefs, systemIsLight: boolean): ThemePrefs {
  if (prefs.auto) {
    const current = systemIsLight ? prefs.light : prefs.dark;
    return { ...prefs, auto: false, active: current };
  }
  return { ...prefs, auto: true };
}

/** The palette to apply to `<html data-theme="...">`. */
export function resolveThemePrefs(prefs: ThemePrefs, systemIsLight: boolean): Palette {
  if (prefs.auto) return systemIsLight ? prefs.light : prefs.dark;
  return prefs.active;
}

/** Legacy helper kept for direct single-theme resolution. */
export function resolveTheme(theme: Theme, systemIsLight: boolean): Palette {
  if (theme === "system") return systemIsLight ? "light" : "dark";
  return theme;
}

const LIGHT_QUERY = "(prefers-color-scheme: light)";

export function systemPrefersLight(): boolean {
  try {
    return window.matchMedia(LIGHT_QUERY).matches;
  } catch {
    return false;
  }
}

let themeSwitchTimer: number | undefined;

export function applyTheme(prefs: ThemePrefs): void {
  const next = resolveThemePrefs(prefs, systemPrefersLight());
  const root = document.documentElement;
  const prev = root.dataset.theme;
  if (prev && prev !== next && typeof window !== "undefined") {
    const reduced = typeof window.matchMedia === "function" && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (!reduced) {
      root.classList.add("theme-switching");
      window.clearTimeout(themeSwitchTimer);
      themeSwitchTimer = window.setTimeout(() => {
        root.classList.remove("theme-switching");
        themeSwitchTimer = undefined;
      }, 200);
    }
  }
  root.dataset.theme = next;
}

/** Calls `onChange` when the device switches between dark and light. Returns a function that stops it. */
export function watchSystemTheme(onChange: () => void): () => void {
  try {
    const query = window.matchMedia(LIGHT_QUERY);
    query.addEventListener("change", onChange);
    return () => query.removeEventListener("change", onChange);
  } catch {
    return () => {};
  }
}

const isRawStored = (v: unknown): v is ThemePrefs | Theme => isThemePrefs(v) || isTheme(v);

export function loadTheme(): ThemePrefs {
  const raw = loadJson<ThemePrefs | Theme>("theme", DEFAULT_THEME_PREFS, isRawStored);
  return normalizeThemePrefs(raw);
}

export function saveTheme(prefs: ThemePrefs): void {
  saveJson("theme", prefs);
}
