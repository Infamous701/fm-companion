import { useEffect, useRef, useState } from "react";
import type { NationalProfile, PlayerRow } from "../bindings";
import { useTranslation } from "../i18n";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { formatNumber } from "../lib/format";
import { initialNationalTeam, jobRank, nationalTeamName, teamButtonLabel, visibleTeams } from "../lib/nationalTeams";
import { staffJobLabel } from "../lib/jobs";
import { positionRank, sortSquad, type SquadSort } from "../lib/squadSort";
import { tabForKey } from "../lib/tabs";
import { Badge, ListBadge, ListPhoto } from "./Badge";
import { CompareButton } from "./CompareButton";
import { useDrawerBack } from "./Drawer";
import { BackIcon } from "./Icons";
import { OpenClub, OpenPerson, SortTh, type Person } from "./ClubProfileView";
import { Rating, ReputationBar } from "./Rating";
import { PlaceLink, RowLink, rowArrowKeys } from "./RowLink";
import { RowNavProvider, type Place } from "../lib/rowNav";
import { Star } from "./Star";
import { useRefreshPulse } from "../lib/useRefreshPulse";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** The game lists a squad by position (keepers first): that order is the one to start from. */
const GAME_ORDER: SquadSort = { key: "order", desc: false };
/** The staff are listed by job: the head coach first. */
const JOB_ORDER: SquadSort = { key: "job", desc: false };

const TABS = ["players", "staff"] as const;
type Tab = (typeof TABS)[number];

/** One member of a team's staff: a person (staff, or a player who also coaches) and their jobs there. */
interface StaffMember {
  uid: number;
  kind: "player" | "staff";
  name: string;
  age: number | null;
  ca: number;
  pa: number;
  club: string | null;
  club_uid: number | null;
  jobs: number[];
}

/**
 * A nation's national teams in one card: buttons pick the team (men's and women's at every age level the Gender
 * setting shows; the senior team at first), and its squad is listed in the game's order. Clicking a player opens
 * their profile in place, with a back arrow to the nation; clicking a club does the same with the club.
 */
export function NationalProfileView({ profile: np }: { profile: NationalProfile }) {
  const { t } = useTranslation("screens");
  const { gender } = useApp();
  const staffedTeamIds = new Set(np.jobs.map((j) => j.national_team_id));
  const teams = visibleTeams(np.teams, gender, staffedTeamIds);
  const [teamId, setTeamId] = useState<number | null>(() => initialNationalTeam(teams)?.national_team_id ?? null);
  const [person, setPerson] = useState<Person | null>(null);
  const [club, setClub] = useState<number | null>(null);
  const away = person !== null || club !== null;
  const goBack = () => {
    setPerson(null);
    setClub(null);
  };
  useDrawerBack(away, goBack);
  const openPlace = (p: Place) => {
    if (p.kind === "club") setClub(p.uid);
  };
  const [sort, setSort] = useState<SquadSort>(GAME_ORDER);
  const [staffSort, setStaffSort] = useState<SquadSort>(JOB_ORDER);
  const [tab, setTab] = useState<Tab>("players");
  const tabRefs = useRef<Partial<Record<Tab, HTMLButtonElement | null>>>({});
  const teamRefs = useRef<(HTMLButtonElement | null)[]>([]);

  // the Gender setting changed and hid the team on show: start again from the first one shown
  const team = teams.find((t) => t.national_team_id === teamId) ?? initialNationalTeam(teams);
  useEffect(() => {
    if (team && team.national_team_id !== teamId) setTeamId(team.national_team_id);
  }, [team, teamId]);

  const both = gender === "both";
  const byUid = new Map<number, PlayerRow>(np.players.map((p) => [p.uid, p]));
  const places = np.squads.filter((s) => s.national_team_id === team?.national_team_id);
  const order = new Map<number, number>(places.map((s) => [s.uid, s.position]));
  const squad = sortSquad(
    places.map((s) => byUid.get(s.uid)).filter((p): p is PlayerRow => p !== undefined),
    sort,
    (p, k) =>
      k === "order" ? order.get(p.uid) ?? null
        : k === "name" ? p.name
        : k === "pos" ? (p.best_position ? positionRank(p.best_position) : null)
        : k === "club" ? p.club
        : k === "age" ? p.age
        : k === "pa" ? p.pa
        : p.ca,
  );
  const name = team ? nationalTeamName(np.name, team) : np.name;
  const captain = team?.captain_uid != null ? byUid.get(team.captain_uid) : undefined;
  const vice = team?.vice_captain_uid != null ? byUid.get(team.vice_captain_uid) : undefined;
  const avg = (f: (p: PlayerRow) => number | null) => {
    const v = squad.map(f).filter((x): x is number => x != null);
    return v.length ? v.reduce((a, b) => a + b, 0) / v.length : null;
  };
  const avgCa = avg((p) => p.ca);
  const avgPa = avg((p) => p.pa);
  const avgAge = avg((p) => p.age);

  // the team's staff: everyone with a job there, a person once with all their jobs
  const people = new Map<number, Omit<StaffMember, "jobs">>();
  for (const s of np.staff) people.set(s.uid, { uid: s.uid, kind: "staff", name: s.name, age: s.age, ca: s.ca, pa: s.pa, club: s.club, club_uid: s.club_uid });
  for (const p of np.staff_players) if (!people.has(p.uid)) people.set(p.uid, { uid: p.uid, kind: "player", name: p.name, age: p.age, ca: p.ca, pa: p.pa, club: p.club, club_uid: p.club_uid });
  const jobsOf = new Map<number, number[]>();
  for (const j of np.jobs) if (j.national_team_id === team?.national_team_id) jobsOf.set(j.uid, [...(jobsOf.get(j.uid) ?? []), j.job_type].sort((a, b) => jobRank(a) - jobRank(b)));
  const staff = sortSquad(
    [...jobsOf].flatMap(([uid, jobs]) => { const p = people.get(uid); return p ? [{ ...p, jobs }] : []; }),
    staffSort,
    (s, k) => (k === "job" ? jobRank(s.jobs[0]) : k === "name" ? s.name : k === "club" ? s.club : k === "age" ? s.age : k === "pa" ? s.pa : s.ca),
  );
  const headCoach = staff.find((s) => s.jobs.includes(16));
  const teamRefresh = useRefreshPulse([team?.national_team_id]);
  const panelRefresh = useRefreshPulse([
    team?.national_team_id,
    tab,
    sort.key,
    sort.desc,
    staffSort.key,
    staffSort.desc,
  ]);

  return (
    <>
      {away && (
        <>
          <button type="button" className="btn quiet back-button" onClick={goBack}>
            <BackIcon /> {team ? nationalTeamName(np.name, team) : np.name}
          </button>
          {person ? <OpenPerson person={person} nav={{ openNation: undefined }} /> : club !== null && <OpenClub key={club} uid={club} />}
        </>
      )}
      <div hidden={away}>
      <header className="card club-head" data-card-refresh={teamRefresh}>
        <div className="club-title">
          <Badge kind="nation" uid={np.nation_uid} name={np.name} className="pic-club-lg" />
          <div>
            <h2>{name}</h2>
            <p className="muted club-sub">
              {np.code && <span>{np.code}</span>}
              {team?.competition && <span>{team.competition}</span>}
            </p>
          </div>
        </div>
        <div className="club-tiles" data-refresh={teamRefresh}>
          <div title="The team's reputation">
            <span className="tile-value">{team?.reputation == null ? "—" : <ReputationBar n={team.reputation} />}</span>
            <small>{t("profile.reputation")}</small>
          </div>
          <div title="Players in the squad">
            <span className="tile-value">{squad.length}</span>
            <small>{t("sections.Squad")}</small>
          </div>
          <div title="The squad's average current ability">
            <span className="tile-value">{avgCa == null ? "—" : <Rating n={Math.round(avgCa)} />}</span>
            <small>{t("clubProfile.avgCa")}</small>
          </div>
          <div title="The squad's average potential ability">
            <span className="tile-value">{avgPa == null ? "—" : <Rating n={Math.round(avgPa)} />}</span>
            <small>{t("clubProfile.avgPa")}</small>
          </div>
          <div title="The squad's average age, at the in-game date">
            <span className="tile-value">{avgAge == null ? "—" : avgAge.toFixed(1)}</span>
            <small>{t("clubProfile.avgAge")}</small>
          </div>
        </div>
        <div className="club-group">
          <h3>{t("clubProfile.people")}</h3>
          <dl className="club-facts">
            {(
              [
                [t("clubProfile.headCoach"), headCoach ? { uid: headCoach.uid, name: headCoach.name, kind: headCoach.kind } : undefined],
                [t("clubProfile.captain"), captain ? { uid: captain.uid, name: captain.name, kind: "player" as const } : undefined],
                [t("clubProfile.viceCaptain"), vice ? { uid: vice.uid, name: vice.name, kind: "player" as const } : undefined],
              ] as const
            ).map(([label, p]) => (
              <div key={label}>
                <dt>{label}</dt>
                <dd>
                  {p ? (
                    <button className="link-button" onClick={() => setPerson({ kind: p.kind, uid: p.uid })}>
                      {p.name}
                    </button>
                  ) : (
                    "—"
                  )}
                </dd>
              </div>
            ))}
          </dl>
        </div>
      </header>

      <section className="card squad-card" data-card-refresh={panelRefresh}>
        {teams.length > 1 && (
          <div className="team-chips" role="radiogroup" aria-label="National team">
            {teams.map((t, i) => {
              const on = t.national_team_id === team?.national_team_id;
              return (
                <button
                  key={t.national_team_id}
                  ref={(el) => {
                    teamRefs.current[i] = el;
                  }}
                  role="radio"
                  aria-checked={on}
                  tabIndex={on ? 0 : -1}
                  className={on ? "on" : t.players === 0 ? "empty" : undefined}
                  title={`${nationalTeamName(np.name, t)}: ${t.players === 0 ? "no squad named" : `${formatNumber(t.players)} players`}${t.competition ? `, ${t.competition}` : ""}`}
                  onClick={() => setTeamId(t.national_team_id)}
                  onKeyDown={(e) => {
                    const key = e.key === "ArrowDown" ? "ArrowRight" : e.key === "ArrowUp" ? "ArrowLeft" : e.key;
                    const to = tabForKey(teams.map((_, j) => j), i, key);
                    if (to === null) return;
                    e.preventDefault();
                    setTeamId(teams[to].national_team_id);
                    teamRefs.current[to]?.focus();
                  }}
                >
                  {teamButtonLabel(t, both)}
                </button>
              );
            })}
          </div>
        )}
        {teams.length > 0 && (
          <div className="card-tabs" role="tablist" aria-label={name}>
            {TABS.map((t) => {
              const on = t === tab;
              return (
                <button
                  key={t}
                  ref={(el) => {
                    tabRefs.current[t] = el;
                  }}
                  id={`nat-tab-${t}`}
                  role="tab"
                  aria-selected={on}
                  aria-controls="nat-panel"
                  tabIndex={on ? 0 : -1}
                  className={on ? "on" : undefined}
                  onClick={() => setTab(t)}
                  onKeyDown={(e) => {
                    const next = tabForKey(TABS, t, e.key);
                    if (next) {
                      e.preventDefault();
                      setTab(next);
                      tabRefs.current[next]?.focus();
                    }
                  }}
                >
                  {t === "players" ? "Players" : "Staff"} <span className="tab-count">{formatNumber(t === "players" ? squad.length : staff.length)}</span>
                </button>
              );
            })}
          </div>
        )}
        {teams.length === 0 ? (
          <p className="muted">
            {np.name} has no {gender === "both" ? "national team" : gender === "female" ? "women's national team" : "men's national team"} in this save.
          </p>
        ) : (
          <div id="nat-panel" role="tabpanel" aria-labelledby={`nat-tab-${tab}`} data-refresh={panelRefresh}>
            {tab === "staff" ? (
              staff.length === 0 ? (
                <p className="muted">No staff at {name}.</p>
              ) : (
                <table className="list nat-squad nat-staff">
              <thead>
                <tr>
                  <SortTh label="Name" k="name" sort={staffSort} onSort={setStaffSort} flag={false} />
                  <SortTh label="Job" k="job" sort={staffSort} onSort={setStaffSort} />
                  <SortTh label="Club" k="club" sort={staffSort} onSort={setStaffSort} />
                  <SortTh label="Age" k="age" sort={staffSort} onSort={setStaffSort} num />
                  <SortTh label="CA" k="ca" sort={staffSort} onSort={setStaffSort} num />
                  <SortTh label="PA" k="pa" sort={staffSort} onSort={setStaffSort} num />
                </tr>
              </thead>
              <RowNavProvider value={{ openRow: (uid) => setPerson({ kind: staff.find((x) => x.uid === uid)?.kind ?? "staff", uid }), openPlace }}>
              <tbody onKeyDown={rowArrowKeys}>
                {staff.map((s) => (
                  <tr key={s.uid}>
                    <td>
                      <CompareButton uid={s.uid} name={s.name} kind={s.kind} />
                      <Star uid={s.uid} name={s.name} />
                      <ListPhoto uid={s.uid} name={s.name} />
                      <RowLink uid={s.uid}>{s.name}</RowLink>
                    </td>
                    <td title={s.kind === "player" ? "A player who also has this job" : undefined}>
                      {s.jobs.map((j) => staffJobLabel(j)).join(", ")}
                      {s.kind === "player" && <span className="muted"> (player)</span>}
                    </td>
                    <td className="nat-club" title={s.club ?? undefined}>
                      <ListBadge kind="club" uid={s.club_uid} name={s.club} />
                      <PlaceLink kind="club" uid={s.club_uid}>{s.club ?? ""}</PlaceLink>
                    </td>
                    <td className="num">{s.age ?? ""}</td>
                    <td className="num">
                      <Rating n={s.ca} />
                    </td>
                    <td className="num">
                      <Rating n={s.pa} />
                    </td>
                  </tr>
                ))}
              </tbody>
              </RowNavProvider>
            </table>
          )
        ) : squad.length === 0 ? (
          <p className="muted">The game has not named a squad for {name} yet.</p>
        ) : (
          <table className="list nat-squad nat-players">
            <thead>
              <tr>
                <SortTh label="#" k="order" sort={sort} onSort={setSort} num />
                <SortTh label="Name" k="name" sort={sort} onSort={setSort} flag={false} />
                <SortTh label="Pos" k="pos" sort={sort} onSort={setSort} />
                <SortTh label="Club" k="club" sort={sort} onSort={setSort} />
                <SortTh label="Age" k="age" sort={sort} onSort={setSort} num />
                <SortTh label="CA" k="ca" sort={sort} onSort={setSort} num />
                <SortTh label="PA" k="pa" sort={sort} onSort={setSort} num />
              </tr>
            </thead>
            <RowNavProvider value={{ openRow: (uid) => setPerson({ kind: "player", uid }), openPlace }}>
            <tbody onKeyDown={rowArrowKeys}>
              {squad.map((p) => (
                <tr key={p.uid}>
                  <td className="num muted">{(order.get(p.uid) ?? 0) + 1}</td>
                  <td>
                    <CompareButton uid={p.uid} name={p.name} kind="player" />
                    <Star uid={p.uid} name={p.name} />
                    <ListPhoto uid={p.uid} name={p.name} />
                    <RowLink uid={p.uid}>{p.name}</RowLink>
                    {p.uid === team?.captain_uid && (
                      <span className="badge neutral" title="Captain">
                        C
                      </span>
                    )}
                  </td>
                  <td>{p.best_position ?? ""}</td>
                  <td className="nat-club" title={p.club ?? undefined}>
                    <ListBadge kind="club" uid={p.club_uid} name={p.club} />
                    <PlaceLink kind="club" uid={p.club_uid}>{p.club ?? ""}</PlaceLink>
                  </td>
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
            </RowNavProvider>
          </table>
            )}
          </div>
        )}
      </section>
      </div>
    </>
  );
}

/** Loads a nation's national teams (re-loaded after a scan). */
export function OpenNation({ uid }: { uid: number }) {
  const { dataVersion } = useApp();
  const [profile, setProfile] = useState<NationalProfile | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [retrySeq, setRetrySeq] = useState(0);
  // a nation loads in a few milliseconds: "Loading…" only if it takes longer than that, so it does not flicker
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    setSlow(false);
    const t = setTimeout(() => setSlow(true), 250);
    return () => clearTimeout(t);
  }, [uid, retrySeq]);
  useEffect(() => {
    let cancelled = false;
    setError(null);
    setProfile((prev) => (prev && prev.nation_uid === uid ? prev : undefined));
    api
      .nationalProfile(uid)
      .then((p) => !cancelled && setProfile(p))
      .catch((e) => !cancelled && setError(message(e)));
    return () => {
      cancelled = true;
    };
  }, [uid, dataVersion, retrySeq]);
  return (
    <>
      {error && (
        <section className="card problem" role="alert">
          <p>{error}</p>
          <button type="button" className="btn" onClick={() => setRetrySeq((n) => n + 1)}>
            Try again
          </button>
        </section>
      )}
      {(profile === undefined || (profile && profile.nation_uid !== uid)) && !error && slow && <p className="muted">Loading…</p>}
      {profile === null && <p className="muted">This nation has no national teams in the database.</p>}
      {profile && profile.nation_uid === uid && <NationalProfileView key={uid} profile={profile} />}
    </>
  );
}
