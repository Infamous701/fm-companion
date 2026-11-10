// What the scan bar says, worked out from the scan status. Pure, so it is unit-tested.

import type { ScanStatus } from "../bindings";
import { formatDate, formatNumber } from "./format";

export type Tone = "busy" | "ok" | "info" | "problem";

export interface ScanBarView {
  tone: Tone;
  /** The main sentence. */
  text: string;
  /** Secondary detail, shown smaller. */
  detail?: string;
  /** 0-1 while a scan runs, for the progress bar. */
  progress?: number;
  /** Whether the Update button can be pressed. */
  canUpdate: boolean;
}

export function describeScan(s: ScanStatus | null): ScanBarView | null {
  if (!s) return null;
  if (s.running) {
    const steps = s.steps || 4;
    return {
      tone: "busy",
      text: `${s.stage ?? "Scanning the game"}…`,
      detail: `Step ${Math.max(1, s.step)} of ${steps}. The data below stays usable meanwhile.`,
      progress: Math.max(0, s.step - 1) / steps,
      canUpdate: false,
    };
  }
  const last = s.last;
  if (!last) return null;
  switch (last.kind) {
    case "done": {
      const bits = [
        last.game_date ? `in-game ${formatDate(last.game_date)}` : "in-game date unknown",
        last.people != null ? `${formatNumber(last.people)} people` : null,
        last.seconds != null ? `${Math.round(last.seconds)} s` : null,
      ].filter(Boolean);
      return {
        tone: last.warnings.length > 0 ? "info" : "ok",
        text: `Up to date with the game${last.save ? `: ${last.save}` : ""}`,
        detail: bits.join(" · ") + (last.warnings.length > 0 ? ` · ${last.warnings.length} warning(s), see app.log` : ""),
        canUpdate: true,
      };
    }
    case "game_not_running":
    case "no_save_loaded":
      return { tone: "info", text: last.message, canUpdate: true };
    case "failed":
      return { tone: "problem", text: last.message, canUpdate: true };
  }
}
