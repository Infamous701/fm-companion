import { describe, expect, it } from "vitest";
import { clickSquadSort, DEFAULT_SORT, positionRank, sortSquad } from "./squadSort";

type Row = { name: string; ca: number; age: number | null; pos: string | null };
const rows: Row[] = [
  { name: "Saka", ca: 180, age: 24, pos: "AMR" },
  { name: "Rice", ca: 182, age: 27, pos: "DM" },
  { name: "Raya", ca: 170, age: 30, pos: "GK" },
  { name: "anon", ca: 170, age: null, pos: null },
];
const value = (r: Row, key: string) => (key === "pos" ? (r.pos ? positionRank(r.pos) : null) : (r as unknown as Record<string, string | number | null>)[key]);
const names = (s: { key: string; desc: boolean }) => sortSquad(rows, s, value).map((r) => r.name);

describe("clickSquadSort", () => {
  it("flips the sorted column", () => {
    expect(clickSquadSort(DEFAULT_SORT, "ca")).toEqual({ key: "ca", desc: false });
  });
  it("starts abilities high to low and the rest low to high", () => {
    expect(clickSquadSort(DEFAULT_SORT, "pa")).toEqual({ key: "pa", desc: true });
    expect(clickSquadSort(DEFAULT_SORT, "age")).toEqual({ key: "age", desc: false });
    expect(clickSquadSort(DEFAULT_SORT, "name")).toEqual({ key: "name", desc: false });
  });
});

describe("sortSquad", () => {
  it("sorts best first by default, ties by name", () => {
    expect(names(DEFAULT_SORT)).toEqual(["Rice", "Saka", "anon", "Raya"]);
  });
  it("sorts names without regard to case", () => {
    expect(names({ key: "name", desc: false })).toEqual(["anon", "Raya", "Rice", "Saka"]);
  });
  it("puts empty values last in both directions", () => {
    expect(names({ key: "age", desc: false })).toEqual(["Saka", "Rice", "Raya", "anon"]);
    expect(names({ key: "age", desc: true })).toEqual(["Raya", "Rice", "Saka", "anon"]);
  });
  it("sorts positions in pitch order", () => {
    expect(names({ key: "pos", desc: false })).toEqual(["Raya", "Rice", "Saka", "anon"]);
  });
  it("does not change the input", () => {
    const copy = [...rows];
    names({ key: "name", desc: true });
    expect(rows).toEqual(copy);
  });
});
