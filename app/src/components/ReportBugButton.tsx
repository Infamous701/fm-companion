import { useState } from "react";
import { useTranslation } from "../i18n";
import { api } from "../lib/api";
import { bugReportUrl, copiedText } from "../lib/bugReport";
import { copyText } from "../lib/clipboard";
import type { Diagnostics } from "../bindings";

/**
 * Report a bug: copies the diagnostics (versions, latest scan, the last log lines, private details left out) and opens
 * the bug form on GitHub with the versions filled in. Returns what to tell the person, and the diagnostics.
 */
export async function reportBug(): Promise<{ text: string; diagnostics: Diagnostics }> {
  const d = await api.diagnostics();
  const copied = await copyText(d.text);
  await api.openIssues(bugReportUrl(d.app_version, d.game_version, d.layout_exact));
  return { text: copiedText(true, copied), diagnostics: d };
}

/**
 * A "Report a bug" button for a banner: does {@link reportBug} and hands `onNote` what to tell the person (the
 * diagnostics copied and where to paste them, or why it could not), for the banner to show under its message.
 */
export function ReportBugButton({ onNote }: { onNote: (text: string) => void }) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  const click = async () => {
    setBusy(true);
    try {
      onNote((await reportBug()).text);
    } catch (e) {
      onNote(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <button type="button" className="btn quiet" disabled={busy} onClick={() => void click()}>
      {t("settings.help.reportBug")}
    </button>
  );
}
