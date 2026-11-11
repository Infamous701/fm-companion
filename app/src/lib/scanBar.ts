// What the scan status says, worked out from the scan status. Pure, so it is unit-tested.

import type { ScanStatus } from "../bindings";
import { formatDate, formatNumber } from "./format";

export type Tone = "busy" | "ok" | "info" | "problem";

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
}

export function describeScan(s: ScanStatus | null): ScanBarView | null {
  if (!s) return null;
  if (s.running) {
    const steps = s.steps || 4;
    const stage = s.stage ?? "Scanning the game";
    return {
      tone: "busy",
      short: stage,
      text: `${stage}…`,
      detail: `Step ${Math.max(1, s.step)} of ${steps}. The data stays usable meanwhile.`,
      progress: Math.max(0, s.step - 1) / steps,
      canUpdate: false,
    };
  }
  const last = s.last;
  if (!last) return null;
  switch (last.kind) {
    case "done": {
      const bits = [
        last.game_date ? `In-game ${formatDate(last.game_date)}` : "In-game date unknown",
        last.people != null ? `${formatNumber(last.people)} people` : null,
      ].filter(Boolean);
      return {
        tone: last.warnings.length > 0 ? "info" : "ok",
        short: "Up to date",
        text: `Up to date with the game${last.save ? `: ${last.save}` : ""}`,
        detail: bits.join(" · ") + (last.warnings.length > 0 ? ` · ${last.warnings.length} warning(s), see app.log` : ""),
        canUpdate: true,
      };
    }
    case "game_not_running":
      return { tone: "info", short: "FM is not running", text: last.message, detail: "Showing the last scan.", canUpdate: true };
    case "no_save_loaded":
      return { tone: "info", short: "No save loaded", text: last.message, detail: "Showing the last scan.", canUpdate: true };
    case "failed":
      return { tone: "problem", short: "Scan failed", text: last.message, detail: "Nothing was changed.", canUpdate: true };
  }
}
