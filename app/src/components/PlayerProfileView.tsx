import { Fragment, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import type { AtPa, InjuryView, NationalJob, NationalPlace, PeakForecast, PersonView, PlayerProfile } from "../bindings";
import { api } from "../lib/api";
import { CA_TITLE, atPaState, forecastTitle, loadAttrView, paTitle, projectionMap, saveAttrView, type AttrView } from "../lib/atPa";
import { marksFor, pickedRole, roleName, topRoles } from "../lib/roles";
import { useTranslation } from "../i18n";
import { GK_TECHNICAL_KEYS, PLAYER_GROUPS, attributeLabel, type Group } from "../lib/groups";
import { attributeSections } from "../lib/sheet";
import { useApp } from "../lib/context";
import { useNav } from "../lib/nav";
import { formatDate } from "../lib/format";
import { formatHeight } from "../lib/height";
import { contractJobName, showContractJob, staffJobLabel } from "../lib/jobs";
import { preferredFoot } from "../lib/foot";
import { abilityBand, isTopRating, ratingBand } from "../lib/ratings";
import { SHIRT_PATH, SHIRT_VIEWBOX } from "../lib/shirt";
import { radioGroupKeyDown } from "../lib/tabs";
import { jobsByTeam, nationalTeamName, placeText } from "../lib/nationalTeams";
import { hasYouthCaps, inTraitOrder, intlText, traitGroupOf, traitLabel } from "../lib/traits";
import { injuryDetail, injuryLine, viewFacts } from "../lib/injury";
import { Badge } from "./Badge";
import { InjuryTag } from "./InjuryTag";
import { DrawerFull } from "./Drawer";
import { GenderMark } from "./GenderMark";
import { CopyButton } from "./CopyButton";
import { NoteBox } from "./NoteBox";
import { Star } from "./Star";
import { CompareButton } from "./CompareButton";
import { PersonPhoto } from "./PersonPhoto";
import { attributeDeltaMap } from "../lib/progress";
import { ReputationBars } from "./ReputationBars";
import { PositionsRolesCard } from "./RolesCard";
import { SeasonStatsView } from "./SeasonStatsView";
import { VsLeagueView } from "./VsLeagueView";
import { AttributeGroup, Fact, Money, UnverifiedBadge } from "./parts";
import { useRefreshPulse } from "../lib/useRefreshPulse";
import { PlayerValue } from "./PlayerValue";

/** Name, id, age, nation, height, club and contract: the top of any profile. */
/** Current and potential ability as two tiles under the photo (players and staff). */
export function AbilityTiles({
  ca,
  pa,
  caDelta,
  onOpenProgress,
}: {
  ca: number;
  pa: number;
  caDelta?: number;
  onOpenProgress?: () => void;
}) {
  return (
    <div className="ability-tiles-wrap">
      <div className="ability-tiles" title="Current and potential ability. Not shown in the game (only in the editor).">
        <div>
          <span className={`rated ${abilityBand(ca)}`}>{ca}</span>
          <small>CA</small>
        </div>
        <div>
          <span className={`rated ${abilityBand(pa)}`}>{pa}</span>
          <small>PA</small>
        </div>
      </div>
      {caDelta != null && caDelta !== 0 && onOpenProgress && (
        <button
          type="button"
          className={caDelta > 0 ? "prof-delta-pill up" : "prof-delta-pill down"}
          onClick={onOpenProgress}
          title="CA change since first scan in this save — click to open Progress"
        >
          {caDelta > 0 ? `↗ +${caDelta} CA` : `↘ −${Math.abs(caDelta)} CA`}
        </button>
      )}
    </div>
  );
}

/** The injuries a player has now, one line each: what, when, when he is back and fully fit, the treatment, and the
 *  Injured / Returning tag. Nothing when he is fit. */
function InjuriesFact({ injuries }: { injuries: InjuryView[] }) {
  const { t } = useTranslation("screens");
  if (injuries.length === 0) return null;
  return (
    <Fact label={injuries.length > 1 ? t("profile.injuries") : t("profile.injury")}>
      {injuries.map((i, k) => (
        <div key={k} className="injury-line" title={injuryDetail(i)}>
          {injuryLine(i)}
          <InjuryTag facts={viewFacts(i)} title={injuryDetail(i)} />
        </div>
      ))}
    </Fact>
  );
}

export function ProfileHeader({
  p,
  heightCm,
  foot,
  under,
  value,
  national,
  person,
  compareAs,
  nationalJob = false,
}: {
  p: PersonView;
  /** Has a job at a national team: without a club contract the header then leaves out its "No contract" line. */
  nationalJob?: boolean;
  /** Offers the compare tray's button beside the star, for this kind of person. */
  compareAs?: "player" | "staff";
  heightCm?: number | null;
  foot?: string | null;
  /** Shown under the photo (a player's CA and PA). */
  under?: ReactNode;
  /** The value, in the club group after the club. */
  value?: ReactNode;
  /** The national team group: squads and jobs, each team with its job beneath. Nothing when there is none. */
  national?: ReactNode;
  /** The person group, last: gender, reputation, preferred job. */
  person?: ReactNode;
}) {
  const { t } = useTranslation("screens");
  const c = p.contract;
  const nav = useNav();
  const isFull = useContext(DrawerFull);
  const clubFacts = c ? (
    <>
      <Fact label={t("profile.club")}>
        {nav.openClub && c.club_uid != null && c.club ? (
          <button
            className="link-button"
            title={`Open ${c.club}'s profile`}
            onClick={() => nav.openClub?.(c.club_uid as number)}
          >
            <Badge kind="club" uid={c.club_uid} name={c.club} className="pic-inline" />
            {c.club}
          </button>
        ) : (
          <>
            <Badge kind="club" uid={c.club_uid} name={c.club} className="pic-inline" />
            {c.club ?? "(no club)"}
          </>
        )}
        {c.division ? (
          <span className="muted">
            {" · "}
            <Badge kind="competition" uid={c.competition_uid} name={c.division} className="pic-inline" />
            {c.division}
          </span>
        ) : null}
      </Fact>
      {c.loan_from && (
        <Fact label={t("profile.onLoan")}>
          <span className="muted">{t("profile.from")} </span>
          {nav.openClub && c.loan_from_uid != null ? (
            <button
              className="link-button"
              title={`Open ${c.loan_from}'s profile`}
              onClick={() => nav.openClub?.(c.loan_from_uid as number)}
            >
              <Badge kind="club" uid={c.loan_from_uid} name={c.loan_from} className="pic-inline" />
              {c.loan_from}
            </button>
          ) : (
            c.loan_from
          )}
          {c.loan_until && (
            <>
              <span className="muted"> · {t("profile.until")} </span>
              {formatDate(c.loan_until)}
            </>
          )}
        </Fact>
      )}
      {value}
      {showContractJob(p.kind, c.job_type) && <Fact label={t("profile.job")}>{contractJobName(c.job_type) ?? `Job type ${c.job_type}`}</Fact>}
      <Fact label={t("profile.contract")}>
        {c.wage != null ? <Money pounds={c.wage} wage original={false} /> : "wage unknown"}
        <span className="muted"> · {t("profile.until")} </span>
        {formatDate(c.expires)}
      </Fact>
      {(() => {
        const statuses = [
          c.transfer_listed && { label: t("profile.transferListed"), tone: "warn" },
          c.listed_for_loan && { label: t("profile.listedForLoan"), tone: "info" },
          c.listed_by_request && { label: t("profile.listedByRequest"), tone: "warn" },
          c.not_for_sale && !value && { label: t("profile.notForSale"), tone: "warn" },
          c.release_clause_set && { label: t("profile.releaseClause"), tone: "neutral" },
        ].filter((x): x is { label: string; tone: string } => Boolean(x));
        return (
          statuses.length > 0 && (
            <Fact label={t("profile.status")}>
              <span className="status-badges">
                {statuses.map((s) => (
                  <span key={s.label} className={`badge ${s.tone}`}>
                    {s.label}
                  </span>
                ))}
              </span>
            </Fact>
          )
        );
      })()}
    </>
  ) : (
    value
  );
  const hasLeft = Boolean(c || value || !nationalJob);
  const splitFacts = isFull && hasLeft && Boolean(national || person);
  return (
    <section className="card profile-card">
      <div className="profile-side">
        <PersonPhoto uid={p.uid} name={p.name} />
        <span className="person-id" title="Game ID">ID {p.uid}</span>
        {under}
      </div>
      <div className="profile-main">
      <h2>
        {compareAs && <CompareButton uid={p.uid} name={p.name} kind={compareAs} size={18} />}
        <Star uid={p.uid} name={p.name} hotkey size={18} />
        {p.name}
        <CopyButton text={p.name} label="Copy name" />
        {c?.squad_number != null && (
          <span className="squad-shirt" title={`Squad number ${c.squad_number}`}>
            <svg viewBox={SHIRT_VIEWBOX} aria-hidden="true">
              <path d={SHIRT_PATH} />
            </svg>
            <span>{c.squad_number}</span>
          </span>
        )}
      </h2>
      <p className="chips">
        {/* the nationality opens that nation's national teams, where the app can take the user there */}
        {nav.openNation && p.nation_uid != null ? (
          <button className="link-button" title={`Open ${p.nation}'s national teams`} onClick={() => nav.openNation?.(p.nation_uid as number)}>
            <Badge kind="nation" uid={p.nation_uid} name={p.nation} className="pic-inline" />
            {p.nation ?? "Unknown nation"}
          </button>
        ) : (
          <span title={p.nation_code ?? undefined}>
            <Badge kind="nation" uid={p.nation_uid} name={p.nation} className="pic-inline" />
            {p.nation ?? "Unknown nation"}
          </span>
        )}
        <span title={`${p.age ?? "?"} years old`}>
          {p.age ?? "?"} <span className="muted">({formatDate(p.birth_date)})</span>
          <GenderMark isFemale={p.is_female} />
        </span>
        {heightCm != null && <span title={`${heightCm} cm`}>{formatHeight(heightCm)}</span>}
        {foot && <span>{foot}</span>}
        {p.kind === "player_staff" && <span>Player and staff</span>}
        {!p.name_is_unique && <span className="badge warn">another person has this name</span>}
      </p>
      {splitFacts ? (
        <div className="profile-facts-split">
          <div className="profile-facts-left">
            {!c && !nationalJob && <p className="muted">No contract.</p>}
            <dl className="facts">
              {clubFacts}
              <NoteBox uid={p.uid} name={p.name} />
            </dl>
          </div>
          <div className="profile-facts-right">
            <dl className="facts">
              {national}
              {person}
            </dl>
          </div>
        </div>
      ) : (
        <>
          {/* the facts in three groups in one list (one label column, so the values line up): the club (and its job and
              contract), the national teams, then the person, a thin line between them */}
          {/* with a national team job and no club contract the national team line says enough: no "No contract" line */}
          {!c && !nationalJob && <p className="muted">No contract.</p>}
          <dl className="facts">
            {clubFacts}
            {national && (
              <>
                {(c || value) && <div className="facts-divider" aria-hidden="true" />}
                {national}
              </>
            )}
            {person && (
              <>
                {(c || value || national) && <div className="facts-divider" aria-hidden="true" />}
                {person}
              </>
            )}
            <div className="facts-divider" aria-hidden="true" />
            <NoteBox uid={p.uid} name={p.name} />
          </dl>
        </>
      )}
      </div>
    </section>
  );
}

/** The hidden personality values as one more attribute column (no unverified badges: they are not shown in the game). */
export function PersonalityGroup({ p }: { p: PersonView }) {
  const { t } = useTranslation(["screens", "fm"]);
  if (p.personality.length === 0) return null;
  return (
    <div className="attr-group">
      <h3>{t("screens:profile.personality")}</h3>
      <ul>
        {p.personality.map((v) => (
          <li key={v.name}>
            <span className="attr-name">
              {t(`fm:personality.${v.name.toLowerCase()}`, { defaultValue: v.name[0]?.toUpperCase() + v.name.slice(1) })}
            </span>
            <span className={`attr-val ${ratingBand(v.value)}${isTopRating(v.value) ? " top" : ""}`}>{v.value}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/**
 * The player's traits (preferred moves) as one more column beside Personality and Hidden: pills (not buttons), in the
 * picker's order, each naming its group on hover; traits a manager often trains out are in the warning tone. Names that are only a guess (matched by who holds the trait, not by
 * the game's label) are dashed and say so on hover.
 */
export function TraitsGroup({ traits }: { traits: string[] }) {
  const { t } = useTranslation(["screens", "common"]);
  const { unverified } = useApp();
  return (
    <div className="attr-group traits-group">
      <h3>
        {t("screens:profile.traits")} {unverified.traits && traits.length > 0 && <UnverifiedBadge title="Read from the game's memory and matched to names by who holds each trait; not yet compared with the game's own screen" />}
      </h3>
      {traits.length === 0 ? (
        <p className="muted small">{t("common:common.none")}</p>
      ) : (
        <ul className="trait-pills">
          {inTraitOrder(traits).map((t) =>
            unverified.traitGuessed(t) ? (
              <li key={t} className="trait-pill trait-guess" title="Not yet confirmed on the game's own screen for this trait">
                {traitLabel(t)}?
              </li>
            ) : (
              <li key={t} className="trait-pill" title={traitGroupOf(t) ?? undefined}>
                {traitLabel(t)}
              </li>
            ),
          )}
        </ul>
      )}
    </div>
  );
}

/**
 * The international record as text ("207 caps, 125 goals · Yth 18 caps, 14 goals"), with an unverified badge when
 * a part it shows has not been checked against the game.
 */
function IntlRecordText({ p }: { p: PersonView }) {
  const { unverified } = useApp();
  const text = intlText(p);
  if (!text) return null;
  const unchecked = unverified.intlCaps || (hasYouthCaps(p) && unverified.youthCaps);
  return (
    <>
      {text}
      {unchecked && (
        <>
          {" "}
          <UnverifiedBadge title="Matches public records, but not yet compared with the game's own screen" />
        </>
      )}
    </>
  );
}

/** The international record on its own line, for someone in no national squad (a retired international, staff). */
export function InternationalsFact({ p }: { p: PersonView }) {
  if (!intlText(p)) return null;
  return (
    <Fact label="Internationals">
      <IntlRecordText p={p} />
    </Fact>
  );
}

/** Keys in the order of the names FM shows, like the other columns. */
const alphabetical = (keys: string[]) => [...keys].sort((a, b) => attributeLabel(a).localeCompare(attributeLabel(b)));

/**
 * The attribute columns of a profile, matching FM's in-game 3-column layout:
 * - Outfield: Technical (with Set Pieces merged alphabetically, 14) | Mental (14) | Physical (8)
 * - Goalkeeper: Goalkeeping (with Passing, First Touch, Technique, 13) | Mental (14) | Physical (8) + Set Piece (4)
 * Personality and Hidden sit cleanly in a separate row beneath the 3 in-game columns.
 */
function profileGroups(goalkeeper: boolean): { shown: Group[]; gkSetPieces: Group | null; hidden: Group[] } {
  const all = attributeSections(PLAYER_GROUPS);
  const setPieces = all.find((g) => g.title === "Set Pieces") ?? null;
  const shown = all
    .filter((g) => !g.hiddenInGame && g.title !== "Set Pieces" && g.title !== (goalkeeper ? "Technical" : "Goalkeeping"))
    .map((g) => {
      if (goalkeeper && g.title === "Goalkeeping") {
        return { ...g, keys: alphabetical([...g.keys, ...GK_TECHNICAL_KEYS]) };
      }
      if (!goalkeeper && g.title === "Technical" && setPieces) {
        return { ...g, keys: alphabetical([...g.keys, ...setPieces.keys]) };
      }
      return g;
    });
  const gk = shown.findIndex((g) => g.title === "Goalkeeping");
  if (gk > 0) shown.unshift(...shown.splice(gk, 1));
  return {
    shown,
    gkSetPieces: goalkeeper && setPieces ? { ...setPieces, title: "Set Piece" } : null,
    hidden: all.filter((g) => g.hiddenInGame),
  };
}

export function PlayerProfileView({ profile: pr }: { profile: PlayerProfile }) {
  const { unverified, dataVersion } = useApp();
  const isFull = useContext(DrawerFull);
  // ProgressView (./ProgressView) is hidden for now pending further research (see docs/backlog.md).
  const { t } = useTranslation("screens");
  const [tab, setTab] = useState<"overview" | "stats" | "league">("overview");
  // the element beside the tabs where the Versus tab puts its switches (state, so the tab re-renders once it exists)
  const [tabTools, setTabTools] = useState<HTMLDivElement | null>(null);
  const values = new Map(pr.attributes.map((a) => [a.name, a.value]));
  const shownPositions = pr.positions.filter((x) => x.value >= 10);
  const positionRatings = new Map(pr.positions.map((x) => [x.name, x.value]));
  const groups = profileGroups(pr.best_position === "GK");
  const [view, setView] = useState<AttrView>(loadAttrView);
  const pickView = (v: AttrView) => {
    setView(v);
    saveAttrView(v);
  };
  const paState = atPaState(pr);
  const hasForecast = pr.at_forecast != null && pr.at_forecast.attributes.length > 0;
  const showForecast = hasForecast && view === "forecast";
  // The switch is there for everyone the projection can speak about, including players at their ceiling (it is not
  // greyed out: with little or no room to grow the view just shows few or no changes).
  const showPa = paState !== "none" && view === "pa";
  const showProj = showForecast || showPa;
  const baseProj = showForecast ? pr.at_forecast : showPa ? pr.at_pa : null;
  // The roles card follows the same switch. The top role is selected by default per player; clicking the active role
  // stores `null` to clear highlighting, and navigating to another player resets back to their top role.
  const [pickedByUid, setPickedByUid] = useState<{ uid: number; id: string | null } | null>(null);
  const picked: string | null | undefined = pickedByUid?.uid === pr.person.uid ? pickedByUid.id : undefined;
  const setPicked = (id: string | null) => setPickedByUid({ uid: pr.person.uid, id });
  const [roleFocus, setRoleFocus] = useState(false);
  const [focusedAtPa, setFocusedAtPa] = useState<AtPa | null>(null);
  const [focusStatus, setFocusStatus] = useState<"idle" | "loading" | "error">("idle");
  const focusCache = useRef(new Map<string, AtPa | null>());

  const baseRoles = showProj ? baseProj?.roles ?? pr.roles : pr.roles;
  const baseTop = topRoles(baseRoles);
  const focusTarget = pickedRole(baseTop, picked) ?? baseTop[0] ?? null;
  const projGoal = baseProj?.target ?? pr.pa;
  const canFocusRole =
    showProj &&
    focusTarget != null &&
    (showForecast ? projGoal > pr.ca : paState === "available");

  useEffect(() => {
    if (!canFocusRole || !roleFocus || !focusTarget) {
      setFocusedAtPa(null);
      setFocusStatus("idle");
      return;
    }
    const targetArg = showForecast ? projGoal : undefined;
    const key = `${dataVersion}:${pr.person.uid}:${targetArg ?? "pa"}:${focusTarget.position}:${focusTarget.role.name}`;
    if (focusCache.current.has(key)) {
      setFocusedAtPa(focusCache.current.get(key) ?? null);
      setFocusStatus("idle");
      return;
    }
    let cancelled = false;
    setFocusedAtPa(null);
    setFocusStatus("loading");
    api
      .playerAtPaForRole(pr.person.uid, focusTarget.position, focusTarget.role.name, targetArg)
      .then((res) => {
        focusCache.current.set(key, res);
        if (!cancelled) {
          setFocusedAtPa(res);
          setFocusStatus("idle");
        }
      })
      .catch(() => {
        if (!cancelled) {
          setFocusedAtPa(null);
          setFocusStatus("error");
        }
      });
    return () => {
      cancelled = true;
    };
  }, [canFocusRole, roleFocus, showForecast, projGoal, pr.person.uid, focusTarget?.position, focusTarget?.role.name, dataVersion]);

  const activeProj = canFocusRole && roleFocus && focusedAtPa ? focusedAtPa : baseProj;
  const projLoading = canFocusRole && roleFocus && focusStatus === "loading";
  const projRefresh = useRefreshPulse([showForecast, showPa, activeProj], !projLoading);
  const projected = showProj ? projectionMap({ at_pa: activeProj }) : undefined;
  const shownRoles = showProj ? activeProj?.roles ?? pr.roles : pr.roles;
  const top = topRoles(shownRoles);
  const selected = pickedRole(top, picked);
  const selectedRole = selected?.role;
  const marks = marksFor(selectedRole);

  // Only in the Forecast/PA views, and without the number: the default view needs no flag, and a
  // pill on the Attributes card says which mode it is in once the switch has scrolled out of sight.
  const tag = showProj ? (
    <span
      className="badge card-tag pa"
      title={
        canFocusRole && roleFocus
          ? "Targeted role-training estimate (focused on the selected role)"
          : showForecast
            ? "Expected attributes in 3 years"
            : "Potential ability"
      }
    >
      {showForecast
        ? canFocusRole && roleFocus
          ? "3Y · est."
          : "3Y"
        : canFocusRole && roleFocus
          ? "PA · est."
          : "PA"}
    </span>
  ) : null;

  return (
    <>
      <ProfileHeader
        p={pr.person}
        compareAs="player"
        nationalJob={pr.national_jobs.length > 0}
        heightCm={pr.height_cm}
        foot={preferredFoot(pr.left_foot, pr.right_foot)}
        under={
          <AbilityTiles ca={pr.ca} pa={pr.pa} />
        }
        value={
            <Fact label={t("profile.value")}>
              {pr.person.contract?.not_for_sale ? (
                // the game gives no value: the same figure as every list, with "estimate" after it
                <PlayerValue value={pr.value} estimate={pr.value_estimate} ca={pr.ca} notForSale note />
              ) : pr.value != null ? (
                <Money pounds={pr.value} original={false} />
              ) : (
                "not set"
              )}
            </Fact>
        }
        national={
          pr.national_teams.length + pr.national_jobs.length > 0 || intlText(pr.person) ? (
            <>
              <NationalTeamsFact places={pr.national_teams} p={pr.person} />
              {pr.national_teams.length === 0 && <InternationalsFact p={pr.person} />}
              <NationalJobsFact jobs={pr.national_jobs} />
            </>
          ) : undefined
        }
        person={
          <>
            <InjuriesFact injuries={pr.injuries} />
            <Fact label={t("profile.reputation")}>
              <ReputationBars home={pr.home_reputation} current={pr.current_reputation} world={pr.world_reputation} />
            </Fact>
            {pr.forecast && <PeakForecastFact forecast={pr.forecast} pa={pr.pa} />}
          </>
        }
      />

      <div className="prof-tabs-row">
      <div className="prof-tabs" role="tablist" aria-label="Player profile sections" onKeyDown={radioGroupKeyDown}>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "overview"}
          tabIndex={tab === "overview" ? 0 : -1}
          className={tab === "overview" ? "prof-tab on" : "prof-tab"}
          onClick={() => setTab("overview")}
        >
          {t("profile.overview")}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "stats"}
          tabIndex={tab === "stats" ? 0 : -1}
          className={tab === "stats" ? "prof-tab on" : "prof-tab"}
          onClick={() => setTab("stats")}
        >
          {t("profile.stats")}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === "league"}
          tabIndex={tab === "league" ? 0 : -1}
          className={tab === "league" ? "prof-tab on" : "prof-tab"}
          onClick={() => setTab("league")}
        >
          {t("profile.versus")}
        </button>
      </div>
      {/* the Versus tab puts its switches here, beside the tabs */}
      <div className="prof-tabs-tools" ref={setTabTools} />
      </div>

      {tab === "stats" ? (
        <div className="ss-view">
          <SeasonStatsView lines={pr.season_stats} bestPosition={pr.best_position} />
        </div>
      ) : tab === "league" ? (
        <VsLeagueView uid={pr.person.uid} playerName={pr.person.name} toolsSlot={tabTools} />
      ) : (
        <div className={isFull ? "prof-overview-full" : undefined}>
          <PositionsRolesCard
            ratings={positionRatings}
            best={pr.best_position}
            positions={shownPositions}
            viewSwitch={
              (hasForecast || paState !== "none") && (
                <span className="seg" role="radiogroup" aria-label="Show attributes and roles at" onKeyDown={radioGroupKeyDown}>
                  <button type="button" role="radio" aria-checked={!showProj} tabIndex={!showProj ? 0 : -1} aria-label={`Current ability ${pr.ca}`} title={CA_TITLE} className={!showProj ? "on" : undefined} onClick={() => pickView("now")}>
                    CA {pr.ca}
                  </button>
                  {hasForecast && pr.at_forecast && (
                    <button type="button" role="radio" aria-checked={showForecast} tabIndex={showForecast ? 0 : -1} aria-label={`3-year forecast ${pr.at_forecast.target}`} title={forecastTitle(pr)} className={showForecast ? "on" : undefined} onClick={() => pickView("forecast")}>
                      Forecast {pr.at_forecast.target}
                    </button>
                  )}
                  {paState !== "none" && (
                    <button type="button" role="radio" aria-checked={showPa} tabIndex={showPa ? 0 : -1} aria-label={`Potential ability ${pr.pa}`} title={paTitle(pr)} className={showPa ? "on" : undefined} onClick={() => pickView("pa")}>
                      PA {pr.pa}
                    </button>
                  )}
                </span>
              )
            }
            top={shownRoles ? top : []}
            now={showProj ? pr.roles : null}
            selected={selected?.id}
            onSelect={setPicked}
            refresh={projRefresh}
            updating={projLoading}
          />

      <section className="card" data-card-refresh={projRefresh}>
        <div className="card-title">
          <h2>{t("profile.attributes")}</h2>
          <span className="title-right">
            {selectedRole && (
              <span className="mark-legend small">
                <span className="muted">{roleName(selectedRole.name)} ({selected?.position}):</span> <i className="mark-key">{t("profile.keyAttr")}</i>{" "}
                <i className="mark-preferable">{t("profile.preferableAttr")}</i>
                {selectedRole.unnecessary.length > 0 && (
                  <>
                    {" "}
                    <i className="mark-unnecessary" title="Not shown in the game; they count against the role">{t("profile.countsAgainst")}</i>
                  </>
                )}
              </span>
            )}
            {canFocusRole && focusTarget && (
              <span className="seg" role="radiogroup" aria-label={showForecast ? "3-year forecast projection style" : "PA projection style"} onKeyDown={radioGroupKeyDown}>
                <button
                  type="button"
                  role="radio"
                  aria-checked={!roleFocus}
                  tabIndex={!roleFocus ? 0 : -1}
                  className={!roleFocus ? "on" : undefined}
                  title={`Balanced growth for their position (${baseProj?.position ?? focusTarget.position}).`}
                  onClick={() => setRoleFocus(false)}
                >
                  {t("profile.typical")}
                </button>
                <button
                  type="button"
                  role="radio"
                  aria-checked={roleFocus}
                  tabIndex={roleFocus ? 0 : -1}
                  className={roleFocus ? "on" : undefined}
                  title={
                    focusStatus === "error"
                      ? `Could not load role-focused projection for ${focusTarget.role.name}; showing Typical instead.`
                      : `Targeted growth for ${focusTarget.role.name} (${focusTarget.position}). Pick any role above to switch.`
                  }
                  onClick={() => {
                    if (picked == null) setPicked(focusTarget.id);
                    setRoleFocus(true);
                  }}
                >
                  {roleFocus && focusStatus === "loading" ? "Role focus…" : "Role focus"}
                </button>
              </span>
            )}
            {roleFocus && focusStatus === "error" && (
              <span className="muted small" role="status">
                Role focus unavailable (showing Typical)
              </span>
            )}
            {tag}
          </span>
        </div>
        <div
          className="attr-groups attr-groups-fm data-updating-target"
          data-refresh={projRefresh}
          data-updating={projLoading ? "true" : undefined}
        >
          {groups.shown.map((g) => (
            <div key={g.title} className="attr-col-stack">
              <AttributeGroup
                group={g}
                values={values}
                isUnverified={(k) => unverified.playerAttribute(k)}
                projected={projected}
                projectedMode={showForecast ? "forecast" : "pa"}
                deltas={attributeDeltaMap(pr.attribute_history)}
                marks={marks}
              />
              {g.title === "Physical" && groups.gkSetPieces && (
                <AttributeGroup
                  group={groups.gkSetPieces}
                  values={values}
                  isUnverified={(k) => unverified.playerAttribute(k)}
                  projected={projected}
                  projectedMode={showForecast ? "forecast" : "pa"}
                  marks={marks}
                />
              )}
            </div>
          ))}
        </div>
        {(pr.person.personality.length > 0 || groups.hidden.length > 0 || pr.traits.length > 0) && (
          <div className="attr-groups attr-groups-hidden">
            <PersonalityGroup p={pr.person} />
            {groups.hidden.map((g) => (
              <AttributeGroup key={g.title} group={g} values={values} isUnverified={(k) => unverified.playerAttribute(k)} />
            ))}
            <TraitsGroup traits={pr.traits} />
          </div>
        )}
      </section>
        </div>
      )}
    </>
  );
}

/** Realistic career peak CA forecast for young players with room to grow. */
function PeakForecastFact({ forecast: f, pa }: { forecast: PeakForecast; pa: number }) {
  const { t } = useTranslation("screens");
  const clubNote =
    f.at_my_club != null && f.my_club_name
      ? ` At ${f.my_club_name}, ~${f.at_my_club} assumes good development (75th percentile with regular minutes and mentoring at your facilities).`
      : "";
  const tip = `10-season FM27 growth forecast: median career peak around age ${f.peak_age} (${f.low}–${f.high} is the 10th–90th percentile range) and ${f.chance_pa}% chance to reach within 5 of PA ${pa}, based on age, headroom, personality and club facilities.${clubNote} Not a guarantee.`;
  return (
    <Fact label={t("profile.peakForecast")}>
      <span title={tip}>
        <span className={`rated ${abilityBand(f.expected)}`}>~{f.expected}</span>{" "}
        <span className="muted">
          ({f.low}–{f.high}) · {f.chance_pa}% to reach PA
          {f.at_my_club != null && f.my_club_name ? ` · ~${f.at_my_club} at ${f.my_club_name}` : ""}
        </span>
      </span>
    </Fact>
  );
}

/**
 * The national teams whose squads list him; each opens that nation's teams where the app can take the user there.
 * His caps and goals follow on the same line.
 */
function NationalTeamsFact({ places, p: person }: { places: NationalPlace[]; p: PersonView }) {
  const { t } = useTranslation("screens");
  const nav = useNav();
  if (places.length === 0) return null;
  return (
    <Fact label={places.length === 1 ? t("profile.nationalTeam") : t("profile.nationalTeams")}>
      {places.map((p, i) => (
        <span key={`${p.nation_uid}-${p.team_type}-${p.is_women}`}>
          {i > 0 && ", "}
          {nav.openNation ? (
            <button className="link-button" title={`Open ${p.nation}'s national teams`} onClick={() => nav.openNation?.(p.nation_uid)}>
              <Badge kind="nation" uid={p.nation_uid} name={p.nation} className="pic-inline" />
              {placeText(p)}
            </button>
          ) : (
            <>
              <Badge kind="nation" uid={p.nation_uid} name={p.nation} className="pic-inline" />
              {placeText(p)}
            </>
          )}
        </span>
      ))}
      {intlText(person) && (
        <span className="muted intl-caps">
          {" · "}
          <IntlRecordText p={person} />
        </span>
      )}
    </Fact>
  );
}

/** The national team jobs a person holds ("England U21, Head Coach"); each opens that nation's teams. */
export function NationalJobsFact({ jobs }: { jobs: NationalJob[] }) {
  const { t } = useTranslation("screens");
  const nav = useNav();
  // a line for the team and a line for the job, per team (two jobs at one team share the team line)
  return (
    <>
      {jobsByTeam(jobs).map((item) => (
        <Fragment key={`${item.nation_uid}-${item.team_type}-${item.is_women}`}>
          <Fact label={t("profile.nationalTeam")}>
            {nav.openNation ? (
              <button className="link-button" title={`Open ${item.nation}'s national teams`} onClick={() => nav.openNation?.(item.nation_uid)}>
                <Badge kind="nation" uid={item.nation_uid} name={item.nation} className="pic-inline" />
                {nationalTeamName(item.nation, item)}
              </button>
            ) : (
              <>
                <Badge kind="nation" uid={item.nation_uid} name={item.nation} className="pic-inline" />
                {nationalTeamName(item.nation, item)}
              </>
            )}
          </Fact>
          <Fact label={t("profile.job")}>{item.jobs.map((j) => staffJobLabel(j)).join(", ")}</Fact>
        </Fragment>
      ))}
    </>
  );
}
