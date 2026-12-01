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
    const v = describeScan({ ...idle, last: finished({ warnings: ["x"] }) })!;
    expect(v.tone).toBe("info");
    expect(v.detail).toContain("1 warning(s)");
  });

  it("treats a game that is not running as information, and a failure as a problem", () => {
    const off = describeScan({ ...idle, last: finished({ kind: "game_not_running", message: "FM is not running." }) })!;
    expect(off).toMatchObject({ tone: "info", short: "FM is not running", text: "FM is not running.", canUpdate: true });
    const bad = describeScan({ ...idle, last: finished({ kind: "failed", message: "boom" }) })!;
    expect(bad).toMatchObject({ tone: "problem", short: "Scan failed", text: "boom" });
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
