import { describe, expect, it } from "vitest";
import { translateScanMessage, translateScanStage, translateWarning } from "./warnings";

describe("warnings", () => {
  it("translates all known exact and parameterized scan warnings in English", () => {
    const samples = [
      "The in-game date could not be read, so ages, contract lengths and season figures may be a little off.",
      "The save's name could not be read, so this scan was matched to your career by your manager's name.",
      'No manager called "Jo" is in this save, so it was read as Ann\'s, the only human manager with a club.',
      'The career of Ann is now known by its save name, "My career"; its shortlists, notes and history stay with it. If this is a different career, they can be moved back later.',
      "Season statistics could not be read this time, so Top Performers and the season columns are empty until the next scan.",
      "Your tactic could not be saved, so the Squad screen may show an older one.",
    ];
    for (const s of samples) {
      expect(translateWarning(s)).toBe(s);
    }
  });

  it("leaves unknown warnings unchanged", () => {
    expect(translateWarning("Some future warning.")).toBe("Some future warning.");
  });

  it("translates scan stages and finish messages", () => {
    expect(translateScanStage(1, null)).toBe("Connecting to Football Manager");
    expect(translateScanStage(3, null)).toBe("Reading players, staff and clubs");
    expect(translateScanMessage({ kind: "game_not_running", message: "Football Manager is not running." })).toBe(
      "Football Manager is not running.",
    );
    expect(
      translateScanMessage({
        kind: "done",
        message: "Read 69847 people and 4200 clubs from the game.",
      }),
    ).toBe("Read 69847 people and 4200 clubs from the game.");
  });

  it("keeps only the reason of a failed scan, capitalised, since the banner already says it failed and changed nothing", () => {
    expect(
      translateScanMessage({
        kind: "failed",
        message: "The scan failed and nothing was changed: more than one process named 'fm.exe' is running (pids [1, 2])",
      }),
    ).toBe("More than one process named 'fm.exe' is running (pids [1, 2])");
    expect(translateScanMessage({ kind: "failed", message: "boom" })).toBe("Boom");
  });
});
