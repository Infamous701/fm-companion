// A club profile shows one team at a time: which team opens first, who is in a team, and how many. Pure; unit-tested.
import type { LoanPlace, SquadPlace, TeamView } from "../bindings";
import { formatDate, formatMonthYear } from "./format";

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

/** The club's players out on loan at other clubs, shown as one more team button after the club's own teams. */
export const ON_LOAN = -1;

/**
 * The tag beside a player in a club's Out on loan list: the club he is at and when he is back ("At Luton Town · back Jun
 * 2027"); the full date is its tooltip. The only loan tag with a date: Squad Depth's says only where he is.
 */
export function loanTag(loan: LoanPlace | undefined): string | null {
  if (!loan) return null;
  const at = loan.at_club ? `At ${loan.at_club}` : "On loan";
  return loan.until ? `${at} · back ${formatMonthYear(loan.until)}` : at;
}

/** The tooltip of a loan tag: the full day the loan ends ("Loan until 30 Jun 2027"). */
export function loanTitle(loan: LoanPlace | undefined): string | undefined {
  if (!loan) return undefined;
  return loan.until ? `Loan until ${formatDate(loan.until)}` : "Loan end date unknown";
}

/** The tag beside a player a club has loaned in, in its own squads: the club he belongs to ("On loan from
 *  F.C. Barcelona"), without the date (its tooltip, `loanTitle`); null for anyone else, the club's own loanees too. */
export function loanedInTag(loan: LoanPlace | undefined, clubUid: number): string | null {
  if (!loan || loan.from_club_uid === clubUid) return null;
  return loan.from_club ? `On loan from ${loan.from_club}` : "On loan";
}

/** The loan tag of a row in a club's squad table: with the date on the Out on loan list, the lending club elsewhere. */
export function squadLoanTag(loan: LoanPlace | undefined, clubUid: number, outOnLoan: boolean): string | null {
  return outOnLoan ? loanTag(loan) : loanedInTag(loan, clubUid);
}
