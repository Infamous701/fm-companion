import { useContext, useEffect, useRef, useState, type ReactNode } from "react";
import type { ClubProfile, PlayerProfile, StaffProfile, TeamView } from "../bindings";
import { useTranslation } from "../i18n";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { formatNumber } from "../lib/format";
import { staffJobLabel } from "../lib/jobs";
import { LEVEL_KIND, levelWord, reputationLevelWord, statusWord } from "../lib/clubLevels";
import { formatMoney } from "../lib/money";
import { countByTeam, initialTeam, loanTitle, membersOf, ON_LOAN, squadLoanTag, type TeamKey } from "../lib/squads";
import { clickSquadSort, DEFAULT_SORT, positionRank, sortSquad, type SquadSort } from "../lib/squadSort";
import { tabForKey } from "../lib/tabs";
import { teamLabels } from "../lib/teamType";
import { NavProvider, useNav, type Nav } from "../lib/nav";
import { RowNavProvider, type Place } from "../lib/rowNav";
import { RowLink, rowArrowKeys } from "./RowLink";
import { InjuryTag } from "./InjuryTag";
import { OpenNation } from "./NationalProfileView";
import { DrawerStepLock, useDrawerBack } from "./Drawer";
import { Badge, ListBadge, ListPhoto } from "./Badge";
import { Star } from "./Star";
import { CompareButton } from "./CompareButton";
import { NameLead } from "./TableHead";
import { BackIcon, SortDownIcon, SortUpIcon } from "./Icons";
import { PlayerProfileView } from "./PlayerProfileView";
import { Rating, ReputationBar } from "./Rating";
import { StaffProfileView } from "./StaffProfileView";
import { useRefreshPulse } from "../lib/useRefreshPulse";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export type Person = { kind: "player" | "staff"; uid: number };

const SQUAD_TABS = ["players", "staff"] as const;
type SquadTab = (typeof SQUAD_TABS)[number];

/** The facility levels the header shows, in the game's order. */
const FACILITY_FACTS: ["training_facilities" | "youth_facilities" | "academy_coaching" | "youth_recruitment", string][] = [
  ["training_facilities", "Training"],
  ["youth_facilities", "Youth facilities"],
  ["academy_coaching", "Academy coaching"],
  ["youth_recruitment", "Youth recruitment"],
];

const plural = (n: number, one: string, many: string) => `${formatNumber(n)} ${n === 1 ? one : many}`;

/** A club's teams, players and staff in one card: team buttons pick the team (the first team at first), tabs pick
 *  players or staff. Clicking a person opens their profile in place, with a back arrow to the club. */
export function ClubProfileView({ profile: cp }: { profile: ClubProfile }) {
  const { t } = useTranslation("screens");
  const { money } = useApp();
  const { openNation } = useNav();
  const [person, setPerson] = useState<Person | null>(null);
  useDrawerBack(person !== null, () => setPerson(null));
  const [team, setTeam] = useState<TeamKey>(() => initialTeam(cp.teams));
  const playerCount = countByTeam(cp.players, cp.squads, cp.teams);
  const staffCount = countByTeam(cp.staff, cp.squads, cp.teams);
  const hasNoTeam = (playerCount.get(null) ?? 0) + (staffCount.get(null) ?? 0) > 0;
  // reconcile the selected team if a rescan changed the club's teams (e.g. a youth/B team disappeared)
  useEffect(() => {
    const valid = team === null ? hasNoTeam : team === ON_LOAN ? cp.loaned_out.length > 0 : cp.teams.some((t) => t.team_id === team);
    if (!valid) setTeam(initialTeam(cp.teams));
  }, [cp.teams, cp.loaned_out.length, hasNoTeam, team]);
  // kept while switching teams and while a person is open (this component stays mounted)
  const [tab, setTab] = useState<SquadTab>("players");
  const tabRefs = useRef<Partial<Record<SquadTab, HTMLButtonElement | null>>>({});
  const teamRefs = useRef<(HTMLButtonElement | null)[]>([]);
  // one sort per tab, kept across teams
  const [playerSort, setPlayerSort] = useState<SquadSort>(DEFAULT_SORT);
  const [staffSort, setStaffSort] = useState<SquadSort>(DEFAULT_SORT);
  const { club } = cp;

  const labels = teamLabels(cp.teams.map((t) => t.team_type));
  const rows: { key: TeamKey; team?: TeamView; label: string }[] = cp.teams.map((tm, i) => ({ key: tm.team_id, team: tm, label: labels[i] }));
  if (hasNoTeam) rows.push({ key: null, label: t("clubProfile.noTeam") });
  const away = team === ON_LOAN;
  if (cp.loaned_out.length > 0) rows.push({ key: ON_LOAN, label: t("clubProfile.outOnLoanCount", { count: cp.loaned_out.length }) });
  const selectedRow = rows.find((r) => r.key === team);
  const loanOf = new Map(cp.loans.map((l) => [l.uid, l]));

  const players = sortSquad(away ? cp.loaned_out : membersOf(cp.players, cp.squads, cp.teams, team), playerSort, (p, k) =>
    k === "name" ? p.name : k === "pos" ? (p.best_position ? positionRank(p.best_position) : null) : k === "age" ? p.age : k === "pa" ? p.pa : p.ca,
  );
  const staff = sortSquad(away ? [] : membersOf(cp.staff, cp.squads, cp.teams, team), staffSort, (s, k) =>
    k === "name" ? s.name : k === "job" ? staffJobLabel(s.job_type) : k === "age" ? s.age : k === "pa" ? s.pa : s.ca,
  );
  const where = away ? "players out on loan" : (selectedRow?.label ?? "No team");
  const squadRefresh = useRefreshPulse([team, tab, playerSort.key, playerSort.desc, staffSort.key, staffSort.desc]);

  return (
    <>
      {person && (
        <>
          <button type="button" className="btn quiet back-button" onClick={() => setPerson(null)}>
            <BackIcon /> {club.name}
          </button>
          <OpenPerson person={person} nav={{ openClub: undefined }} />
        </>
      )}
      <div hidden={person !== null}>
      <header className="card club-head">
        <div className="club-title">
          <Badge kind="club" uid={club.uid} name={club.name} className="pic-club-lg" />
          <div>
            <h2>{club.name}</h2>
            <p className="muted club-sub">
              {club.nation && (
                <span>
                  <Badge kind="nation" uid={club.nation_uid} name={club.nation} className="pic-inline" />
                  {openNation && club.nation_uid != null ? (
                    <button type="button" className="link-button" onClick={() => openNation(club.nation_uid!)}>
                      {club.nation}
                    </button>
                  ) : (
                    club.nation
                  )}
                </span>
              )}
              <span>
                <Badge kind="competition" uid={club.division ? club.competition_uid : null} name={club.division} className="pic-inline" />
                {club.division ?? t("clubProfile.noDivision")}
              </span>
              {statusWord(club.professional_status) && <span>{statusWord(club.professional_status)}</span>}
            </p>
          </div>
        </div>

        <div className="club-tiles">
          <div title="The first team's reputation, and the level the game shows for it">
            <span className="tile-value">{club.reputation == null ? "—" : <ReputationBar n={club.reputation} />}</span>
            <small>{reputationLevelWord(club.reputation_level) || t("profile.reputation")}</small>
          </div>
          <div title="Players in the first team">
            <span className="tile-value">{club.first_team_players}</span>
            <small>{t("clubProfile.firstTeam")}</small>
          </div>
          <div title="The first team's average current ability">
            <span className="tile-value">{club.first_team_avg_ca == null ? "—" : <Rating n={Math.round(club.first_team_avg_ca)} />}</span>
            <small>{t("clubProfile.avgCa")}</small>
          </div>
          <div title="The first team's average potential ability">
            <span className="tile-value">{club.first_team_avg_pa == null ? "—" : <Rating n={Math.round(club.first_team_avg_pa)} />}</span>
            <small>{t("clubProfile.avgPa")}</small>
          </div>
          <div title="The first team's average age, at the in-game date">
            <span className="tile-value">{club.first_team_avg_age == null ? "—" : club.first_team_avg_age.toFixed(1)}</span>
            <small>{t("clubProfile.avgAge")}</small>
          </div>
          <div>
            <span className="tile-value">{club.balance == null ? "—" : formatMoney(club.balance, money)}</span>
            <small>{t("clubProfile.balance")}</small>
          </div>
        </div>

        <div className="club-group">
          <h3>{t("clubProfile.people")}</h3>
          <dl className="club-facts">
            {(
              [
                [t("clubProfile.headCoach"), "staff", club.head_coach_uid, club.head_coach],
                [t("clubProfile.captain"), "player", club.captain_uid, club.captain],
                [t("clubProfile.viceCaptain"), "player", club.vice_captain_uid, club.vice_captain],
              ] as const
            ).map(([label, kind, uid, name]) => (
              <div key={label}>
                <dt>{label}</dt>
                <dd>
                  {uid != null && name ? (
                    <button className="link-button" onClick={() => setPerson({ kind, uid })}>
                      {name}
                    </button>
                  ) : (
                    "—"
                  )}
                </dd>
              </div>
            ))}
          </dl>
        </div>

        {FACILITY_FACTS.some(([k]) => club[k] != null) && (
          <div className="club-group">
            <h3>{t("clubProfile.facilities")}</h3>
            <dl className="club-facts">
              {FACILITY_FACTS.map(([k, label]) => {
                const keyMap = {
                  training_facilities: "clubProfile.training",
                  youth_facilities: "clubProfile.youthFacilities",
                  academy_coaching: "clubProfile.academyCoaching",
                  youth_recruitment: "clubProfile.youthRecruitment",
                } as const;
                return (
                  <div key={k}>
                    <dt>{t(keyMap[k], { defaultValue: label })}</dt>
                    <dd title={club[k] == null ? undefined : club[k] === 0 ? "None" : `${club[k]} of 20`}>{levelWord(LEVEL_KIND[k], club[k]) || "—"}</dd>
                  </div>
                );
              })}
            </dl>
          </div>
        )}
      </header>

      <section className="card squad-card" data-card-refresh={squadRefresh}>
        {rows.length > 1 && (
          <div className="team-chips" role="radiogroup" aria-label="Team">
            {rows.map((r, i) => {
              const on = r.key === team;
              return (
                <button
                  key={r.key ?? "none"}
                  ref={(el) => {
                    teamRefs.current[i] = el;
                  }}
                  role="radio"
                  aria-checked={on}
                  tabIndex={on ? 0 : -1}
                  className={on ? "on" : undefined}
                  title={
                    r.key === ON_LOAN
                      ? "The club's players out on loan at other clubs, with where they are and when they are back"
                      : `${r.team?.division ?? "No division"}: ${plural(playerCount.get(r.key) ?? 0, "player", "players")}, ${plural(staffCount.get(r.key) ?? 0, "staff", "staff")}`
                  }
                  onClick={() => setTeam(r.key)}
                  onKeyDown={(e) => {
                    // radio-group keys: left/up and right/down move and wrap, Home and End jump
                    const key = e.key === "ArrowDown" ? "ArrowRight" : e.key === "ArrowUp" ? "ArrowLeft" : e.key;
                    const to = tabForKey(rows.map((_, j) => j), i, key);
                    if (to === null) return;
                    e.preventDefault();
                    setTeam(rows[to].key);
                    teamRefs.current[to]?.focus();
                  }}
                >
                  {r.label}
                </button>
              );
            })}
          </div>
        )}
        <p className="team-line">
          <strong>{away ? "Out on loan" : (selectedRow?.label ?? "No team")}</strong>
          {away && <> · at other clubs</>}
          {selectedRow?.team?.division && <> · {selectedRow.team.division}</>}
          {selectedRow?.team?.reputation != null && (
            <>
              {" "}
              · reputation <ReputationBar n={selectedRow.team.reputation} />
            </>
          )}
        </p>
        <div className="card-tabs" role="tablist" aria-label={`${club.name}, ${where}`}>
          {SQUAD_TABS.map((t) => {
            const on = t === tab;
            return (
              <button
                key={t}
                ref={(el) => {
                  tabRefs.current[t] = el;
                }}
                id={`squad-tab-${t}`}
                role="tab"
                aria-selected={on}
                aria-controls="squad-panel"
                tabIndex={on ? 0 : -1}
                className={on ? "on" : undefined}
                onClick={() => setTab(t)}
                onKeyDown={(e) => {
                  const next = tabForKey(SQUAD_TABS, t, e.key);
                  if (next) {
                    e.preventDefault();
                    setTab(next);
                    tabRefs.current[next]?.focus();
                  }
                }}
              >
                {t === "players" ? "Players" : "Staff"} <span className="tab-count">{formatNumber(t === "players" ? players.length : staff.length)}</span>
              </button>
            );
          })}
        </div>
        <div id="squad-panel" role="tabpanel" aria-labelledby={`squad-tab-${tab}`} data-refresh={squadRefresh}>
          {tab === "players" ? (
            players.length === 0 ? (
              <p className="muted">No players in {where}.</p>
            ) : (
              <table className="list squad-fit squad-players">
                <thead>
                  <tr>
                    <SortTh label="Name" k="name" sort={playerSort} onSort={setPlayerSort} />
                    <SortTh label="Pos" k="pos" sort={playerSort} onSort={setPlayerSort} />
                    <SortTh label="Age" k="age" sort={playerSort} onSort={setPlayerSort} num />
                    <SortTh label="CA" k="ca" sort={playerSort} onSort={setPlayerSort} num />
                    <SortTh label="PA" k="pa" sort={playerSort} onSort={setPlayerSort} num />
                  </tr>
                </thead>
                <RowNavProvider value={{ openRow: (uid) => setPerson({ kind: "player", uid }) }}>
                <tbody onKeyDown={rowArrowKeys}>
                  {players.map((p) => (
                    <tr key={p.uid}>
                      <td>
                        <CompareButton uid={p.uid} name={p.name} kind="player" />
                        <Star uid={p.uid} name={p.name} />
                        <ListPhoto uid={p.uid} name={p.name} />
                        <ListBadge kind="nation" uid={p.nation_uid} name={p.nation} />
                        <RowLink uid={p.uid}>
                          {p.name}
                        </RowLink>
                        {club.captain_uid === p.uid && (
                          <span className="badge neutral" title="Captain">
                            C
                          </span>
                        )}
                        {squadLoanTag(loanOf.get(p.uid), club.uid, away) && (
                          <span className="squad-tag loan-tag" title={loanTitle(loanOf.get(p.uid))}>
                            {squadLoanTag(loanOf.get(p.uid), club.uid, away)}
                          </span>
                        )}
                        <InjuryTag facts={p} />
                      </td>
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
                </RowNavProvider>
              </table>
            )
          ) : staff.length === 0 ? (
            <p className="muted">No staff in {where}.</p>
          ) : (
            <table className="list squad-fit squad-staff">
              <thead>
                <tr>
                  <SortTh label="Name" k="name" sort={staffSort} onSort={setStaffSort} />
                  <SortTh label="Job" k="job" sort={staffSort} onSort={setStaffSort} />
                  <SortTh label="Age" k="age" sort={staffSort} onSort={setStaffSort} num />
                  <SortTh label="CA" k="ca" sort={staffSort} onSort={setStaffSort} num />
                  <SortTh label="PA" k="pa" sort={staffSort} onSort={setStaffSort} num />
                </tr>
              </thead>
              <RowNavProvider value={{ openRow: (uid) => setPerson({ kind: "staff", uid }) }}>
              <tbody onKeyDown={rowArrowKeys}>
                {staff.map((s) => (
                  <tr key={s.uid}>
                    <td>
                      <CompareButton uid={s.uid} name={s.name} kind="staff" />
                      <Star uid={s.uid} name={s.name} />
                      <ListPhoto uid={s.uid} name={s.name} />
                      <ListBadge kind="nation" uid={s.nation_uid} name={s.nation} />
                      <RowLink uid={s.uid}>
                        {s.name}
                      </RowLink>
                    </td>
                    <td>{staffJobLabel(s.job_type)}</td>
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
          )}
          {cp.players_total + cp.staff_total > cp.players.length + cp.staff.length && (
            <p className="muted small">Not everyone at this club could be loaded: the list is capped.</p>
          )}
        </div>
      </section>
      </div>
    </>
  );
}


export function OpenPerson({ person, nav }: { person: Person; nav?: Partial<Nav> }) {
  const { dataVersion } = useApp();
  const parentNav = useNav();
  const [profile, setProfile] = useState<PlayerProfile | StaffProfile | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [retrySeq, setRetrySeq] = useState(0);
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
  }, [person, dataVersion, retrySeq]);
  const effectiveNav: Nav = nav ? { ...parentNav, ...nav } : parentNav;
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
      {profile === undefined && !error && <p className="muted">Loading…</p>}
      {profile === null && <p className="muted">This person is no longer in the database.</p>}
      <NavProvider value={effectiveNav}>
        {profile && person.kind === "player" && <PlayerProfileView profile={profile as PlayerProfile} />}
        {profile && person.kind === "staff" && <StaffProfileView profile={profile as StaffProfile} />}
      </NavProvider>
    </>
  );
}

/**
 * A person's profile in a drawer, where the club's name opens that club's profile in place, and a national team (or the
 * nationality under the name) that nation's national teams, with a back button to the person (as a person opens from a
 * club's squad). The person's profile stays mounted underneath, so going back finds it as it was. Give it a `key` of
 * the person, so stepping to another person starts again at their profile.
 */
export function WithPlaceProfile({
  name,
  place: shown,
  onPlace,
  children,
}: {
  name: string;
  /** The club or nation shown, when the list around the drawer decides it (a club or nation link in a row). */
  place?: Place | null;
  onPlace?: (place: Place | null) => void;
  children: ReactNode;
}) {
  const [own, setOwn] = useState<Place | null>(null);
  const place = onPlace ? (shown ?? null) : own;
  const setPlace = onPlace ?? setOwn;
  const setStepLock = useContext(DrawerStepLock);
  // the app's own ways out (open a player, the Players list) still work from inside; clubs and nations open here
  const parentNav = useNav();
  useDrawerBack(place !== null, () => setPlace(null));
  // with a club or nation shown, pause the outer drawer's ↑ ↓ person stepping (and hide its hint) without
  // blocking arrow keys inside the club/nation view itself
  useEffect(() => {
    setStepLock?.(place !== null);
    return () => setStepLock?.(false);
  }, [place, setStepLock]);
  return (
    <NavProvider
      value={{
        ...parentNav,
        openClub: (uid) => setPlace({ kind: "club", uid }),
        openNation: (uid) => setPlace({ kind: "nation", uid }),
      }}
    >
      {place !== null && (
        <>
          <button type="button" className="btn quiet back-button" onClick={() => setPlace(null)}>
            <BackIcon /> {name}
          </button>
          {place.kind === "club" ? <OpenClub uid={place.uid} /> : <OpenNation uid={place.uid} />}
        </>
      )}
      <div hidden={place !== null}>{children}</div>
    </NavProvider>
  );
}

/** A club or nation opened from a list with no profile open: its own drawer content. */
export function OpenPlace({ place }: { place: Place }) {
  return place.kind === "club" ? <OpenClub uid={place.uid} /> : <OpenNation uid={place.uid} />;
}

export function OpenClub({ uid }: { uid: number }) {
  const { dataVersion } = useApp();
  const [profile, setProfile] = useState<ClubProfile | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [retrySeq, setRetrySeq] = useState(0);
  useEffect(() => {
    let cancelled = false;
    setError(null);
    setProfile((prev) => (prev && prev.club.uid === uid ? prev : undefined));
    api
      .clubProfile(uid)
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
      {profile === undefined && !error && <p className="muted">Loading…</p>}
      {profile === null && <p className="muted">This club is no longer in the database.</p>}
      {profile && profile.club.uid === uid && <ClubProfileView key={uid} profile={profile} />}
    </>
  );
}

/** A table heading that sorts its column: click to sort, click again to reverse. */
export function SortTh({ label, k, sort, onSort, num, flag = true }: { label: string; k: string; sort: SquadSort; onSort: (s: SquadSort) => void; num?: boolean; /** Whether the rows show a flag before the name (the heading leaves room for it). */ flag?: boolean }) {
  const on = sort.key === k;
  return (
    <th className={num ? "num" : undefined} aria-sort={on ? (sort.desc ? "descending" : "ascending") : "none"}>
      {/* the rows have the star, compare button, photo and flag before a name: the heading starts where the names do */}
      {k === "name" && <NameLead compare flag={flag} />}
      <button className="th-button" title="Click to sort, again to reverse" onClick={() => onSort(clickSquadSort(sort, k))}>
        <span className="th-text">{label}</span>
        <span className="sort-mark" aria-hidden="true">
          {on ? sort.desc ? <SortDownIcon /> : <SortUpIcon /> : null}
        </span>
      </button>
    </th>
  );
}
