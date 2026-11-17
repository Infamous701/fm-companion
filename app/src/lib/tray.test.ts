import { describe, expect, it } from "vitest";
import { MAX_COMPARE } from "./compare";
import { toggledInTray, trayBlock, trayTitle, type TrayItem } from "./tray";

const p = (uid: number): TrayItem => ({ uid, kind: "player", name: `P${uid}` });
const s = (uid: number): TrayItem => ({ uid, kind: "staff", name: `S${uid}` });

describe("the compare tray", () => {
  it("takes someone in, and out again", () => {
    const one = toggledInTray([], p(1));
    expect(one.map((i) => i.uid)).toEqual([1]);
    expect(toggledInTray(one, p(2)).map((i) => i.uid)).toEqual([1, 2]);
    expect(toggledInTray(toggledInTray(one, p(2)), p(1)).map((i) => i.uid)).toEqual([2]);
  });

  it("holds five, and then lets nobody else in", () => {
    const full = Array.from({ length: MAX_COMPARE }, (_, i) => p(i + 1));
    expect(trayBlock(full, p(99))).toBe("full");
    expect(toggledInTray(full, p(99))).toEqual(full);
    expect(trayBlock(full, p(1))).toBe(null); // someone in it can always be taken out
  });

  it("does not mix players and staff", () => {
    expect(trayBlock([p(1)], s(2))).toBe("other-kind");
    expect(toggledInTray([p(1)], s(2))).toEqual([p(1)]);
    expect(trayBlock([], s(2))).toBe(null);
  });

  it("says why a button does nothing", () => {
    expect(trayTitle([], p(1), "Kane")).toBe("Add Kane to the compare tray");
    expect(trayTitle([p(1)], p(1), "Kane")).toBe("Take Kane out of the compare tray");
    expect(trayTitle([p(1)], s(2), "Boss")).toMatch(/players and staff are compared separately/);
    expect(trayTitle(Array.from({ length: MAX_COMPARE }, (_, i) => p(i + 1)), p(99), "X")).toMatch(/holds 5 people/);
  });
});
