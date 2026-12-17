// What the scan status says, worked out from the scan status. Pure, so it is unit-tested.

import type { ScanStatus } from "../bindings";
import { t } from "../i18n";
import { formatDate, formatNumber } from "./format";
import { translateScanMessage, translateScanStage, translateWarning } from "./warnings";

export type Tone = "busy" | "ok" | "info" | "warn" | "problem";

export interface ScanBarView {
  tone: Tone;
  /** A few words, for the small status in the sidebar. */
  short: string;
  /** The full sentence, for a banner when something went wrong. */
  text: string;
  /** Secondary detail, shown smaller. */
  detail?: string;
  /** 0-1 while a scan runs, for the progress bar. */
  progress?: number;
  /** Whether the update button can be pressed. */
  canUpdate: boolean;
  /** A sentence for a warning banner: the game was read with a layout made for another version. */
  warning?: string;
  /** The technical reason behind a plain message, behind Details and for Copy (the app cannot read this game version). */
  technical?: string;
  /** The save's human managers, one button each, when the scan cannot tell which one is the user. */
  managers?: string[];
}

/** "27.1.0.0" -> "27.1": trailing zero parts dropped, at least two parts kept. */
export function shortVersion(v: string): string {
  const parts = v.split(".");
  while (parts.length > 2 && parts[parts.length - 1] === "0") parts.pop();
  return parts.join(".");
}

/** The game version a layout was made for: "fm27-27.0" -> "27.0" (the id itself if it has no dash). */
export function layoutVersion(id: string): string {
  const dash = id.lastIndexOf("-");
  return dash >= 0 ? id.slice(dash + 1) : id;
}

/** The banner sentence for a scan read with a layout made for another game version (no layout jargon: the
 * pill's tooltip names the layout). */
export function layoutWarning(gameVersion: string): string {
  return t("scan.bar.layoutWarning", { version: shortVersion(gameVersion) });
}

export function describeScan(s: ScanStatus | null, opts?: { hasData?: boolean }): ScanBarView | null {
  if (!s) return null;
  if (s.running) {
    const steps = s.steps || 4;
    const step = Math.max(1, s.step);
    const stage = s.stage ? translateScanStage(step, s.stage) : t("scan.stage.scanning");
    const hasData = opts?.hasData ?? true;
    return {
      tone: "busy",
      short: stage,
      text: `${stage}…`,
      detail: hasData
        ? t("scan.bar.stepWithData", { step, steps })
        : t("scan.bar.stepNoData", { step, steps }),
      progress: Math.min(0.95, (step - 0.5) / steps),
      canUpdate: false,
    };
  }
  const last = s.last;
  if (!last) return null;
  const hasData = opts?.hasData ?? true;
  switch (last.kind) {
    case "done": {
      const bits = [
        last.game_date
          ? t("scan.bar.inGameDate", { date: formatDate(last.game_date) })
          : t("scan.bar.inGameDateUnknown"),
        last.people != null ? t("scan.bar.peopleCount", { count: formatNumber(last.people) }) : null,
      ].filter(Boolean);
      if (last.layout_exact === false) {
        const warning = layoutWarning(last.game_version ?? "?");
        return {
          tone: "warn",
          short: t("scan.bar.newGameVersion"),
          text: warning,
          detail:
            bits.join(" · ") +
            ` · ${t("scan.bar.readWithLayout", { version: layoutVersion(last.layout_id ?? "?") })}`,
          canUpdate: true,
          warning,
        };
      }
      return {
        tone: last.warnings.length > 0 ? "info" : "ok",
        short: t("scan.bar.upToDate"),
        text: last.save
          ? t("scan.bar.upToDateWithSave", { save: last.save })
          : t("scan.bar.upToDateWithGame"),
        detail: [bits.join(" · "), ...last.warnings.map(translateWarning)].join(". "),
        canUpdate: true,
      };
    }
    // With nothing read yet (a first run) there is no last scan to fall back on, so say nothing about one.
    case "game_not_running":
      return {
        tone: "info",
        short: t("scan.bar.gameNotRunning"),
        text: translateScanMessage(last),
        detail: hasData ? t("scan.bar.showingLastScan") : undefined,
        canUpdate: true,
      };
    case "no_save_loaded":
      return {
        tone: "info",
        short: t("scan.bar.noSaveLoaded"),
        text: translateScanMessage(last),
        detail: hasData ? t("scan.bar.showingLastScan") : undefined,
        canUpdate: true,
      };
    case "unreadable_version":
      return {
        tone: "warn",
        short: t("scan.bar.newGameVersion"),
        text: translateScanMessage(last),
        detail: t("scan.bar.nothingChanged"),
        canUpdate: true,
        technical: last.detail ?? "",
      };
    case "choose_manager":
      return {
        tone: "warn",
        short: t("scan.bar.whichManager"),
        text: translateScanMessage(last),
        detail: hasData ? t("scan.bar.showingLastScanUntilPick") : undefined,
        canUpdate: true,
        managers: last.managers,
      };
    case "failed":
      return {
        tone: "problem",
        short: t("scan.bar.scanFailed"),
        text: translateScanMessage(last),
        detail: t("scan.bar.nothingChanged"),
        canUpdate: true,
      };
  }
}
