// What the start screen shows while the app opens: which steps are done, whether the app is ready, and whether
// there is no game data yet (a first run, so the screen turns into a welcome). Pure, so it is unit-tested.

import type { AppSummary, ScanFinished, ScanStatus } from "../bindings";
import { formatDate } from "./format";
import { describeScan } from "./scanBar";

export interface StartStep {
  label: string;
  done: boolean;
  failed?: boolean;
}

export interface StartView {
  steps: StartStep[];
  /** Everything the app needs to show its first screen has arrived (or the database could not be opened). */
  ready: boolean;
  /** The database opened but holds no people: nothing has been scanned yet. */
  empty: boolean;
  /** What the game scan is doing, in a few words, once it is known. */
  scanLine: string | null;
}

/** The line the start screen greets a returning user with: who is managing, where, and the in-game date. Null when
 *  nothing has been scanned yet (or the manager is unknown). */
export function greeting(summary: AppSummary | null): { title: string; detail: string | null } | null {
  const scan = summary?.summary.latest_scan;
  if (!scan) return null;
  const manager = scan.manager_name.trim();
  const detail = [scan.my_club, scan.game_date ? formatDate(scan.game_date) : null].filter(Boolean).join(" · ");
  return { title: manager ? `Welcome back, ${manager}` : "Welcome back", detail: detail || null };
}

export function describeStartup(input: {
  settingsLoaded: boolean;
  summary: AppSummary | null;
  /** The database could not be opened: the screens show the reason, so the start screen steps aside. */
  summaryFailed: boolean;
  scan: ScanStatus | null;
}): StartView {
  const { settingsLoaded, summary, summaryFailed, scan } = input;
  const opened = summary !== null || summaryFailed;
  const scanKnown = scan !== null;
  const steps: StartStep[] = [
    { label: "Opening the database", done: summary !== null, failed: summaryFailed },
    { label: "Loading your settings", done: settingsLoaded },
    { label: "Looking for Football Manager", done: scanKnown },
  ];
  return {
    steps,
    ready: opened && settingsLoaded,
    empty: summary !== null && summary.summary.people === 0,
    scanLine: describeScan(scan)?.short ?? (scan?.running ? "Scanning the game" : null),
  };
}

/** How often the first-run welcome looks for the game while it is not running. */
export const GAME_WATCH_MS = 3000;

/** The line the welcome shows once the game has started, before anything has been read. */
export const GAME_FOUND_TEXT = "Football Manager is running. Load your save, then press Update from the game.";

/**
 * The first-run welcome and the game: while the last check found Football Manager not running, the welcome watches
 * for it (`watch`) and leads with "Continue without data", since Update can't read anything yet; once the game is
 * seen (`found`) it says to load a save and leads with Update again. Any other state leads with Update.
 */
export function welcomeGame(input: {
  lastKind: ScanFinished["kind"] | undefined;
  /** What the last look at the process list said; null before the first look. */
  running: boolean | null;
  scanning: boolean;
}): { watch: boolean; found: boolean; lead: "update" | "continue" } {
  const notRunning = !input.scanning && input.lastKind === "game_not_running";
  const found = notRunning && input.running === true;
  return { watch: notRunning && !found, found, lead: notRunning && !found ? "continue" : "update" };
}
