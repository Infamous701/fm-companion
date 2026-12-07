import { describe, expect, it } from "vitest";
import {
  initialNationalTeam,
  jobRank,
  jobsByTeam,
  levelName,
  nationalTeamName,
  placeText,
  showsTeam,
  teamButtonLabel,
  visibleTeams,
} from "./nationalTeams";

const team = (team_type: number, is_women: boolean | null, players = 23) => ({ team_type, is_women, players });

describe("national team names", () => {
  it("names the age levels, and says so for a code it does not know", () => {
    expect([0, 9, 10, 18, 11, 12, 33].map(levelName)).toEqual(["", "U23", "U21", "U20", "U19", "U18", "Team 33"]);
  });

  it("builds the full name the way the game says it", () => {
    expect(nationalTeamName("England", team(0, false))).toBe("England");
    expect(nationalTeamName("England", team(10, false))).toBe("England U21");
    expect(nationalTeamName("England", team(0, true))).toBe("England Women");
    expect(nationalTeamName("England", team(11, true))).toBe("England Women U19");
  });

  it("labels the buttons by gender only when both genders are shown", () => {
    expect(teamButtonLabel(team(0, false), false)).toBe("Senior");
    expect(teamButtonLabel(team(10, true), false)).toBe("U21");
    expect(teamButtonLabel(team(0, false), true)).toBe("Men");
    expect(teamButtonLabel(team(10, true), true)).toBe("Women U21");
  });

  it("marks the captain in a profile", () => {
    expect(placeText({ nation_uid: 765, nation: "England", is_women: false, team_type: 0, captain: true })).toBe("England (captain)");
    expect(placeText({ nation_uid: 765, nation: "England", is_women: false, team_type: 10, captain: false })).toBe("England U21");
  });
});

describe("which teams are shown", () => {
  it("follows the Gender setting, unknown counting as men's", () => {
    expect([showsTeam("both", true), showsTeam("male", true), showsTeam("female", true)]).toEqual([true, false, true]);
    expect([showsTeam("male", null), showsTeam("female", null)]).toEqual([true, false]);
  });

  it("puts men's before women's and the oldest level first", () => {
    const teams = [team(12, false), team(0, true), team(10, false), team(0, false), team(33, false), team(18, false)];
    expect(visibleTeams(teams, "both").map((t) => teamButtonLabel(t, true))).toEqual(["Men", "Men U21", "Men U20", "Men U18", "Men Team 33", "Women"]);
    expect(visibleTeams(teams, "female").map((t) => t.team_type)).toEqual([0]);
  });

  it("hides empty non-senior teams with no players, staff, or competition, while keeping senior", () => {
    const teams = [
      { national_team_id: 1, team_type: 0, is_women: true, players: 0, competition: null },
      { national_team_id: 2, team_type: 9, is_women: true, players: 23, competition: null },
      { national_team_id: 3, team_type: 11, is_women: true, players: 0, competition: null },
      { national_team_id: 4, team_type: 18, is_women: true, players: 0, competition: "U20 Cup" },
      { national_team_id: 5, team_type: 33, is_women: true, players: 0, competition: null },
    ];
    const staffed = new Set([3]);
    expect(visibleTeams(teams, "female", staffed).map((t) => t.team_type)).toEqual([0, 9, 18, 11]);
  });

  it("opens on the senior team with a squad, else the first with one", () => {
    expect(initialNationalTeam([team(0, false), team(10, false)])?.team_type).toBe(0);
    expect(initialNationalTeam([team(0, false, 0), team(10, false)])?.team_type).toBe(10);
    expect(initialNationalTeam([team(0, false, 0), team(10, false, 0)])?.team_type).toBe(0);
    expect(initialNationalTeam([])).toBeUndefined();
  });
});

describe("national team staff", () => {
  it("lists the head coach first, then the assistant and coaches; unknown jobs last", () => {
    const jobs = [34, 2, 99, 16, 12, 20];
    expect([...jobs].sort((a, b) => jobRank(a) - jobRank(b))).toEqual([16, 20, 2, 34, 12, 99]);
  });

  it("groups the jobs by team, the head coach first, so a team is named once", () => {
    const job = (team_type: number, is_women: boolean, job_type: number) => ({ nation_uid: 769, nation: "Germany", is_women, team_type, job_type });
    const t = jobsByTeam([job(0, false, 34), job(0, false, 16), job(10, false, 2), job(0, true, 16)]);
    expect(t.map((x) => [x.team_type, x.is_women, x.jobs])).toEqual([[0, false, [16, 34]], [10, false, [2]], [0, true, [16]]]);
    expect(jobsByTeam([])).toEqual([]);
  });
});
