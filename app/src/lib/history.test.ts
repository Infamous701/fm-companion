import { describe, expect, it } from "vitest";
import type { PersonHit } from "../bindings";
import { addPlayer, addSearch, emptyHistory, HISTORY_LIMIT, historyKey, isEmpty, isHistory } from "./history";

const hit = (uid: number): PersonHit =>
  ({ uid, name: `P${uid}`, kind: "player", age: 20, is_female: false, club: "FC", ca: 100, verification: null }) as PersonHit;

describe("recent players", () => {
  it("puts the newest first and does not repeat a player", () => {
    let h = emptyHistory();
    h = addPlayer(h, hit(1));
    h = addPlayer(h, hit(2));
    h = addPlayer(h, hit(1));
    expect(h.players.map((p) => p.uid)).toEqual([1, 2]);
  });
  it("keeps only the latest few", () => {
    let h = emptyHistory();
    for (let i = 0; i < HISTORY_LIMIT + 3; i++) h = addPlayer(h, hit(i));
    expect(h.players).toHaveLength(HISTORY_LIMIT);
    expect(h.players[0].uid).toBe(HISTORY_LIMIT + 2);
  });
});

describe("recent searches", () => {
  it("puts the newest first and ignores case and spacing when repeating", () => {
    let h = emptyHistory();
    h = addSearch(h, "messi");
    h = addSearch(h, "pa 150-   age -21");
    h = addSearch(h, "  MESSI ");
    expect(h.searches).toEqual(["MESSI", "pa 150- age -21"]);
  });
  it("does not keep blank text", () => {
    expect(addSearch(emptyHistory(), "   ")).toEqual(emptyHistory());
  });
  it("keeps only the latest few", () => {
    let h = emptyHistory();
    for (let i = 0; i < HISTORY_LIMIT + 2; i++) h = addSearch(h, `s${i}`);
    expect(h.searches).toHaveLength(HISTORY_LIMIT);
  });
});

describe("history storage", () => {
  it("is per save", () => {
    expect(historyKey(3)).not.toBe(historyKey(4));
    expect(historyKey(null)).toBe("search.history.none");
  });
  it("recognises its own shape only", () => {
    expect(isHistory(addPlayer(emptyHistory(), hit(1)))).toBe(true);
    expect(isHistory({ players: [], searches: [1] })).toBe(false);
    expect(isHistory(null)).toBe(false);
    expect(isEmpty(emptyHistory())).toBe(true);
  });
});
