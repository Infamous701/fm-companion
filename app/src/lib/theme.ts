// Dark is the default. The choice is remembered and applied before the first paint.
// Each theme is one block of colour tokens in styles.css, selected by `data-theme` on <html>.
// "system" is not a palette: it picks dark or light from the device's setting.

import { loadJson, saveJson } from "./persist";

export const THEMES = [
  { id: "system", label: "System (light / dark)", group: "system" },
  { id: "dark", label: "Dark", group: "dark" },
  { id: "ember", label: "Ember", group: "dark" },
  { id: "violet", label: "Violet night", group: "dark" },
  { id: "blue", label: "Matchday blue", group: "dark" },
  { id: "chalk", label: "Chalk (high contrast)", group: "dark" },
  { id: "light", label: "Light", group: "light" },
  { id: "sand", label: "Sand", group: "light" },
  { id: "lavender", label: "Lavender", group: "light" },
  { id: "sky", label: "Sky", group: "light" },
  { id: "paper", label: "Paper (high contrast)", group: "light" },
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

/** The palette to show for a theme: "system" becomes light or dark, everything else is itself. */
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
