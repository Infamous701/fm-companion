import { describe, expect, it } from "vitest";
import {
  compareVersions,
  downloadOffer,
  downloadHref,
  formatSize,
  installerName,
  latestRelease,
  olderReleases,
  type Release,
  updateManifest,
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
  it("names the installer", () => {
    expect(installerName("0.9.0")).toBe("fm-companion-0.9.0-setup.exe");
  });
  it("serves it from /download/", () => {
    expect(downloadHref("fm-companion-0.9.0-setup.exe")).toBe("/download/fm-companion-0.9.0-setup.exe");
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

describe("downloadOffer", () => {
  const exe = (v: string) => ({ name: `fm-companion-${v}-setup.exe`, bytes: 10, sha256: "a" });
  it("offers nothing when nothing is released", () => {
    expect(downloadOffer([], {})).toBeNull();
  });
  it("offers nothing for a listed release without files", () => {
    expect(downloadOffer([r("0.9.0", false)], {})).toBeNull();
  });
  it("offers the release's installer", () => {
    expect(downloadOffer([r("0.9.0-beta.1", true)], { "0.9.0-beta.1": { exe: exe("0.9.0-beta.1") } })).toEqual({
      release: r("0.9.0-beta.1", true),
      exe: exe("0.9.0-beta.1"),
    });
  });
  it("falls back to an older release when the newest has no files", () => {
    const offer = downloadOffer([r("0.9.0", false), r("0.9.1", false)], { "0.9.0": { exe: exe("0.9.0") } });
    expect(offer?.release.version).toBe("0.9.0");
  });
  it("prefers a full release with files over a newer beta", () => {
    const offer = downloadOffer([r("0.9.0", false), r("0.10.0-beta.1", true)], {
      "0.9.0": { exe: exe("0.9.0") },
      "0.10.0-beta.1": { exe: exe("0.10.0-beta.1") },
    });
    expect(offer?.release.version).toBe("0.9.0");
  });
});

describe("updateManifest", () => {
  const site = "https://fmcompanion.pages.dev";
  const file = (version: string, signature?: string) => ({
    exe: { name: installerName(version), bytes: 1, sha256: "x", ...(signature ? { signature } : {}) },
  });

  it("offers the app the download button's release, with its signature and full address", () => {
    const m = updateManifest([r("0.9.0", false), r("0.9.1", false)], { "0.9.0": file("0.9.0", "old"), "0.9.1": file("0.9.1", "sig") }, site);
    expect(m).toEqual({
      version: "0.9.1",
      notes: "What's new: https://fmcompanion.pages.dev/changelog/",
      pub_date: "2027-01-01T00:00:00Z",
      platforms: { "windows-x86_64": { signature: "sig", url: "https://fmcompanion.pages.dev/download/fm-companion-0.9.1-setup.exe" } },
    });
  });

  it("includes bulleted release notes above the changelog link when provided", () => {
    const withNotes = { ...r("0.9.2", false), notes: ["Five languages", "Release notes in banner"] };
    const m = updateManifest([withNotes], { "0.9.2": file("0.9.2", "sig") }, site);
    expect(m?.notes).toBe("- Five languages\n- Release notes in banner\nWhat's new: https://fmcompanion.pages.dev/changelog/");
  });

  it("skips releases without a signature, and is null when none has one", () => {
    expect(updateManifest([r("0.9.0", false), r("0.9.1", false)], { "0.9.0": file("0.9.0", "old"), "0.9.1": file("0.9.1") }, site)?.version).toBe("0.9.0");
    expect(updateManifest([r("0.9.0", false)], { "0.9.0": file("0.9.0") }, site)).toBeNull();
    expect(updateManifest([], {}, site)).toBeNull();
  });
});
