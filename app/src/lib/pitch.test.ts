import { describe, expect, it } from "vitest";
import { LINES, PITCH_MARKS as M, POSITION_SPOTS, POSITIONS_BOTTOM_UP, POSITIONS_TOP_DOWN } from "./pitch";

describe("pitch", () => {
  it("places the fourteen positions players really have (no sweeper)", () => {
    expect([...POSITIONS_TOP_DOWN].sort()).toEqual(
      ["AMC", "AML", "AMR", "DC", "DL", "DM", "DR", "GK", "MC", "ML", "MR", "ST", "WBL", "WBR"],
    );
  });

  it("puts the defensive midfielder ahead of the wing-backs, not level with them", () => {
    const s = POSITION_SPOTS;
    expect(s.DM.y).toBeLessThan(s.WBL.y);
    expect(s.WBL.y).toBe(s.WBR.y);
    expect(s.WBL.y).toBeLessThan(s.DL.y);
    // close, but visibly a different row: DM is far from the wing-backs sideways, so only the height shows it
    expect(s.WBL.y - s.DM.y).toBeGreaterThanOrEqual(6);
    expect(s.WBL.y - s.DM.y).toBeLessThanOrEqual(8);
  });

  it("keeps every spot on the pitch, and no two on top of each other", () => {
    const spots = Object.entries(POSITION_SPOTS);
    for (const [, s] of spots) {
      expect(s.x).toBeGreaterThanOrEqual(5);
      expect(s.x).toBeLessThanOrEqual(95);
      expect(s.y).toBeGreaterThanOrEqual(6);
      expect(s.y).toBeLessThanOrEqual(94);
    }
    // On a pitch 260 px wide and 286 tall a shirt is 44 px wide and 34 tall: in these units 17 wide and 12
    // tall. Two in the same column need a gap of 12 or more, and two side by side need 17 or more.
    for (const [a, p] of spots) {
      for (const [b, q] of spots) {
        if (a >= b) continue;
        const dx = Math.abs(p.x - q.x);
        const dy = Math.abs(p.y - q.y);
        expect(dx >= 17 || dy >= 11.9, `${a} and ${b} overlap`).toBe(true);
      }
    }
  });

  it("sits on the markings the way a real pitch is read", () => {
    const s = POSITION_SPOTS;
    // the goalkeeper is inside our penalty area; the back line stands just in front of its edge
    expect(s.GK.y).toBeGreaterThan(M.ownBoxTop);
    for (const p of ["DL", "DC", "DR"]) {
      expect(s[p].y, p).toBeLessThan(M.ownBoxTop);
      expect(M.ownBoxTop - s[p].y, p).toBeLessThanOrEqual(5);
    }
    // central and wide midfielders are in the middle of the pitch, in the band of the centre circle
    for (const p of ["ML", "MC", "MR"]) {
      expect(s[p].y, p).toBeGreaterThanOrEqual(M.circleTop);
      expect(s[p].y, p).toBeLessThanOrEqual(M.circleBottom);
    }
    // the holding midfielder and the wing-backs are on our side of the halfway line
    for (const p of ["DM", "WBL", "WBR"]) expect(s[p].y, p).toBeGreaterThan(M.halfway);
    // attacking midfielders are in the attacking third; the striker is inside their penalty area
    for (const p of ["AML", "AMC", "AMR"]) expect(s[p].y, p).toBeLessThanOrEqual(M.attackingThird);
    expect(s.ST.y).toBeLessThanOrEqual(M.theirBoxBottom);
    // left and right mirror each other
    for (const [l, r] of [["AML", "AMR"], ["ML", "MR"], ["WBL", "WBR"], ["DL", "DR"]]) {
      expect(s[l].y).toBe(s[r].y);
      expect(Math.abs(100 - s[l].x - s[r].x)).toBeLessThanOrEqual(1);
    }
  });

  it("reads left to right as left, centre, right, and attack above defence", () => {
    const s = POSITION_SPOTS;
    expect(s.AML.x).toBeLessThan(s.AMC.x);
    expect(s.AMC.x).toBeLessThan(s.AMR.x);
    expect(s.DL.x).toBeLessThan(s.DR.x);
    expect(s.ST.y).toBeLessThan(s.MC.y);
    expect(s.MC.y).toBeLessThan(s.DC.y);
    expect(s.DC.y).toBeLessThan(s.GK.y);
  });

  it("splits every outfield position into exactly one line; the goalkeeper has none", () => {
    expect(LINES.map((l) => l.name)).toEqual(["Attack", "Midfield", "Defence"]);
    const all = LINES.flatMap((l) => l.positions);
    expect(all.sort()).toEqual([...POSITIONS_TOP_DOWN].filter((p) => p !== "GK").sort());
  });
});

describe("positions from our goal up the pitch", () => {
  it("run goalkeeper, defence, midfield, then attack with the striker last", () => {
    expect(POSITIONS_BOTTOM_UP).toEqual(["GK", "DL", "DC", "DR", "WBL", "WBR", "DM", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST"]);
  });
  it("have every position once", () => {
    expect(POSITIONS_BOTTOM_UP).toHaveLength(Object.keys(POSITION_SPOTS).length);
    expect(new Set(POSITIONS_BOTTOM_UP).size).toBe(POSITIONS_BOTTOM_UP.length);
  });
});
