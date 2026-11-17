import { useState, type ReactNode } from "react";
import type { PersonView, PlayerProfile } from "../bindings";
import { CA_TITLE, atPaState, loadAttrView, paTitle, projectionMap, saveAttrView, type AttrView } from "../lib/atPa";
import { marksFor, pickedRole, rolesFor, topRoles } from "../lib/roles";
import { GK_TECHNICAL_KEYS, PLAYER_GROUPS, attributeLabel, type Group } from "../lib/groups";
import { attributeSections } from "../lib/sheet";
import { useApp } from "../lib/context";
import { useNav } from "../lib/nav";
import { formatDate } from "../lib/format";
import { contractJobName, showContractJob } from "../lib/jobs";
import { preferredFoot } from "../lib/foot";
import { abilityBand, isTopRating, ratingBand } from "../lib/ratings";
import { SHIRT_PATH, SHIRT_VIEWBOX } from "../lib/shirt";
import { Badge } from "./Badge";
import { CopyButton } from "./CopyButton";
import { NoteBox } from "./NoteBox";
import { Star } from "./Star";
import { CompareButton } from "./CompareButton";
import { PersonPhoto } from "./PersonPhoto";
import { PositionList } from "./PositionList";
import { PositionRatings } from "./PositionRatings";
import { ReputationBars } from "./ReputationBars";
import { RolesCard } from "./RolesCard";
import { AttributeGroup, Fact, Money, UnverifiedBadge } from "./parts";

/** Name, id, age, nation, height, club and contract: the top of any profile. */
/** Current and potential ability as two tiles under the photo (players and staff). */
export function AbilityTiles({ ca, pa }: { ca: number; pa: number }) {
  return (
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
  );
}

export function ProfileHeader({
  p,
  heightCm,
  foot,
  under,
  value,
  extra,
  afterExtra,
  compareAs,
}: {
  p: PersonView;
  /** Offers the compare tray's button beside the star, for this kind of person. */
  compareAs?: "player" | "staff";
  heightCm?: number | null;
  foot?: string | null;
  /** Shown under the photo (a player's CA and PA). */
  under?: ReactNode;
  /** The value, shown above the contract. */
  value?: ReactNode;
  /** More facts (reputation), after the contract. */
  extra?: ReactNode;
  /** Shown after `extra` in place of the contract job (the staff profile puts the job before the reputation). */
  afterExtra?: ReactNode;
}) {
  const c = p.contract;
  const nav = useNav();
  return (
    <section className="card profile-card">
      <div className="profile-side">
        <PersonPhoto uid={p.uid} name={p.name} />
        {under}
      </div>
      <div className="profile-main">
      <h2>
        <Star uid={p.uid} name={p.name} hotkey size={18} />
        {compareAs && <CompareButton uid={p.uid} name={p.name} kind={compareAs} size={18} />}
        {p.name}
        <CopyButton text={p.name} label="Copy name" /> <span className="person-id">ID {p.uid}</span>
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
        <span title={p.nation_code ?? undefined}>
          <Badge kind="nation" uid={p.nation_uid} name={p.nation} className="pic-inline" />
          {p.nation ?? "Unknown nation"}
        </span>
        <span title={`${p.age ?? "?"} years old`}>
          {p.age ?? "?"} <span className="muted">({formatDate(p.birth_date)})</span>
        </span>
        {heightCm != null && <span>{heightCm} cm</span>}
        {foot && <span>{foot}</span>}
        {p.kind === "player_staff" && <span>Player and staff</span>}
        {!p.name_is_unique && <span className="badge warn">another person has this name</span>}
      </p>
      {c ? (
        <dl className="facts">
          <Fact label="Club">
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
          {value}
          <Fact label="Contract">
            {c.wage != null ? <Money pounds={c.wage} wage original={false} /> : "wage unknown"}
            <span className="muted"> · until </span>
            {formatDate(c.expires)}
          </Fact>
          {extra}
          {/* the contract job, unless the caller places it itself (the staff profile does) */}
          {afterExtra !== undefined
            ? afterExtra
            : showContractJob(p.kind, c.job_type) && (
                <Fact label="Job">{contractJobName(c.job_type) ?? `Job type ${c.job_type}`}</Fact>
              )}
          {(c.transfer_listed || c.listed_for_loan || c.listed_by_request || c.not_for_sale || c.release_clause_set) && (
            <Fact label="Status">
              {[
                c.transfer_listed && "transfer listed",
                c.listed_for_loan && "listed for loan",
                c.listed_by_request && "listed at own request",
                c.not_for_sale && "not for sale",
                c.release_clause_set && "release clause",
              ]
                .filter(Boolean)
                .join(", ")}
            </Fact>
          )}
        </dl>
      ) : (
        <>
          <p className="muted">No contract.</p>
          {(value || extra || afterExtra) && (
            <dl className="facts">
              {value}
              {extra}
              {afterExtra}
            </dl>
          )}
        </>
      )}
      <NoteBox uid={p.uid} name={p.name} />
      </div>
    </section>
  );
}

/** The hidden personality values as one more attribute column (no unverified badges: they are not shown in the game). */
export function PersonalityGroup({ p }: { p: PersonView }) {
  if (p.personality.length === 0) return null;
  return (
    <div className="attr-group">
      <h3>Personality</h3>
      <ul>
        {p.personality.map((v) => (
          <li key={v.name}>
            <span className="attr-name">{v.name[0]?.toUpperCase() + v.name.slice(1)}</span>
            <span className={`attr-val ${ratingBand(v.value)}${isTopRating(v.value) ? " top" : ""}`}>{v.value}</span>
          </li>
        ))}
      </ul>
    </div>
  );
}


/** Keys in the order of the names FM shows, like the other columns. */
const alphabetical = (keys: string[]) => [...keys].sort((a, b) => attributeLabel(a).localeCompare(attributeLabel(b)));

/**
 * The attribute columns of a profile. Set pieces get their own column, after Mental. A goalkeeper's Goalkeeping
 * column takes Technical's place, with passing, first touch and technique added; for everyone else it is left out. Personality takes the hidden group's place in the
 * grid, and the hidden group follows it, on the right.
 */
function profileGroups(goalkeeper: boolean): { shown: Group[]; hidden: Group[] } {
  const all = attributeSections(PLAYER_GROUPS).map((g) => (g.title === "Set Pieces" ? { ...g, title: "Set Piece" } : g));
  const shown = all
    .filter((g) => !g.hiddenInGame && g.title !== (goalkeeper ? "Technical" : "Goalkeeping"))
    .map((g) => (goalkeeper && g.title === "Goalkeeping" ? { ...g, keys: alphabetical([...g.keys, ...GK_TECHNICAL_KEYS]) } : g));
  const gk = shown.findIndex((g) => g.title === "Goalkeeping");
  if (gk > 0) shown.unshift(...shown.splice(gk, 1));
  const sp = shown.findIndex((g) => g.title === "Set Piece");
  const mental = shown.findIndex((g) => g.title === "Mental");
  if (sp >= 0 && mental >= 0) [shown[sp], shown[mental]] = [shown[mental], shown[sp]];
  return { shown, hidden: all.filter((g) => g.hiddenInGame) };
}

export function PlayerProfileView({ profile: pr }: { profile: PlayerProfile }) {
  const { unverified } = useApp();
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
  // The switch is there for everyone the projection can speak about, including players at their ceiling (it is not
  // greyed out: with little or no room to grow the view just shows few or no changes).
  const showPa = paState !== "none" && view === "pa";
  const projected = showPa ? projectionMap(pr) : undefined;
  // Only in the PA view, and without the number (it is in the header tile): the default view needs no flag, and a PA
  // pill on each card says which mode they are in once the switch has scrolled out of sight.
  const tag = showPa ? (
    <span className="badge card-tag pa" title="Potential ability">
      PA
    </span>
  ) : null;
  // The roles card follows the same switch. The picked role belongs to one list: a pick that is not shown (another
  // profile was opened, or the At PA list differs) means no highlight.
  const [picked, setPicked] = useState<string | null>(null);
  const shownRoles = rolesFor(pr, showPa);
  const top = topRoles(shownRoles);
  const selected = pickedRole(top, picked);
  const selectedRole = selected?.role;
  const marks = marksFor(selectedRole);

  return (
    <>
      <ProfileHeader
        p={pr.person}
        compareAs="player"
        heightCm={pr.height_cm}
        foot={preferredFoot(pr.left_foot, pr.right_foot)}
        under={<AbilityTiles ca={pr.ca} pa={pr.pa} />}
        value={
            <Fact label="Value">
              {pr.person.contract?.not_for_sale ? (
                "Not for sale"
              ) : pr.value != null ? (
                <Money pounds={pr.value} original={false} />
              ) : (
                "not set"
              )}{" "}
              {unverified.playerValue && <UnverifiedBadge title="FM shows only a value range, so this cannot be compared exactly" />}
            </Fact>
        }
        extra={
          <Fact label="Reputation">
            <ReputationBars home={pr.home_reputation} current={pr.current_reputation} world={pr.world_reputation} />
          </Fact>
        }
      />

      <section className="card">
        <h2>Positions</h2>
        <div className="positions-body">
          <PositionRatings ratings={positionRatings} best={pr.best_position} />
          <PositionList positions={shownPositions} best={pr.best_position} />
        </div>
      </section>

      {paState !== "none" && (
        <div className="view-bar">
          <span className="seg" role="radiogroup" aria-label="Show his attributes and roles at">
            <button role="radio" aria-checked={!showPa} aria-label={`Current ability ${pr.ca}`} title={CA_TITLE} className={!showPa ? "on" : undefined} onClick={() => pickView("now")}>
              CA {pr.ca}
            </button>
            <button role="radio" aria-checked={showPa} aria-label={`Potential ability ${pr.pa}`} title={paTitle(pr)} className={showPa ? "on" : undefined} onClick={() => pickView("pa")}>
              PA {pr.pa}
            </button>
          </span>
        </div>
      )}

      {shownRoles && top.length > 0 && (
        <RolesCard
          tag={tag}
          top={top}
          now={showPa ? pr.roles : null}
          selected={selected?.id}
          onSelect={setPicked}
        />
      )}

      <section className="card">
        <div className="card-title">
          <h2>Attributes</h2>
          <span className="title-right">
            {selectedRole && (
              <span className="mark-legend small">
                <span className="muted">{selectedRole.name} ({selected?.position}):</span> <i className="mark-key">key</i>{" "}
                <i className="mark-preferable">preferable</i>
                {selectedRole.unnecessary.length > 0 && (
                  <>
                    {" "}
                    <i className="mark-unnecessary" title="Not shown in the game; they count against the role">counts against</i>
                  </>
                )}
              </span>
            )}
            {tag}
          </span>
        </div>
        <div className="attr-groups">
          {groups.shown.map((g) => (
            <AttributeGroup key={g.title} group={g} values={values} isUnverified={(k) => unverified.playerAttribute(k)} projected={projected} marks={marks} />
          ))}
          <PersonalityGroup p={pr.person} />
          {groups.hidden.map((g) => (
            <AttributeGroup key={g.title} group={g} values={values} isUnverified={(k) => unverified.playerAttribute(k)} marks={marks} />
          ))}
        </div>
      </section>
    </>
  );
}
