// "Report a bug": the address of the project's bug form, with the versions the person would otherwise have to look
// up filled in. The diagnostics themselves are copied, not put in the address (it would be too long, and the person
// should see what they post).

/** The project's issues; the app opens nothing else (the Rust side checks it too, `diagnostics::may_open`). */
export const ISSUES_URL = "https://github.com/Infamous701/fm-companion/issues/";

/** The bug form (`.github/ISSUE_TEMPLATE/bug_report.yml`), its version boxes filled in by their ids. */
export function bugReportUrl(appVersion: string, gameVersion: string | null): string {
  const q = new URLSearchParams({ template: "bug_report.yml", app_version: appVersion });
  if (gameVersion) q.set("fm_version", gameVersion);
  return `${ISSUES_URL}new?${q.toString()}`;
}

/** What to say once the report is copied (and, for Report a bug, the form opened). */
export function copiedText(opened: boolean, copied: boolean): string {
  if (!copied) return opened ? "The form is open, but the diagnostics could not be copied: use Copy diagnostics." : "The diagnostics could not be copied.";
  return opened ? "Diagnostics copied: paste them into Logs on the form." : "Diagnostics copied.";
}
