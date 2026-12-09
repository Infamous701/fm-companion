/** The public, issues-only repo for bug reports and requests (the code repo, public since 2026-12-09, is not linked from the site). */
export const FEEDBACK_REPO = "Infamous701/fm-companion-feedback";

const TEMPLATES = { bug: "bug_report.yml", feature: "feature_request.yml" } as const;

/** The GitHub issue form for a bug report or a feature request. */
export function feedbackUrl(kind: keyof typeof TEMPLATES): string {
  return `https://github.com/${FEEDBACK_REPO}/issues/new?template=${TEMPLATES[kind]}`;
}
