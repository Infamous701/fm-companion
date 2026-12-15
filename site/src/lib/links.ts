/** The public code repo (MIT, public since 2026-12-09); bug reports and requests go to its issues. */
export const REPO = "Infamous701/fm-companion";

/** The code repo's home page on GitHub. */
export const SOURCE_URL = `https://github.com/${REPO}`;

/** The project's Ko-fi support page. */
export const SUPPORT_URL = "https://ko-fi.com/manosankardev";

const TEMPLATES = { bug: "bug_report.yml", feature: "feature_request.yml" } as const;

/** The GitHub issue form for a bug report or a feature request. */
export function feedbackUrl(kind: keyof typeof TEMPLATES): string {
  return `${SOURCE_URL}/issues/new?template=${TEMPLATES[kind]}`;
}
