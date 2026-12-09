import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { SETTINGS_PAGES, gameLine, isSettingsPage, loadSettingsPage, pageForKey, saveSettingsPage, versionLine } from "./settingsPages";

/** The tests run without a browser: a small in-memory local storage. */
function memoryStorage() {
  const m = new Map<string, string>();
  return {
    getItem: (k: string) => m.get(k) ?? null,
    setItem: (k: string, v: string) => void m.set(k, v),
    removeItem: (k: string) => void m.delete(k),
    clear: () => m.clear(),
  };
}

describe("settings pages", () => {
  beforeEach(() => vi.stubGlobal("window", { localStorage: memoryStorage() }));
  afterEach(() => vi.unstubAllGlobals());

  it("are General, Appearance and Help & About, in that order", () => {
    expect(SETTINGS_PAGES).toEqual(["general", "appearance", "help"]);
  });

  it("open on General the first time, then on the page last open", () => {
    expect(loadSettingsPage()).toBe("general");
    saveSettingsPage("help");
    expect(loadSettingsPage()).toBe("help");
  });

  it("ignore a stored page that no longer exists", () => {
    window.localStorage.setItem("fmc.settings.page", JSON.stringify("pictures"));
    expect(loadSettingsPage()).toBe("general");
    expect(isSettingsPage("pictures")).toBe(false);
  });

  it("open the removed Game files page as Appearance, where the graphics folder moved", () => {
    window.localStorage.setItem("fmc.settings.page", JSON.stringify("files"));
    expect(loadSettingsPage()).toBe("appearance");
  });

  it("move with the arrow keys, wrapping, and jump with Home and End", () => {
    expect(pageForKey("general", "ArrowDown")).toBe("appearance");
    expect(pageForKey("general", "ArrowRight")).toBe("appearance");
    expect(pageForKey("general", "ArrowUp")).toBe("help");
    expect(pageForKey("help", "ArrowDown")).toBe("general");
    expect(pageForKey("appearance", "Home")).toBe("general");
    expect(pageForKey("appearance", "End")).toBe("help");
    expect(pageForKey("appearance", "Enter")).toBeNull();
  });
});

describe("versionLine", () => {
  it("names the app and, after a scan, the game", () => {
    expect(versionLine("0.1.0", "FM27 27.1.1.0")).toBe("v0.1.0 · FM27 27.1.1.0");
    expect(versionLine("0.1.0", null)).toBe("v0.1.0");
    expect(versionLine(null, null)).toBe("");
  });
});

describe("gameLine", () => {
  it("says whether the app has been checked with the game's version", () => {
    expect(gameLine("FM27 27.1.1.0", true)).toBe("FM27 27.1.1.0 · checked with this version");
    expect(gameLine("FM27 27.2.0.0", false)).toBe("FM27 27.2.0.0 · not yet checked with this version");
    expect(gameLine(null, null)).toBe("No scan yet");
  });
});
