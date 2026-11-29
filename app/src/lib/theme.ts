// Dark (Void) is the default. The choice is remembered and applied before the first paint.
// Each theme is one block of colour tokens in styles.css, selected by `data-theme` on <html>.
// "system" is not a palette: it picks Void (dark) or Stone (light) from the device's setting.

import { loadJson, saveJson } from "./persist";

export const THEMES = [
  { id: "system", label: "System", hint: "Follows device", group: "system" },
  { id: "dark", label: "Void", hint: "Default stealth", group: "dark" },
  { id: "slate", label: "Slate", hint: "Lifted cool slate", group: "dark" },
  { id: "frost", label: "Frost", hint: "Charcoal & ice blue", group: "dark" },
  { id: "pitch", label: "Pitch", hint: "Subtle turf", group: "dark" },
  { id: "chalk", label: "Chalk", hint: "High contrast", group: "dark" },
  { id: "light", label: "Stone", hint: "Default airy light", group: "light" },
  { id: "mist", label: "Mist", hint: "Cool slate-blue", group: "light" },
  { id: "sand", label: "Warm Paper", hint: "Editorial cream", group: "light" },
  { id: "turf", label: "Daylight Pitch", hint: "Chalk & turf", group: "light" },
  { id: "paper", label: "Paper", hint: "High contrast", group: "light" },
] as const;

/** The picker lists themes under these headings. */
export const THEME_GROUPS = [
  { id: "system", label: "Automatic" },
  { id: "dark", label: "Dark themes" },
  { id: "light", label: "Light themes" },
] as const;

export type Theme = (typeof THEMES)[number]["id"];

/** A theme that has its own palette in styles.css. */
export type Palette = Exclude<Theme, "system">;

export const isTheme = (v: unknown): v is Theme => THEMES.some((t) => t.id === v);

export const DEFAULT_THEME: Theme = "dark";

/** The palette to show for a theme: "system" becomes light (Stone) or dark (Void), everything else is itself. */
export function resolveTheme(theme: Theme, systemPrefersLight: boolean): Palette {
  if (theme === "system") return systemPrefersLight ? "light" : "dark";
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

export function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = resolveTheme(theme, systemPrefersLight());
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

export function loadTheme(): Theme {
  return loadJson<Theme>("theme", DEFAULT_THEME, isTheme);
}

export function saveTheme(theme: Theme): void {
  saveJson("theme", theme);
}
