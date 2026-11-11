// Dark is the default; light is an option. The choice is remembered and applied before the first paint.

import { loadJson, saveJson } from "./persist";

export type Theme = "dark" | "light";

export const isTheme = (v: unknown): v is Theme => v === "dark" || v === "light";

export const DEFAULT_THEME: Theme = "dark";

export function applyTheme(theme: Theme): void {
  document.documentElement.dataset.theme = theme;
}

export function loadTheme(): Theme {
  return loadJson<Theme>("theme", DEFAULT_THEME, isTheme);
}

export function saveTheme(theme: Theme): void {
  saveJson("theme", theme);
}
