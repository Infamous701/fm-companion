// National teams: their names ("England U21", "England Women"), which ones the Gender setting shows, and the order
// of their staff. Pure; unit-tested.
//
// A national team's type is the club team type code (`teamType.ts`). For national teams the codes read: 0 the
// senior team, 9 under-23, 10 under-21, 18 under-20, 11 under-19, 12 under-18 (England's under-21s play in the UEFA
// Under-21 Championship Qualifiers, its under-20s in the Under-20 Elite League; docs/national-teams.md). 33 is not
// known.

import type { NationalJob, NationalPlace, NationalTeamView } from "../bindings";
import { t } from "../i18n";
import type { Gender } from "./gender";

const LEVELS: Record<number, string> = { 0: "", 9: "U23", 10: "U21", 18: "U20", 11: "U19", 12: "U18" };

/** The age level of a national team: "" for the senior team, "U21", or "Team 33" for a code not known. */
export function levelName(teamType: number): string {
  return LEVELS[teamType] ?? t("fm:nationalTeams.unknownTeam", { code: teamType });
}

/** Oldest first: senior, U23, U21, U20, U19, U18, then codes not known in number order. */
export function levelRank(teamType: number): number {
  const order = [0, 9, 10, 18, 11, 12];
  const i = order.indexOf(teamType);
  return i >= 0 ? i : order.length + teamType;
}

/** A team's short label for its button: "Senior", "U21", and with both genders shown "Women", "Women U21". */
export function teamButtonLabel(team: Pick<NationalTeamView, "team_type" | "is_women">, bothGenders: boolean): string {
  const level = levelName(team.team_type);
  if (bothGenders) {
    const who = team.is_women ? t("fm:nationalTeams.women") : t("fm:nationalTeams.men");
    return level ? `${who} ${level}` : who;
  }
  return level || t("fm:nationalTeams.senior");
}

/** A national team's full name, as the game would say it: "England", "England U21", "England Women U19". */
export function nationalTeamName(nation: string, team: Pick<NationalTeamView, "team_type" | "is_women">): string {
  return [nation, team.is_women ? t("fm:nationalTeams.women") : "", levelName(team.team_type)].filter(Boolean).join(" ");
}

/** Whether the Gender setting shows a team (unknown gender counts as men's, as for clubs). */
export function showsTeam(gender: Gender, isWomen: boolean | null): boolean {
  return gender === "both" || (gender === "female") === Boolean(isWomen);
}

/**
 * The teams to show, men's then women's, oldest first. Senior teams (type 0) always stay; non-senior teams are
 * hidden when they have no squad, no staff, and no competition (e.g. FM's empty Team 33 / U18 placeholders).
 */
export function visibleTeams<
  T extends Pick<NationalTeamView, "team_type" | "is_women"> & {
    national_team_id?: number;
    players?: number;
    competition?: string | null;
  },
>(teams: T[], gender: Gender, staffedTeamIds?: ReadonlySet<number>): T[] {
  return teams
    .filter((t) => {
      if (!showsTeam(gender, t.is_women)) return false;
      if (t.team_type === 0) return true;
      const hasPlayers = (t.players ?? 0) > 0;
      const hasComp = Boolean(t.competition);
      const hasStaff = staffedTeamIds != null && t.national_team_id != null && staffedTeamIds.has(t.national_team_id);
      return hasPlayers || hasComp || hasStaff;
    })
    .sort((a, b) => Number(Boolean(a.is_women)) - Number(Boolean(b.is_women)) || levelRank(a.team_type) - levelRank(b.team_type));
}

/** The team to show first: the senior team with a squad, else the first with a squad, else the first. */
export function initialNationalTeam<T extends Pick<NationalTeamView, "team_type" | "players">>(teams: T[]): T | undefined {
  return teams.find((t) => t.team_type === 0 && t.players > 0) ?? teams.find((t) => t.players > 0) ?? teams[0];
}

/** What a player profile says about his national teams: "England (captain)", "England U21". */
export function placeText(p: NationalPlace): string {
  return nationalTeamName(p.nation, p) + (p.captain ? ` ${t("fm:nationalTeams.captain")}` : "");
}

// ---- staff

/** The jobs a team's staff are listed in: the head coach first, then the assistant, the coaches and the rest. */
const JOB_ORDER = [16, 20, 2, 22, 34, 26, 40, 48, 60, 62, 38, 46, 12, 50, 44, 14, 58];

/** Where a contract job comes in a national team's staff list (jobs not in the list come last, by code). */
export function jobRank(job: number): number {
  const i = JOB_ORDER.indexOf(job);
  return i >= 0 ? i : JOB_ORDER.length + job;
}

/** A person's national team jobs by team, in the order given: a profile shows the team on one line and its jobs (head
 *  coach first) on the next, so two jobs at one team share the team's line. */
export function jobsByTeam(jobs: NationalJob[]): (Omit<NationalJob, "job_type"> & { jobs: number[] })[] {
  const out: (Omit<NationalJob, "job_type"> & { jobs: number[] })[] = [];
  for (const j of jobs) {
    const t = out.find((o) => o.nation_uid === j.nation_uid && o.team_type === j.team_type && o.is_women === j.is_women);
    if (t) t.jobs.push(j.job_type);
    else out.push({ nation_uid: j.nation_uid, nation: j.nation, is_women: j.is_women, team_type: j.team_type, jobs: [j.job_type] });
  }
  for (const t of out) t.jobs.sort((a, b) => jobRank(a) - jobRank(b));
  return out;
}
