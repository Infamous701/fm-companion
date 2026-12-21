// Translates Rust-originated scan warnings, stage labels, and scan-finish messages into the active locale.
// SQLite, diagnostics.rs and app.log keep the canonical English sentences; the UI translates them on display
// so older scans already stored in fm-companion.db localize automatically too.

import type { ScanFinished } from "../bindings";
import { t } from "../i18n";

const EXACT_WARNINGS: Record<string, string> = {
  "The in-game date could not be read, so ages, contract lengths and season figures may be a little off.":
    "warnings.game_date",
  "The save's name could not be read, so this scan was matched to your career by your manager's name.":
    "warnings.save_name",
  "Season statistics could not be read this time, so Top Performers and the season columns are empty until the next scan.":
    "warnings.season_stats",
  "Your tactic could not be saved, so the Squad screen may show an older one.":
    "warnings.tactic_not_stored",
};

const MANAGER_NOT_FOUND_RE =
  /^No manager called "(.+)" is in this save, so it was read as (.+)'s, the only human manager with a club\.$/;
const SAVE_ADOPTED_RE =
  /^The career of (.+) is now known by its save name, "(.+)"; its shortlists, notes and history stay with it\. If this is a different career, they can be moved back later\.$/;

/** Translates a single scan warning from Rust/SQLite into the active locale, leaving unknown text unchanged. */
export function translateWarning(raw: string): string {
  const exactKey = EXACT_WARNINGS[raw];
  if (exactKey) return t(exactKey);

  const mNotFound = MANAGER_NOT_FOUND_RE.exec(raw);
  if (mNotFound) {
    return t("warnings.manager_not_found", { name: mNotFound[1], used: mNotFound[2] });
  }

  const mAdopted = SAVE_ADOPTED_RE.exec(raw);
  if (mAdopted) {
    return t("warnings.save_adopted", { manager: mAdopted[1], save_name: mAdopted[2] });
  }

  return raw;
}

const STAGE_EXACT: Record<string, string> = {
  "Connecting to Football Manager": "scan.stage.attaching",
  "Finding game data": "scan.stage.finding",
  "Reading players, staff and clubs": "scan.stage.reading",
  "Saving to database": "scan.stage.writing",
};

const STAGE_BY_STEP: Record<number, string> = {
  1: "scan.stage.attaching",
  2: "scan.stage.finding",
  3: "scan.stage.reading",
  4: "scan.stage.writing",
};

/** Translates the running scan's stage label, matching the exact label first and falling back to step index. */
export function translateScanStage(step: number, stage: string | null | undefined): string {
  if (stage) {
    const exact = STAGE_EXACT[stage];
    return exact ? t(exact) : stage;
  }
  const byStep = STAGE_BY_STEP[step];
  return byStep ? t(byStep) : t("scan.stage.scanning");
}

const READ_DONE_RE = /^Read (\d+) people and (\d+) clubs from the game\.$/;
const UNREADABLE_VER_RE =
  /^This version of the app can't read Football Manager (.+) yet\. Your data from the last scan is kept; an app update will fix this\.$/;
const FAILED_RE = /^The scan failed and nothing was changed: (.+)$/s;

/** Translates `ScanFinished.message` into the active locale, falling back to `last.message` for unknown text. */
export function translateScanMessage(last: Pick<ScanFinished, "kind" | "message">): string {
  const msg = last.message;
  switch (last.kind) {
    case "done": {
      if (msg === "Save unchanged since last scan. Click Update to read live memory.") {
        return t("scan.finished.unchanged");
      }
      const m = READ_DONE_RE.exec(msg);
      if (m) return t("scan.finished.read", { people: m[1], clubs: m[2] });
      return msg;
    }
    case "game_not_running":
      return msg === "Football Manager is not running." ? t("scan.finished.gameNotRunning") : msg;
    case "no_save_loaded":
      return msg ===
        "Football Manager is running but no save is loaded yet. Once your save is open, press Update from the game."
        ? t("scan.finished.noSaveLoaded")
        : msg;
    case "unreadable_version": {
      const m = UNREADABLE_VER_RE.exec(msg);
      return m ? t("scan.finished.unreadableVersion", { version: m[1] }) : msg;
    }
    case "failed": {
      // Only the reason: the banner's heading says the scan failed and `scan.bar.nothingChanged` that nothing changed,
      // so the full sentence would say both twice. The reason is the scanner's own (English) text.
      const reason = FAILED_RE.exec(msg)?.[1] ?? msg;
      return reason.charAt(0).toUpperCase() + reason.slice(1);
    }
    default:
      return msg;
  }
}
