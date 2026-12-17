import { afterEach, describe, expect, it, vi } from "vitest";
import type { UpdateInfo } from "../bindings";
import { bannerShows, createUpdateStore, loadAutoCheck, parseReleaseNotes, percent, saveAutoCheck, shouldCheckAtStart, statusText, type UpdateBackend } from "./updates";

const info: UpdateInfo = { version: "0.9.1", current_version: "0.9.0", notes: null };

function store(backend: Partial<UpdateBackend>) {
  return createUpdateStore({ check: async () => null, install: async () => true, ...backend });
}

describe("checking", () => {
  it("offers a newer version, or says this is the newest", async () => {
    const s = store({ check: async () => info });
    await s.check();
    expect(s.get()).toEqual({ kind: "available", info });
    const none = store({});
    await none.check();
    expect(none.get()).toEqual({ kind: "current" });
  });

  it("says why a check failed, unless it was the quiet one at start-up", async () => {
    const s = store({ check: async () => Promise.reject(new Error("offline")) });
    await s.check();
    expect(s.get()).toEqual({ kind: "error", message: "offline" });
    expect(statusText(s.get())).toBe("Could not reach the website. Try again later.");
    const quiet = store({ check: async () => Promise.reject(new Error("offline")) });
    await quiet.check(true);
    expect(quiet.get()).toEqual({ kind: "idle" });
  });
});

describe("installing", () => {
  it("shows the download's progress, and keeps the version on offer when the install fails", async () => {
    let fail!: (e: Error) => void;
    const s = store({ check: async () => info, install: () => new Promise((_, reject) => (fail = reject)) });
    await s.check();
    const done = s.install();
    expect(s.get().kind).toBe("installing");
    s.progress({ downloaded: 512, total: 2048 });
    expect(statusText(s.get())).toBe("Downloading version 0.9.1… 25%");
    fail(new Error("bad signature"));
    await done;
    expect(s.get()).toEqual({ kind: "error", message: "bad signature", info });
    expect(bannerShows(s.get(), null)).toBe(true);
    // Later puts it back on offer in Settings, out of the banner
    s.dismiss();
    expect(s.get()).toEqual({ kind: "available", info });
    expect(bannerShows(s.get(), s.dismissed())).toBe(false);
  });

  it("does nothing without a version on offer", async () => {
    const install = vi.fn(async () => true);
    const s = store({ install });
    await s.install();
    expect(install).not.toHaveBeenCalled();
  });
});

describe("the banner", () => {
  it("shows a version on offer until Later, and every install", async () => {
    const s = store({ check: async () => info });
    await s.check();
    expect(bannerShows(s.get(), s.dismissed())).toBe(true);
    s.dismiss();
    expect(s.dismissed()).toBe("0.9.1");
    expect(bannerShows(s.get(), s.dismissed())).toBe(false);
    expect(bannerShows({ kind: "installing", info, progress: null }, "0.9.1")).toBe(true);
    expect(bannerShows({ kind: "current" }, null)).toBe(false);
    expect(bannerShows({ kind: "error", message: "offline" }, null)).toBe(false);
  });
});

describe("words and numbers", () => {
  it("names the versions", () => {
    expect(statusText({ kind: "available", info })).toBe("Version 0.9.1 is available (you have 0.9.0).");
    expect(statusText({ kind: "current" })).toBe("You have the newest version.");
    expect(statusText({ kind: "installing", info, progress: null })).toBe("Downloading version 0.9.1…");
  });

  it("gives a whole percentage only when the size is known", () => {
    expect(percent({ downloaded: 1, total: 3 })).toBe(33);
    expect(percent({ downloaded: 5, total: null })).toBeNull();
    expect(percent(null)).toBeNull();
    expect(percent({ downloaded: 9, total: 4 })).toBe(100);
  });
});

describe("checking at start-up", () => {
  afterEach(() => vi.unstubAllGlobals());

  it("happens in a built app with the setting on, which it is unless turned off", () => {
    const m = new Map<string, string>();
    vi.stubGlobal("window", { localStorage: { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v) } });
    expect(loadAutoCheck()).toBe(true);
    saveAutoCheck(false);
    expect(loadAutoCheck()).toBe(false);
    expect(shouldCheckAtStart(false, true)).toBe(true);
    expect(shouldCheckAtStart(true, true)).toBe(false);
    expect(shouldCheckAtStart(false, false)).toBe(false);
  });
});

describe("release notes", () => {
  it("extracts bullet and plain lines while ignoring empty and changelog-URL-only lines", () => {
    expect(parseReleaseNotes(null)).toEqual([]);
    expect(parseReleaseNotes("")).toEqual([]);
    expect(parseReleaseNotes("What's new: https://fmcompanion.pages.dev/changelog/")).toEqual([]);
    expect(
      parseReleaseNotes(
        "- Save rename detection and merge\n* Tactics Board & Whiteboard Gold themes\n• Squad Staff 4-card overview\nWhat's new: https://fmcompanion.pages.dev/changelog/\n",
      ),
    ).toEqual([
      "Save rename detection and merge",
      "Tactics Board & Whiteboard Gold themes",
      "Squad Staff 4-card overview",
    ]);
  });
});
