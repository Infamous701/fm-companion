// A club profile shows one team at a time: which team opens first, who is in a team, and how many. Pure; unit-tested.
import type { SquadPlace, TeamView } from "../bindings";

/** A team of the club, or `null` for people whose team is unknown or not one of the club's teams. */
export type TeamKey = number | null;

/** The team the profile opens on: the first team (team type 0), else the club's first listed team, else "no team". */
export function initialTeam(teams: TeamView[]): TeamKey {
  return (teams.find((t) => t.team_type === 0) ?? teams[0])?.team_id ?? null;
}

/** The key of each person's team, `null` when it is unknown or not one of `teams`. */
function keyOf(squads: SquadPlace[], teams: TeamView[]): (uid: number) => TeamKey {
  const ids = new Set(teams.map((t) => t.team_id));
  const teamOf = new Map(squads.map((s) => [s.uid, s.team_id]));
  return (uid) => {
    const id = teamOf.get(uid);
    return id !== undefined && ids.has(id) ? id : null;
  };
}

/** The people in `team`, in their given order (best first). */
export function membersOf<P extends { uid: number }>(people: P[], squads: SquadPlace[], teams: TeamView[], team: TeamKey): P[] {
  const key = keyOf(squads, teams);
  return people.filter((p) => key(p.uid) === team);
}

/** How many of `people` are in each team; people without one are counted under `null`. */
export function countByTeam<P extends { uid: number }>(people: P[], squads: SquadPlace[], teams: TeamView[]): Map<TeamKey, number> {
  const key = keyOf(squads, teams);
  const n = new Map<TeamKey, number>();
  for (const p of people) n.set(key(p.uid), (n.get(key(p.uid)) ?? 0) + 1);
  return n;
}
