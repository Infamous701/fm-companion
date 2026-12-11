import { describe, expect, it } from "vitest";
import type { ScanInfo } from "../bindings";
import { cardRows, chipText, chipTitle, gameDay } from "./clubChip";

const scan = (over: Partial<ScanInfo> = {}): ScanInfo => ({
  scan_id: 3,
  save_id: 1,
  manager_name: "Jane Doe",
  save_name: "Jane - Liverpool",
  cloud: false,
  game: "FM27",
  game_version: "27.2",
  layout_id: "fm27-27.2",
  layout_verified: true,
  game_date: "2026-07-20",
  scanned_at: "2026-12-11 10:42:00",
  duration_ms: 38_000,
  my_club: "Liverpool",
  my_club_uid: 676,
  my_club_league: "Premier League",
  warnings: [],
  ...over,
});

describe("club chip", () => {
  it("writes the in-game date as FM does", () => {
    expect(gameDay("2026-07-20")).toBe("Mon 20 Jul 2026");
    expect(gameDay("2036-07-20")).toBe("Sun 20 Jul 2036");
    expect(gameDay(null)).toBeNull();
    expect(gameDay("2026-02-30")).toBeNull();
  });

  it("names the club and the date", () => {
    expect(chipText(scan())).toEqual({ title: "Liverpool", detail: "Mon 20 Jul 2026", hasClub: true });
    expect(chipText(null)).toBeNull();
    expect(chipTitle(chipText(scan())!)).toBe("Liverpool · Mon 20 Jul 2026. Click for the save, the game and the last scan.");
  });

  it("names the manager between jobs", () => {
    expect(chipText(scan({ my_club: null, my_club_uid: null }))).toEqual({ title: "Jane Doe", detail: "No club · Mon 20 Jul 2026", hasClub: false });
    expect(chipText(scan({ my_club: null, manager_name: " ", game_date: null }))).toEqual({ title: "No club", detail: null, hasClub: false });
  });

  it("lists the save, the game and the last scan on the card", () => {
    expect(cardRows(scan()).map((r) => [r.label, r.value, r.note ?? null])).toEqual([
      ["Manager", "Jane Doe", null],
      ["Save", "Jane - Liverpool", "Local"],
      ["In-game date", "Mon 20 Jul 2026", null],
      ["Game", "FM27 27.2", "checked"],
      ["Last scan", "11 Dec 2026, 10:42 UTC", "took 38 s"],
    ]);
    const rows = cardRows(scan({ layout_verified: false, warnings: ["a", "b"], save_name: null }));
    expect(rows.find((r) => r.label === "Game")?.tone).toBe("warn");
    expect(rows.find((r) => r.label === "Save")).toBeUndefined();
    expect(rows.at(-1)).toMatchObject({ label: "Not read", value: "2 things", tone: "warn" });
  });
});
