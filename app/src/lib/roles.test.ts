import { describe, expect, it } from "vitest";
import type { PlayerRoles, RoleRating } from "../bindings";
import {
  TOP_ROLES,
  barPercent,
  basisShort,
  formatScore,
  marksFor,
  pickedRole,
  rolesFor,
  scoreBand,
  scoreChange,
  scoreNow,
  topRoles,
} from "./roles";

const role = (name: string, score: number, extra: Partial<RoleRating> = {}): RoleRating => ({
  name,
  score,
  key: [],
  preferable: [],
  unnecessary: [],
  ...extra,
});

// Messi in the Liverpool save, rounded.
const roles: PlayerRoles = {
  positions: [
    { position: "AMR", rating: 20, roles: [role("Inside Forward", 16.44), role("Playmaking Winger", 16.43), role("Winger", 15.1)] },
    { position: "AMC", rating: 19, roles: [role("Free Role", 17.7), role("Attacking Midfielder", 17.4), role("Advanced Playmaker", 17.08)] },
    { position: "ST", rating: 19, roles: [role("False Nine", 17.05), role("Deep-Lying Forward", 16.44)] },
    { position: "MR", rating: 12, roles: [role("Playmaking Winger", 16.32)] },
  ],
  best: { name: "Free Role", position: "AMC", score: 17.7 },
};

describe("rolesFor", () => {
  const atPaRoles = { ...roles }; // a different object, so toBe tells the two apart
  it("ranks today's roles, or the projected ones when the At PA view is on and exists", () => {
    expect(rolesFor({ roles, at_pa: null }, false)).toBe(roles);
    expect(rolesFor({ roles, at_pa: null }, true)).toBe(roles);
    const at_pa = { target: 200, position: "AMC", based_on: null, attributes: [], roles: atPaRoles };
    expect(rolesFor({ roles, at_pa }, false)).toBe(roles);
    expect(rolesFor({ roles, at_pa }, true)).toBe(atPaRoles);
    expect(rolesFor({ roles: null, at_pa: null }, true)).toBeNull();
  });
});

describe("topRoles", () => {
  it("ranks role and position pairs over all positions, best first, five of them", () => {
    const top = topRoles(roles);
    expect(top.length).toBe(TOP_ROLES);
    expect(top.map((t) => `${t.role.name} ${t.position}`)).toEqual([
      "Free Role AMC",
      "Attacking Midfielder AMC",
      "Advanced Playmaker AMC",
      "False Nine ST",
      "Inside Forward AMR",
    ]);
    expect(top[3].rating).toBe(19);
  });
  it("can list the same role at two positions, each with its own id", () => {
    const top = topRoles(roles, 9);
    const pw = top.filter((t) => t.role.name === "Playmaking Winger");
    expect(pw.map((t) => t.position)).toEqual(["AMR", "MR"]);
    expect(new Set(top.map((t) => t.id)).size).toBe(top.length);
  });
  it("keeps the given order on equal scores, and is empty without roles", () => {
    const tie: PlayerRoles = { ...roles, positions: [
      { position: "AMC", rating: 19, roles: [role("A", 15)] },
      { position: "ST", rating: 19, roles: [role("B", 15)] },
    ] };
    expect(topRoles(tie).map((t) => t.role.name)).toEqual(["A", "B"]);
    expect(topRoles(null)).toEqual([]);
  });
});

describe("picking", () => {
  const top = topRoles(roles);
  it("defaults to the top role, clears on null, and falls back to top if a picked id is not shown", () => {
    expect(pickedRole(top, undefined)?.id).toBe("AMC|Free Role");
    expect(pickedRole(top, "AMC|Attacking Midfielder")?.role.score).toBe(17.4);
    expect(pickedRole(top, "MR|Playmaking Winger")?.id).toBe("AMC|Free Role");
    expect(pickedRole(top, null)).toBeUndefined();
    expect(pickedRole([], undefined)).toBeUndefined();
  });
});

describe("scores", () => {
  it("bands like attributes", () => {
    expect(scoreBand(17.6)).toBe("v5");
    expect(scoreBand(14.4)).toBe("v3");
    expect(scoreBand(9.6)).toBe("v2");
    expect(scoreBand(10.6)).toBe("v3");
  });
  it("draws bars on the 1-20 scale", () => {
    expect(barPercent(1)).toBe(0);
    expect(barPercent(20)).toBe(100);
    expect(barPercent(25)).toBe(100);
    expect(barPercent(10.5)).toBeCloseTo(50);
  });
  it("formats up to two decimals without trailing zeros and shows changes with a real minus sign", () => {
    expect(formatScore(20)).toBe("20");
    expect(formatScore(18)).toBe("18");
    expect(formatScore(18.75)).toBe("18.75");
    expect(formatScore(17.704)).toBe("17.7");
    expect(scoreChange(15.26, 18.57)).toBe("+3.31");
    expect(scoreChange(17.0, 16.6)).toBe("−0.4");
    expect(scoreChange(16.0, 18.0)).toBe("+2");
    expect(scoreChange(17.0, 17.002)).toBe("");
    expect(scoreChange(undefined, 17)).toBe("");
  });
  it("finds today's score for the change", () => {
    expect(scoreNow(roles, "AMR", "Winger")).toBe(15.1);
    expect(scoreNow(roles, "ST", "Winger")).toBeUndefined();
    expect(scoreNow(null, "AMR", "Winger")).toBeUndefined();
  });
});

describe("marksFor", () => {
  it("maps key, preferable and unnecessary attributes", () => {
    const m = marksFor(role("x", 1, { key: ["finishing"], preferable: ["pace", "passing"], unnecessary: ["marking"] }));
    expect(m.get("finishing")).toBe("key");
    expect(m.get("pace")).toBe("preferable");
    expect(m.get("marking")).toBe("unnecessary");
    expect(m.get("vision")).toBeUndefined();
  });
  it("lets key win if a file ever lists an attribute twice, and is empty without a role", () => {
    expect(marksFor(role("x", 1, { key: ["pace"], preferable: ["pace"] })).get("pace")).toBe("key");
    expect(marksFor(undefined).size).toBe(0);
  });
});

describe("basisShort", () => {
  it("gives the position and the role that chose it, or just the position", () => {
    expect(basisShort({ position: "AMC", based_on: { name: "Free Role", position: "AMC", score: 17.7 } })).toBe("AMC (Free Role)");
    expect(basisShort({ position: "DC", based_on: null })).toBe("DC");
  });
});
