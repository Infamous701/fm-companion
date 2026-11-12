import { describe, expect, it } from "vitest";
import { HIGH_POSITION, highPositions, POSITION_KEYS, positionsTitle } from "./positions";

describe("high positions", () => {
  it("are every position rated 18 or more", () => {
    expect(HIGH_POSITION).toBe(18);
    const extra = { "pos.ST": 20, "pos.AMC": 18, "pos.AML": 17, "pos.MC": 12, "pos.GK": 1 };
    expect(highPositions(extra).map((p) => p.position)).toEqual(["ST", "AMC"]);
  });
  it("put the highest rating first, then pitch order (defence before midfield before attack)", () => {
    const extra = { "pos.ST": 19, "pos.DC": 19, "pos.DM": 20, "pos.MC": 19 };
    expect(highPositions(extra).map((p) => p.position)).toEqual(["DM", "DC", "MC", "ST"]);
  });
  it("are empty when nothing is 18 or more, or the ratings are missing", () => {
    expect(highPositions({ "pos.ST": 15 })).toEqual([]);
    expect(highPositions({})).toEqual([]);
    expect(highPositions({ "pos.ST": "20" as unknown as number })).toEqual([]);
  });
  it("leave out the sweeper, which the game rates 1 for everyone", () => {
    expect(POSITION_KEYS).not.toContain("pos.SW");
    expect(POSITION_KEYS).toHaveLength(14);
  });
  it("can use another lowest rating", () => {
    expect(highPositions({ "pos.ST": 15, "pos.AMC": 14 }, 15).map((p) => p.position)).toEqual(["ST"]);
  });
});

describe("the tooltip", () => {
  it("lists each position with its rating", () => {
    expect(positionsTitle([{ position: "DC", rating: 20 }, { position: "DM", rating: 18 }])).toBe("DC 20 · DM 18");
  });
});
