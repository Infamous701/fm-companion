// The Settings dialog's pages: their order, names, and the page last open (kept per viewer in local storage).

import { t } from "../i18n";
import { loadJson, saveJson } from "./persist";

export const SETTINGS_PAGES = ["general", "appearance", "help"] as const;
export type SettingsPage = (typeof SETTINGS_PAGES)[number];

/** The name in the sidebar and the page's heading. */
export const SETTINGS_PAGE_NAMES: Record<SettingsPage, string> = {
  general: "General",
  appearance: "Appearance",
  help: "Help & About",
};

export function settingsPageName(p: SettingsPage): string {
  return t(`settings.pages.${p}`);
}

const KEY = "settings.page";

export function isSettingsPage(v: unknown): v is SettingsPage {
  return typeof v === "string" && (SETTINGS_PAGES as readonly string[]).includes(v);
}

/** The page last open, or General the first time. */
export function loadSettingsPage(): SettingsPage {
  const stored = loadJson<string>(KEY, "general", (v): v is string => typeof v === "string");
  // the Game files page (the graphics folder) became part of Appearance
  if (stored === "files") return "appearance";
  return isSettingsPage(stored) ? stored : "general";
}

export function saveSettingsPage(page: SettingsPage): void {
  saveJson(KEY, page);
}

/** The page an arrow key (or Home / End) moves to in the sidebar; `null` for any other key. Up/Down and Left/Right both move. */
export function pageForKey(current: SettingsPage, key: string): SettingsPage | null {
  const i = SETTINGS_PAGES.indexOf(current);
  const n = SETTINGS_PAGES.length;
  switch (key) {
    case "ArrowDown":
    case "ArrowRight":
      return SETTINGS_PAGES[(i + 1) % n];
    case "ArrowUp":
    case "ArrowLeft":
      return SETTINGS_PAGES[(i - 1 + n) % n];
    case "Home":
      return SETTINGS_PAGES[0];
    case "End":
      return SETTINGS_PAGES[n - 1];
    default:
      return null;
  }
}

/** The line at the foot of the sidebar: "v0.1.0 · FM27 27.1.1.0", or only the app before any scan. */
export function versionLine(appVersion: string | null, gameVersion: string | null): string {
  if (!appVersion) return "";
  return gameVersion ? `v${appVersion} · ${gameVersion}` : `v${appVersion}`;
}

/** The About block's game line: the version and how well the layout matched it. */
export function gameLine(gameVersion: string | null, layoutExact: boolean | null): string {
  if (!gameVersion) return t("settings.noScanYet");
  if (layoutExact === null) return gameVersion;
  return `${gameVersion} · ${layoutExact ? t("settings.versionChecked") : t("settings.versionUnchecked")}`;
}
