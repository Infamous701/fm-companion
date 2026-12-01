import { describe, expect, it } from "vitest";
import { addOpened, addSearch, emptyHistory, HISTORY_LIMIT, historyKey, isEmpty, isHistory, personMeta, readHistory, searchTargetOf, type Recent } from "./history";

const player = (uid: number): Recent => ({ kind: "player", uid, name: `P${uid}`, meta: "20 · FC", ca: 100 });

describe("recently opened", () => {
  it("puts the newest first and does not repeat one", () => {
    let h = emptyHistory();
    h = addOpened(h, player(1));
    h = addOpened(h, player(2));
    h = addOpened(h, player(1));
    expect(h.opened.map((p) => p.uid)).toEqual([1, 2]);
  });
  it("mixes players, staff and clubs, and tells apart the same id of another kind", () => {
    let h = emptyHistory();
    h = addOpened(h, player(7));
    h = addOpened(h, { kind: "club", uid: 7, name: "Arsenal", meta: "England", ca: null });
    h = addOpened(h, { kind: "staff", uid: 9, name: "Pep", meta: "Manager · City", ca: 160 });
    expect(h.opened.map((r) => `${r.kind}:${r.uid}`)).toEqual(["staff:9", "club:7", "player:7"]);
  });
  it("keeps only the latest few", () => {
    let h = emptyHistory();
    for (let i = 0; i < HISTORY_LIMIT + 3; i++) h = addOpened(h, player(i));
    expect(h.opened).toHaveLength(HISTORY_LIMIT);
    expect(h.opened[0].uid).toBe(HISTORY_LIMIT + 2);
  });
  it("writes the grey text from the parts that are known", () => {
    expect(personMeta(24, "Arsenal")).toBe("24 · Arsenal");
    expect(personMeta(null, "Arsenal")).toBe("Arsenal");
    expect(personMeta("Head Coach", null)).toBe("Head Coach");
    expect(personMeta(null, null)).toBe("");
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
  it("remembers the target screen for non-player recent searches and prunes evicted entries", () => {
    let h = emptyHistory();
    h = addSearch(h, "job scout", "staff");
    h = addSearch(h, "reputation 7000-", "club");
    h = addSearch(h, "pa 160-");
    expect(searchTargetOf(h, "job scout")).toBe("staff");
    expect(searchTargetOf(h, "reputation 7000-")).toBe("club");
    expect(searchTargetOf(h, "pa 160-")).toBe("player");
    expect(isHistory(h)).toBe(true);
    for (let i = 0; i < HISTORY_LIMIT; i++) h = addSearch(h, `p${i}`);
    expect(h.searchTargets).toBeUndefined();
    expect(searchTargetOf(h, "job scout")).toBe("player");
  });
});

describe("history storage", () => {
  it("is per save", () => {
    expect(historyKey(3)).not.toBe(historyKey(4));
    expect(historyKey(null)).toBe("search.history.none");
  });
  it("recognises its own shape only", () => {
    expect(isHistory(addOpened(emptyHistory(), player(1)))).toBe(true);
    expect(isHistory({ opened: [], searches: [1] })).toBe(false);
    expect(isHistory({ opened: [{ kind: "team", uid: 1, name: "x", meta: "", ca: null }], searches: [] })).toBe(false);
    expect(isHistory(null)).toBe(false);
    expect(isEmpty(emptyHistory())).toBe(true);
  });
  it("reads the earlier players-only shape as recent players", () => {
    const old = { players: [{ uid: 5, name: "Saka", age: 24, club: "Arsenal", ca: 160, is_female: false }, { bad: 1 }], searches: ["saka"] };
    expect(readHistory(old)).toEqual({ opened: [{ kind: "player", uid: 5, name: "Saka", meta: "24 · Arsenal", ca: 160 }], searches: ["saka"] });
    expect(readHistory("junk")).toEqual(emptyHistory());
    expect(readHistory({ players: [], searches: [2] })).toEqual(emptyHistory());
  });
});

describe("nations in the recent list", () => {
  it("keeps a nation opened from the search box, and reads it back", () => {
    const h = addOpened(emptyHistory(), { kind: "nation", uid: 765, name: "England", meta: "National teams", ca: null });
    expect(isHistory(h)).toBe(true);
    expect(readHistory(JSON.parse(JSON.stringify(h))).opened).toEqual([{ kind: "nation", uid: 765, name: "England", meta: "National teams", ca: null }]);
  });
});
