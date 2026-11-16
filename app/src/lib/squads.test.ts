import { describe, expect, it } from "vitest";
import type { TeamView } from "../bindings";
import { countByTeam, initialTeam, membersOf } from "./squads";

const team = (team_id: number, team_type: number): TeamView => ({ team_id, team_type, reputation: null, division: null, players: 0 });
const teams = [team(1, 0), team(2, 10), team(3, 12)];
const p = (uid: number) => ({ uid });
const people = [p(10), p(11), p(12), p(13), p(14)]; // best first
const squads = [
  { uid: 10, team_id: 1 },
  { uid: 11, team_id: 3 },
  { uid: 12, team_id: 1 },
  { uid: 13, team_id: 99 }, // a team that is not the club's
]; // 14 has no team

describe("initialTeam", () => {
  it("opens on the first team", () => {
    expect(initialTeam([team(2, 10), team(1, 0)])).toBe(1);
  });
  it("falls back to the first listed team, then to no team", () => {
    expect(initialTeam([team(2, 10), team(3, 12)])).toBe(2);
    expect(initialTeam([])).toBeNull();
  });
});

describe("membersOf", () => {
  it("keeps only the team's people, in their order", () => {
    expect(membersOf(people, squads, teams, 1).map((x) => x.uid)).toEqual([10, 12]);
    expect(membersOf(people, squads, teams, 3).map((x) => x.uid)).toEqual([11]);
    expect(membersOf(people, squads, teams, 2)).toEqual([]);
  });
  it("puts people without a known team under null", () => {
    expect(membersOf(people, squads, teams, null).map((x) => x.uid)).toEqual([13, 14]);
  });
});

describe("countByTeam", () => {
  it("counts each team, and people without one under null", () => {
    expect([...countByTeam(people, squads, teams)]).toEqual([
      [1, 2],
      [3, 1],
      [null, 2],
    ]);
  });
});
