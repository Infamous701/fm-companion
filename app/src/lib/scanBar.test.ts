import { describe, expect, it } from "vitest";
import type { ScanFinished, ScanStatus } from "../bindings";
import { describeScan } from "./scanBar";

const idle: ScanStatus = { running: false, stage: null, step: 0, steps: 4, last: null };
const finished = (over: Partial<ScanFinished>): ScanFinished => ({
  kind: "done",
  message: "m",
  game_date: "2030-06-21",
  people: 339335,
  seconds: 48.2,
  save: "G Infamous (Aveley)",
  warnings: [],
  ...over,
});

describe("scan bar", () => {
  it("says nothing before the first scan ends", () => {
    expect(describeScan(null)).toBeNull();
    expect(describeScan(idle)).toBeNull();
  });

  it("shows the phase and a progress fraction while scanning, and disables Update", () => {
    const v = describeScan({ ...idle, running: true, stage: "Reading players, staff and clubs", step: 3 })!;
    expect(v.tone).toBe("busy");
    expect(v.text).toBe("Reading players, staff and clubs…");
    expect(v.short).toBe("Reading players, staff and clubs");
    expect(v.detail).toContain("Step 3 of 4");
    expect(v.progress).toBe(0.5);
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
});
