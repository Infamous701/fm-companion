import { describe, expect, it } from "vitest";
import type { ScanFinished, ScanStatus } from "../bindings";
import { describeScan, layoutVersion, shortVersion } from "./scanBar";

const idle: ScanStatus = { running: false, stage: null, step: 0, steps: 4, last: null };
const finished = (over: Partial<ScanFinished>): ScanFinished => ({
  kind: "done",
  message: "m",
  game_date: "2030-06-21",
  people: 339335,
  seconds: 48.2,
  save: "G Infamous (Aveley)",
  warnings: [],
  game_version: "27.1.0.0",
  layout_id: "fm27-27.1",
  layout_exact: true,
  detail: null,
  managers: [],
  ...over,
});

describe("scan bar", () => {
  it("says nothing before the first scan ends", () => {
    expect(describeScan(null)).toBeNull();
    expect(describeScan(idle)).toBeNull();
  });

  it("shows the phase and a progress fraction while scanning, and disables Update", () => {
    const v1 = describeScan({ ...idle, running: true, stage: "Connecting", step: 1 }, { hasData: false })!;
    expect(v1.progress).toBeGreaterThan(0);
    expect(v1.detail).toBe("Step 1 of 4.");
    const v = describeScan({ ...idle, running: true, stage: "Reading players, staff and clubs", step: 3 })!;
    expect(v.tone).toBe("busy");
    expect(v.text).toBe("Reading players, staff and clubs…");
    expect(v.short).toBe("Reading players, staff and clubs");
    expect(v.detail).toContain("Step 3 of 4");
    expect(v.progress).toBe(0.625);
    expect(v.canUpdate).toBe(false);
  });

  it("reports a finished scan with the in-game date, people and time", () => {
    const v = describeScan({ ...idle, last: finished({}) })!;
    expect(v.tone).toBe("ok");
    expect(v.short).toBe("Up to date");
    expect(v.text).toBe("Up to date with the game: G Infamous (Aveley)");
    expect(v.detail).toBe("In-game 21 Jun 2030 · 339,335 people");
    expect(v.canUpdate).toBe(true);
  });

  it("flags warnings without calling it a failure", () => {
    const said = "Season statistics could not be read this time, so Top Performers and the season columns are empty until the next scan.";
    const v = describeScan({ ...idle, last: finished({ warnings: [said] }) })!;
    expect(v.tone).toBe("info");
    expect(v.detail).toContain(said);
    expect(v.detail).not.toContain("app.log");
  });

  it("treats a game that is not running as information, and a failure as a problem", () => {
    const off = describeScan({ ...idle, last: finished({ kind: "game_not_running", message: "FM is not running." }) })!;
    expect(off).toMatchObject({ tone: "info", short: "FM is not running", text: "FM is not running.", detail: "Showing the last scan.", canUpdate: true });
    const bad = describeScan({ ...idle, last: finished({ kind: "failed", message: "boom" }) })!;
    expect(bad).toMatchObject({ tone: "problem", short: "Scan failed", text: "Boom", detail: "Nothing was changed." });
  });

  it("asks which manager is the user when the scan cannot tell whose save it is", () => {
    const managers = ["(Infamous5667)", "G Infamous"];
    const v = describeScan({ ...idle, last: finished({ kind: "choose_manager", message: "None has a club.", managers }) })!;
    expect(v).toMatchObject({ tone: "warn", short: "Which manager are you?", text: "None has a club.", managers, canUpdate: true });
    expect(v.technical).toBeUndefined();
    expect(v.warning).toBeUndefined();
    // no other outcome offers managers
    expect(describeScan({ ...idle, last: finished({ kind: "failed", message: "boom" }) })!.managers).toBeUndefined();
  });

  it("says nothing about a last scan on a first run, when nothing has been read yet", () => {
    for (const kind of ["game_not_running", "no_save_loaded"] as const) {
      const v = describeScan({ ...idle, last: finished({ kind, message: "x" }) }, { hasData: false })!;
      expect(v.detail).toBeUndefined();
      expect(v.canUpdate).toBe(true);
    }
  });

  it("warns, in a banner sentence, when the game was read with a layout made for another version", () => {
    const v = describeScan({ ...idle, last: finished({ game_version: "27.2.0.0", layout_id: "fm27-27.1", layout_exact: false }) })!;
    expect(v.tone).toBe("warn");
    expect(v.short).toBe("New game version");
    expect(v.warning).toBe(
      "This app hasn't been checked with FM 27.2 yet, so some figures may be wrong. An app update will fix this.",
    );
    expect(v.text).toBe(v.warning);
    expect(v.detail).toBe("In-game 21 Jun 2030 · 339,335 people · read with the layout for 27.1");
    expect(v.canUpdate).toBe(true);
  });

  it("says in plain words when the app cannot read the game's version, with the reason kept for Details", () => {
    const v = describeScan({
      ...idle,
      last: finished({ kind: "unreadable_version", message: "This version of the app can't read Football Manager 27.2 yet.", game_version: "27.2.0.0", detail: "class_names.club: not found" }),
    })!;
    expect(v).toMatchObject({ tone: "warn", short: "New game version", text: "This version of the app can't read Football Manager 27.2 yet.", canUpdate: true });
    expect(v.technical).toBe("class_names.club: not found");
    expect(v.detail).toBe("Nothing was changed.");
    // not the dismissable "checked with" banner: this one says the scan did not happen
    expect(v.warning).toBeUndefined();
    expect(describeScan({ ...idle, last: finished({ kind: "failed", message: "boom" }) })!.technical).toBeUndefined();
  });

  it("has no warning for an exact layout, or for a scan that did not finish", () => {
    expect(describeScan({ ...idle, last: finished({}) })!.warning).toBeUndefined();
    expect(describeScan({ ...idle, last: finished({ kind: "failed", layout_exact: null }) })!.warning).toBeUndefined();
  });

  it("shortens versions and reads the version a layout was made for", () => {
    expect(shortVersion("27.1.0.0")).toBe("27.1");
    expect(shortVersion("27.0.1.0")).toBe("27.0.1");
    expect(shortVersion("27.0")).toBe("27.0");
    expect(layoutVersion("fm27-27.0")).toBe("27.0");
    expect(layoutVersion("custom")).toBe("custom");
  });
});
