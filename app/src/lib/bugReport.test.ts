import { describe, expect, it } from "vitest";
import { bugReportUrl, copiedText, ISSUES_URL } from "./bugReport";

describe("bugReportUrl", () => {
  it("opens the public feedback repo's bug form with the versions filled in", () => {
    const url = new URL(bugReportUrl("0.1.0", "FM27 27.1.1.0", true));
    expect(ISSUES_URL).toBe("https://github.com/Infamous701/fm-companion-feedback/issues/");
    expect(url.href.startsWith(`${ISSUES_URL}new?`)).toBe(true);
    expect(url.searchParams.get("template")).toBe("bug_report.yml");
    expect(url.searchParams.get("app_version")).toBe("0.1.0");
    expect(url.searchParams.get("fm_version")).toBe("FM27 27.1.1.0");
  });

  it("answers the banner question from the layout match", () => {
    expect(new URL(bugReportUrl("0.1.0", "FM27 27.1.1.0", true)).searchParams.get("layout")).toBe("No");
    expect(new URL(bugReportUrl("0.1.0", "FM27 27.2.0.0", false)).searchParams.get("layout")).toBe("Yes");
  });

  it("leaves the game version and the banner for the person when no scan has read them", () => {
    const q = new URL(bugReportUrl("0.1.0", null, null)).searchParams;
    expect(q.has("fm_version")).toBe(false);
    expect(q.has("layout")).toBe(false);
    expect(q.has("platform")).toBe(false);
  });

  it("has no spaces or quotes, which the app refuses to open", () => {
    expect(bugReportUrl("0.1.0", "FM27 27.1.1.0", false)).not.toMatch(/[\s"]/);
  });
});

describe("copiedText", () => {
  it("says where to paste", () => {
    expect(copiedText(true, true)).toBe("Diagnostics copied: paste them into “Log or error message” on the form.");
    expect(copiedText(false, true)).toBe("Diagnostics copied.");
    expect(copiedText(true, false)).toMatch(/could not be copied/);
  });
});
