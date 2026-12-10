import { describe, expect, it } from "vitest";
import type { AppSummary, ScanStatus } from "../bindings";
import { describeStartup, greeting, welcomeGame } from "./startup";

const idle: ScanStatus = { running: false, stage: null, step: 0, steps: 4, last: null };
const summary = (people: number): AppSummary =>
  ({ db_path: "x", log_path: "y", db_size_mb: 1, summary: { people } }) as unknown as AppSummary;
const base = { settingsLoaded: true, summary: summary(10), summaryFailed: false, scan: idle };

describe("start screen", () => {
  it("is ready once the database and settings have arrived, without waiting on FM scan status", () => {
    expect(describeStartup({ ...base, summary: null }).ready).toBe(false);
    expect(describeStartup({ ...base, settingsLoaded: false }).ready).toBe(false);
    expect(describeStartup({ ...base, scan: null }).ready).toBe(true);
    expect(describeStartup(base).ready).toBe(true);
  });

  it("marks each step done as it arrives", () => {
    const v = describeStartup({ ...base, summary: null, scan: null });
    expect(v.steps.map((s) => s.done)).toEqual([false, true, false]);
  });

  it("steps aside when the database could not be opened, without marking it done", () => {
    const v = describeStartup({ ...base, summary: null, summaryFailed: true });
    expect(v.ready).toBe(true);
    expect(v.steps[0]).toEqual({ label: "Opening the database", done: false, failed: true });
  });

  it("is a first run when the database holds nobody", () => {
    expect(describeStartup({ ...base, summary: summary(0) }).empty).toBe(true);
    expect(describeStartup(base).empty).toBe(false);
    expect(describeStartup({ ...base, summary: null }).empty).toBe(false);
  });

  it("greets a returning user by manager, club and in-game date", () => {
    const s = (scan: object | null) => ({ summary: { people: 10, latest_scan: scan } }) as unknown as AppSummary;
    const g = greeting(s({ manager_name: "Jane Doe", my_club: "Aveley", game_date: "2030-06-21" }))!;
    expect(g.title).toBe("Welcome back, Jane Doe");
    expect(g.detail).toContain("Aveley");
    expect(greeting(s({ manager_name: " ", my_club: null, game_date: null }))).toEqual({ title: "Welcome back", detail: null });
    expect(greeting(s(null))).toBeNull();
    expect(greeting(null)).toBeNull();
  });

  it("says what the scan is doing", () => {
    expect(describeStartup({ ...base, scan: { ...idle, running: true, stage: "Reading players, staff and clubs", step: 2 } }).scanLine).toBe(
      "Reading players, staff and clubs",
    );
    expect(describeStartup({ ...base, scan: idle }).scanLine).toBeNull();
  });
});

describe("welcomeGame", () => {
  it("watches for the game and leads with Continue while it is not running", () => {
    expect(welcomeGame({ lastKind: "game_not_running", running: null, scanning: false })).toEqual({ watch: true, found: false, lead: "continue" });
    expect(welcomeGame({ lastKind: "game_not_running", running: false, scanning: false })).toEqual({ watch: true, found: false, lead: "continue" });
  });

  it("stops watching and leads with Update once the game has started", () => {
    expect(welcomeGame({ lastKind: "game_not_running", running: true, scanning: false })).toEqual({ watch: false, found: true, lead: "update" });
  });

  it("leads with Update, without watching, in every other state", () => {
    for (const lastKind of [undefined, "no_save_loaded", "done", "failed", "unreadable_version"] as const) {
      expect(welcomeGame({ lastKind, running: null, scanning: false })).toEqual({ watch: false, found: false, lead: "update" });
    }
    expect(welcomeGame({ lastKind: "game_not_running", running: false, scanning: true })).toEqual({ watch: false, found: false, lead: "update" });
  });
});
