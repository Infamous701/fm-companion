import { describe, expect, it } from "vitest";
import { bugReportUrl, copiedText, ISSUES_URL } from "./bugReport";

describe("bugReportUrl", () => {
  it("opens the bug form with both versions filled in", () => {
    const url = new URL(bugReportUrl("0.1.0", "FM27 27.1.1.0"));
    expect(url.href.startsWith(`${ISSUES_URL}new?`)).toBe(true);
    expect(url.searchParams.get("template")).toBe("bug_report.yml");
    expect(url.searchParams.get("app_version")).toBe("0.1.0");
    expect(url.searchParams.get("fm_version")).toBe("FM27 27.1.1.0");
  });

  it("leaves the game version for the person when no scan has read it", () => {
    expect(new URL(bugReportUrl("0.1.0", null)).searchParams.has("fm_version")).toBe(false);
  });

  it("has no spaces or quotes, which the app refuses to open", () => {
    expect(bugReportUrl("0.1.0", "FM27 27.1.1.0")).not.toMatch(/[\s"]/);
  });
});

describe("copiedText", () => {
  it("says where to paste", () => {
    expect(copiedText(true, true)).toBe("Diagnostics copied: paste them into Logs on the form.");
    expect(copiedText(false, true)).toBe("Diagnostics copied.");
    expect(copiedText(true, false)).toMatch(/could not be copied/);
  });
});
