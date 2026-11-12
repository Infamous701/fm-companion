import { describe, expect, it } from "vitest";
import { POSITION_SPOTS } from "./pitch";
import { FADE_BELOW, ratingSpots } from "./positionRatings";

const ratings = (o: Record<string, number>) => new Map(Object.entries(o));

describe("rating spots", () => {
  it("gives one spot for every position of the pitch, in pitch order", () => {
    const spots = ratingSpots(ratings({}), null);
    expect(spots.map((s) => s.position)).toEqual(Object.keys(POSITION_SPOTS));
    expect(spots[0]).toMatchObject({ position: "ST", x: 50, y: 10 });
  });

  it("colours each spot by its rating's band and marks the best position", () => {
    const spots = ratingSpots(ratings({ ST: 20, AML: 16, ML: 12, DM: 7, GK: 1 }), "ST");
    const by = (p: string) => spots.find((s) => s.position === p)!;
    expect([by("ST").band, by("AML").band, by("ML").band, by("DM").band, by("GK").band]).toEqual(["v5", "v4", "v3", "v2", "v1"]);
    expect(by("ST")).toMatchObject({ rating: 20, best: true, faded: false });
    expect(by("AML").best).toBe(false);
  });

  it("fades what is rated below the limit, and what has no rating", () => {
    const spots = ratingSpots(ratings({ ST: FADE_BELOW, AMC: FADE_BELOW - 1 }), null);
    const by = (p: string) => spots.find((s) => s.position === p)!;
    expect(by("ST").faded).toBe(false);
    expect(by("AMC").faded).toBe(true);
    expect(by("MC")).toMatchObject({ rating: null, band: null, faded: true });
  });

  it("ignores ratings for positions that are not on the pitch (the sweeper)", () => {
    const spots = ratingSpots(ratings({ SW: 1, ST: 15 }), null);
    expect(spots.some((s) => s.position === "SW")).toBe(false);
  });
});

describe("goalkeepers", () => {
  it("light up the keeper's spot like any other position, with the rest faded", () => {
    const spots = ratingSpots(ratings({ GK: 20, ST: 1, DC: 3 }), "GK");
    const lit = spots.filter((s) => !s.faded);
    expect(lit.map((s) => s.position)).toEqual(["GK"]);
    expect(lit[0]).toMatchObject({ band: "v5", best: true });
  });
});
