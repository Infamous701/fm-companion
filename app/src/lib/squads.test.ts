import { describe, expect, it } from "vitest";
import type { TeamView } from "../bindings";
import { countByTeam, initialTeam, loanedInTag, loanTag, loanTitle, membersOf, squadLoanTag } from "./squads";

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

describe("loanTag", () => {
  const loan = { uid: 7, from_club_uid: 100, from_club: "Liverpool", at_club_uid: 200, at_club: "Luton Town", until: "2027-06-30" };
  it("says where the club's own player is and when he is back", () => {
    expect(loanTag(loan)).toBe("At Luton Town · back Jun 2027");
    expect(loanTag({ ...loan, until: null })).toBe("At Luton Town");
    expect(loanTag({ ...loan, at_club: null, until: null })).toBe("On loan");
    expect(loanTag(undefined)).toBeNull();
  });
});

describe("loanTitle", () => {
  it("gives the full day the loan ends", () => {
    const loan = { uid: 7, from_club_uid: 100, from_club: "Liverpool", at_club_uid: 200, at_club: "Luton Town", until: "2027-06-30" };
    expect(loanTitle(loan)).toBe("Loan until 30 Jun 2027");
    expect(loanTitle({ ...loan, until: null })).toBe("Loan end date unknown");
    expect(loanTitle(undefined)).toBeUndefined();
  });
});

describe("loanedInTag", () => {
  const loan = { uid: 7, from_club_uid: 100, from_club: "F.C. Barcelona", at_club_uid: 200, at_club: "Liverpool", until: "2027-06-30" };
  it("names the club a player loaned in belongs to, without the date", () => {
    expect(loanedInTag(loan, 200)).toBe("On loan from F.C. Barcelona");
    expect(loanedInTag({ ...loan, from_club: null }, 200)).toBe("On loan");
  });
  it("is nothing for the lending club or a player with no loan", () => {
    expect(loanedInTag(loan, 100)).toBeNull();
    expect(loanedInTag(undefined, 200)).toBeNull();
  });
});

describe("squadLoanTag", () => {
  const loan = { uid: 7, from_club_uid: 100, from_club: "Liverpool", at_club_uid: 200, at_club: "Luton Town", until: "2027-06-30" };
  it("dates the tag only on the Out on loan list", () => {
    expect(squadLoanTag(loan, 100, true)).toBe("At Luton Town · back Jun 2027");
    expect(squadLoanTag(loan, 200, false)).toBe("On loan from Liverpool");
  });
});
