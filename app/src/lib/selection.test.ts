import { describe, expect, it } from "vitest";
import type { Shortlist } from "../bindings";
import { bulkMessage, collectUids, confirmLabel, confirmQuestion, MAX_BULK, pageState, targetLists, toggled, whoText, withAll, withoutAll } from "./selection";

const list = (id: number, name: string, is_default = false): Shortlist => ({ id, name, players: 0, staff: 0, gone: 0, created_at: "", is_default });
const LISTS = [list(3, "Shortlist", true), list(7, "January"), list(9, "Goalkeepers")];

describe("the selected set", () => {
  it("toggles one person in and out without changing the set it was given", () => {
    const a: ReadonlySet<number> = new Set([1, 2]);
    const b = toggled(a, 3);
    expect([...b].sort()).toEqual([1, 2, 3]);
    expect([...toggled(b, 2)].sort()).toEqual([1, 3]);
    expect([...a]).toEqual([1, 2]);
  });

  it("adds a whole page and says how much of a page is ticked", () => {
    const page = [10, 11, 12];
    expect(pageState(new Set(), page)).toBe("none");
    expect(pageState(new Set([11]), page)).toBe("some");
    expect(pageState(withAll(new Set([11, 99]), page), page)).toBe("all");
    expect(pageState(new Set([1]), [])).toBe("none");
  });
});

describe("bulk actions", () => {
  it("offers every list but the one being looked at", () => {
    expect(targetLists(LISTS, null).map((l) => l.id)).toEqual([3, 7, 9]);
    expect(targetLists(LISTS, 7).map((l) => l.id)).toEqual([3, 9]);
  });

  it("says what was done", () => {
    expect(bulkMessage("add", 3, 3, "January")).toBe("Added 3 people to January");
    expect(bulkMessage("add", 1, 1, "January")).toBe("Added 1 person to January");
    expect(bulkMessage("add", 2, 5, "January")).toBe("Added 2 to January (3 already there)");
    expect(bulkMessage("add", 0, 2, "January")).toBe("Already on January");
    expect(bulkMessage("move", 4, 4, "Goalkeepers")).toBe("Moved 4 people to Goalkeepers");
    expect(bulkMessage("move", 1, 3, "Goalkeepers")).toBe("Moved 1 to Goalkeepers (2 not on the list)");
    expect(bulkMessage("move", 0, 3, "Goalkeepers")).toBe("Nobody to move");
    expect(bulkMessage("remove", 2, 2, "January")).toBe("Removed 2 people from January");
    expect(bulkMessage("remove", 5, 3, null)).toBe("Removed 3 people from all lists");
  });
});

describe("select all", () => {
  it("clears a page from the selection without touching the rest", () => {
    expect([...withoutAll(new Set([1, 2, 3, 9]), [2, 3, 4])].sort()).toEqual([1, 9]);
  });

  it("collects everyone a table matches, a chunk at a time", async () => {
    const asked: [number, number][] = [];
    const everyone = Array.from({ length: 1234 }, (_, i) => i + 1);
    const page = async (offset: number, limit: number) => {
      asked.push([offset, limit]);
      return everyone.slice(offset, offset + limit);
    };
    const got = await collectUids(1234, page);
    expect(got).toEqual(everyone);
    expect(asked).toEqual([[0, 500], [500, 500], [1000, 500]]);
  });

  it("stops at the bulk limit, and when the list runs dry", async () => {
    const big = async (offset: number, limit: number) => Array.from({ length: limit }, (_, i) => offset + i);
    expect((await collectUids(9999, big)).length).toBe(MAX_BULK);
    const dry = async (offset: number) => (offset === 0 ? [1, 2, 3] : []);
    expect(await collectUids(50, dry)).toEqual([1, 2, 3]);
    expect(await collectUids(0, big)).toEqual([]);
  });
});

describe("asking first", () => {
  it("names up to three people, else counts them", () => {
    expect(whoText(1, ["Lionel Messi"])).toBe("Lionel Messi");
    expect(whoText(3, ["A", "B", "C"])).toBe("A, B, C");
    expect(whoText(4, ["A", "B", "C", "D"])).toBe("4 people");
    expect(whoText(2, ["A", undefined])).toBe("2 people");
    expect(whoText(1, [undefined])).toBe("1 person");
    expect(whoText(5, [])).toBe("5 people");
  });

  it("asks what is about to happen", () => {
    expect(confirmQuestion("add", "3 people", "Next", null)).toBe("Add 3 people to Next?");
    expect(confirmQuestion("add", "A, B", "new list Wonderkids", null)).toBe("Add A, B to new list Wonderkids?");
    expect(confirmQuestion("move", "2 people", "Next", "Shortlist")).toBe("Move 2 people from Shortlist to Next?");
    expect(confirmQuestion("move", "2 people", "Next", null)).toBe("Move 2 people to Next?");
    expect(confirmQuestion("remove", "Lionel Messi", null, "Next")).toBe("Remove Lionel Messi from Next?");
    expect(confirmQuestion("remove", "3 people", null, null)).toBe("Remove 3 people from all lists?");
  });

  it("labels the button that goes ahead", () => {
    expect([confirmLabel("add"), confirmLabel("move"), confirmLabel("remove")]).toEqual(["Add", "Move", "Remove"]);
  });
});
