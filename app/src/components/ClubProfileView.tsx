import { useEffect, useState } from "react";
import type { ClubProfile, PlayerProfile, StaffProfile } from "../bindings";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { formatNumber } from "../lib/format";
import { teamTypeName } from "../lib/teamType";
import { BackIcon } from "./Icons";
import { PlayerProfileView } from "./PlayerProfileView";
import { Rating, ReputationBar } from "./Rating";
import { StaffProfileView } from "./StaffProfileView";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

type Person = { kind: "player" | "staff"; uid: number };

/** A club's teams, squad and staff. Clicking a person opens their profile in place, with a back arrow to the club. */
export function ClubProfileView({ profile: cp }: { profile: ClubProfile }) {
  const [person, setPerson] = useState<Person | null>(null);
  const { club } = cp;

  if (person) {
    return (
      <>
        <button className="btn quiet" onClick={() => setPerson(null)}>
          <BackIcon /> {club.name}
        </button>
        <OpenPerson person={person} />
      </>
    );
  }

  return (
    <>
      <header className="card">
        <h1>{club.name}</h1>
        <p className="muted">{club.division ?? "No division"}</p>
        <dl className="facts">
          <div className="fact">
            <dt>Reputation</dt>
            <dd>{club.reputation == null ? "—" : <ReputationBar n={club.reputation} />}</dd>
          </div>
          <div className="fact">
            <dt>First-team players</dt>
            <dd>
              {club.first_team_players}
              {club.first_team_avg_ca != null && (
                <>
                  {" "}
                  · average CA <Rating n={Math.round(club.first_team_avg_ca)} />
                </>
              )}
            </dd>
          </div>
        </dl>
      </header>

      {cp.teams.length > 0 && (
        <section className="card">
          <h2>Teams</h2>
          <table className="list">
            <tbody>
              {cp.teams.map((t) => (
                <tr key={t.team_id}>
                  <td>{teamTypeName(t.team_type)}</td>
                  <td>{t.division ?? ""}</td>
                  <td className="num">{t.reputation == null ? "" : <ReputationBar n={t.reputation} />}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}

      <section className="card">
        <h2>Players</h2>
        <p className="muted small">
          {cp.players_total > cp.players.length
            ? `The best ${cp.players.length} of ${formatNumber(cp.players_total)}, by current ability.`
            : `${formatNumber(cp.players_total)} with a contract, by current ability.`}
        </p>
        <table className="list">
          <thead>
            <tr>
              <th>Name</th>
              <th>Pos</th>
              <th className="num">Age</th>
              <th className="num">CA</th>
              <th className="num">PA</th>
            </tr>
          </thead>
          <tbody>
            {cp.players.map((p) => (
              <tr key={p.uid} onClick={() => setPerson({ kind: "player", uid: p.uid })}>
                <td>{p.name}</td>
                <td>{p.best_position ?? ""}</td>
                <td className="num">{p.age ?? ""}</td>
                <td className="num">
                  <Rating n={p.ca} />
                </td>
                <td className="num">
                  <Rating n={p.pa} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {cp.players.length === 0 && <p className="muted">No players with a contract.</p>}
      </section>

      <section className="card">
        <h2>Staff</h2>
        <p className="muted small">
          {cp.staff_total > cp.staff.length
            ? `The best ${cp.staff.length} of ${formatNumber(cp.staff_total)}, by current ability.`
            : `${formatNumber(cp.staff_total)} with a contract, by current ability.`}
        </p>
        <table className="list">
          <thead>
            <tr>
              <th>Name</th>
              <th className="num">Age</th>
              <th className="num">CA</th>
            </tr>
          </thead>
          <tbody>
            {cp.staff.map((s) => (
              <tr key={s.uid} onClick={() => setPerson({ kind: "staff", uid: s.uid })}>
                <td>{s.name}</td>
                <td className="num">{s.age ?? ""}</td>
                <td className="num">
                  <Rating n={s.ca} />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
        {cp.staff.length === 0 && <p className="muted">No staff with a contract.</p>}
      </section>
    </>
  );
}

function OpenPerson({ person }: { person: Person }) {
  const { dataVersion } = useApp();
  const [profile, setProfile] = useState<PlayerProfile | StaffProfile | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
    setError(null);
    setProfile(undefined);
    (person.kind === "player" ? api.playerProfile(person.uid) : api.staffProfile(person.uid))
      .then((p) => !cancelled && setProfile(p))
      .catch((e) => !cancelled && setError(message(e)));
    return () => {
      cancelled = true;
    };
  }, [person, dataVersion]);
  return (
    <>
      {error && (
        <section className="card problem" role="alert">
          <p>{error}</p>
        </section>
      )}
      {profile === undefined && !error && <p className="muted">Loading…</p>}
      {profile === null && <p className="muted">This person is no longer in the database.</p>}
      {profile && person.kind === "player" && <PlayerProfileView profile={profile as PlayerProfile} />}
      {profile && person.kind === "staff" && <StaffProfileView profile={profile as StaffProfile} />}
    </>
  );
}

/** Loads a club's profile (re-loaded after a scan). */
export function OpenClub({ uid }: { uid: number }) {
  const { dataVersion } = useApp();
  const [profile, setProfile] = useState<ClubProfile | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
    setError(null);
    api
      .clubProfile(uid)
      .then((p) => !cancelled && setProfile(p))
      .catch((e) => !cancelled && setError(message(e)));
    return () => {
      cancelled = true;
    };
  }, [uid, dataVersion]);
  return (
    <>
      {error && (
        <section className="card problem" role="alert">
          <p>{error}</p>
        </section>
      )}
      {profile === undefined && !error && <p className="muted">Loading…</p>}
      {profile === null && <p className="muted">This club is no longer in the database.</p>}
      {profile && profile.club.uid === uid && <ClubProfileView key={uid} profile={profile} />}
    </>
  );
}
