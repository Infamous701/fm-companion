import { describe, expect, it } from "vitest";
import {
  compareVersions,
  downloadHref,
  formatSize,
  installerName,
  latestRelease,
  olderReleases,
  type Release,
} from "../src/lib/releases";

const r = (version: string, prerelease: boolean): Release => ({ version, date: "2027-01-01", prerelease, fm: "FM27" });

describe("latestRelease", () => {
  it("is null when nothing is released", () => {
    expect(latestRelease([])).toBeNull();
  });
  it("offers the newest prerelease when only prereleases exist", () => {
    expect(latestRelease([r("0.9.0-beta.1", true), r("0.9.0-beta.2", true)])!.version).toBe("0.9.0-beta.2");
  });
  it("prefers a full release over a newer prerelease", () => {
    expect(latestRelease([r("0.9.0", false), r("0.10.0-beta.1", true)])!.version).toBe("0.9.0");
  });
  it("orders version parts as numbers, not strings", () => {
    expect(latestRelease([r("0.9.0", false), r("0.10.0", false)])!.version).toBe("0.10.0");
  });
  it("orders beta.10 after beta.2", () => {
    expect(latestRelease([r("0.9.0-beta.10", true), r("0.9.0-beta.2", true)])!.version).toBe("0.9.0-beta.10");
  });
});

describe("compareVersions", () => {
  it("puts a prerelease below its release", () => {
    expect(compareVersions("0.9.0-beta.1", "0.9.0")).toBeLessThan(0);
    expect(compareVersions("0.9.0", "0.9.0")).toBe(0);
  });
});

describe("olderReleases", () => {
  it("lists every other release, newest first", () => {
    const all = [r("0.9.0-beta.1", true), r("0.9.0", false), r("0.9.0-beta.2", true)];
    expect(olderReleases(all, all[1]).map((x) => x.version)).toEqual(["0.9.0-beta.2", "0.9.0-beta.1"]);
  });
});

describe("file names", () => {
  it("names the installers", () => {
    expect(installerName("0.9.0", "exe")).toBe("fm-companion-0.9.0-setup.exe");
    expect(installerName("0.9.0", "msi")).toBe("fm-companion-0.9.0.msi");
  });
  it("serves them from /download/", () => {
    expect(downloadHref("fm-companion-0.9.0.msi")).toBe("/download/fm-companion-0.9.0.msi");
  });
});

describe("formatSize", () => {
  it("shows megabytes with one decimal", () => {
    expect(formatSize(9_437_184)).toBe("9.0 MB");
  });
  it("shows small files in kilobytes", () => {
    expect(formatSize(2_048)).toBe("2 KB");
  });
});
