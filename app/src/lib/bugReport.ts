// "Report a bug": the address of the bug form in the public feedback repo (bug reports go there, not to the code repo), with what the
// person would otherwise have to look up filled in. The diagnostics themselves are copied, not put in the address (it
// would be too long, and the person should see what they post).

/** The feedback repo's issues; the app opens nothing else (the Rust side checks it too, `diagnostics::may_open`). */
export const ISSUES_URL = "https://github.com/Infamous701/fm-companion-feedback/issues/";

/**
 * The bug form (`bug_report.yml` in `Infamous701/fm-companion-feedback`), filled in by its field ids: the app's
 * version, the game's version, and `layout`, its question whether the amber "New game version" banner showed (an
 * exact layout match means no banner). Without a scan the game's version and the banner are left for the person.
 * The platform (Steam, Xbox, Epic) is left for the person too: the app does not know it.
 */
export function bugReportUrl(appVersion: string, gameVersion: string | null, layoutExact: boolean | null): string {
  const q = new URLSearchParams({ template: "bug_report.yml", app_version: appVersion });
  if (gameVersion) q.set("fm_version", gameVersion);
  if (layoutExact !== null) q.set("layout", layoutExact ? "No" : "Yes");
  return `${ISSUES_URL}new?${q.toString()}`;
}

/** What to say once the report is copied (and, for Report a bug, the form opened). */
export function copiedText(opened: boolean, copied: boolean): string {
  if (!copied) return opened ? "The form is open, but the diagnostics could not be copied: use Copy diagnostics." : "The diagnostics could not be copied.";
  return opened ? "Diagnostics copied: paste them into “Log or error message” on the form." : "Diagnostics copied.";
}
