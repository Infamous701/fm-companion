import type { PersonView, PlayerProfile } from "../bindings";
import { PLAYER_GROUPS } from "../lib/groups";
import { useApp } from "../lib/context";
import { formatDate } from "../lib/format";
import { contractJobName } from "../lib/jobs";
import { isTopRating, ratingBand } from "../lib/ratings";
import { AttributeGroup, Fact, Money, UnverifiedBadge } from "./parts";

/** Name, id, age, nation, club and contract: the top of any profile. */
export function ProfileHeader({ p }: { p: PersonView }) {
  const c = p.contract;
  return (
    <section className="card">
      <h2>
        {p.name} <span className="muted">· ID {p.uid}</span>
      </h2>
      <p className="chips">
        <span>{p.is_female ? "Female" : "Male"}</span>
        <span>
          {p.age ?? "?"} years old <span className="muted">(born {formatDate(p.birth_date)})</span>
        </span>
        <span>
          {p.nation ?? "Unknown nation"}
          {p.nation_code ? ` (${p.nation_code})` : ""}
        </span>
        {p.kind === "player_staff" && <span>Player and staff</span>}
        {!p.name_is_unique && <span className="badge warn">another person has this name</span>}
      </p>
      {c ? (
        <dl className="facts">
          <Fact label="Club">
            {c.club ?? "(no club)"}
            {c.division ? <span className="muted"> · {c.division}</span> : null}
          </Fact>
          <Fact label="Wage">{c.wage != null ? <Money pounds={c.wage} wage /> : "unknown"}</Fact>
          <Fact label="Contract expires">{formatDate(c.expires)}</Fact>
          {c.squad_number != null && <Fact label="Squad number">{c.squad_number}</Fact>}
          <Fact label="Contract job type">{c.job_type ?? "unknown"}{contractJobName(c.job_type) ? ` (${contractJobName(c.job_type)})` : ""}</Fact>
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
        <p className="muted">No contract.</p>
      )}
    </section>
  );
}

export function Personality({ p }: { p: PersonView }) {
  const { unverified } = useApp();
  if (p.personality.length === 0) return null;
  return (
    <section className="card">
      <h2>Personality</h2>
      <p className="muted small">Hidden in the game, except Adaptability on a staff profile.</p>
      <ul className="personality">
        {p.personality.map((v) => (
          <li key={v.name}>
            <span className="attr-name">{v.name[0]?.toUpperCase() + v.name.slice(1)}</span>
            <span className="attr-val">{v.value}</span>
            {unverified.personality(v.name) && <UnverifiedBadge />}
          </li>
        ))}
      </ul>
    </section>
  );
}

export function PlayerProfileView({ profile: pr }: { profile: PlayerProfile }) {
  const { unverified } = useApp();
  const values = new Map(pr.attributes.map((a) => [a.name, a.value]));
  const shownPositions = pr.positions.filter((x) => x.value >= 10);

  return (
    <>
      <ProfileHeader p={pr.person} />

      <section className="card">
        <h2>Ability and condition</h2>
        <dl className="facts">
          <Fact label="Current / potential ability">
            {pr.ca} / {pr.pa} <span className="muted small">not shown in the game (only in the editor)</span>
          </Fact>
          <Fact label="Reputation">
            home {pr.home_reputation ?? "?"} · current {pr.current_reputation ?? "?"} · world {pr.world_reputation ?? "?"}
          </Fact>
          <Fact label="Height">{pr.height_cm != null ? `${pr.height_cm} cm` : "unknown"}</Fact>
          <Fact label="Best position">{pr.best_position ?? "unknown"}</Fact>
          <Fact label="Value">
            {pr.person.contract?.not_for_sale ? (
              "Not for sale"
            ) : pr.value != null ? (
              <Money pounds={pr.value} />
            ) : (
              "not set"
            )}{" "}
            {unverified.playerValue && <UnverifiedBadge title="FM shows only a value range, so this cannot be compared exactly" />}
          </Fact>
          <Fact label="Morale">
            {pr.morale ?? "unknown"} {unverified.playerMorale && <UnverifiedBadge />}
          </Fact>
        </dl>
      </section>

      <section className="card">
        <h2>Positions</h2>
        <p className="chips">
          {shownPositions.length === 0 ? (
            <span className="muted">none rated 10 or more</span>
          ) : (
            shownPositions.map((x) => (
              <span key={x.name}>
                {x.name} <strong className={`rated ${ratingBand(x.value)}${isTopRating(x.value) ? " top" : ""}`}>{x.value}</strong>
              </span>
            ))
          )}
        </p>
      </section>

      <section className="card">
        <h2>Attributes</h2>
        <div className="attr-groups">
          {PLAYER_GROUPS.map((g) => (
            <AttributeGroup key={g.title} group={g} values={values} isUnverified={(k) => unverified.playerAttribute(k)} />
          ))}
        </div>
      </section>

      <Personality p={pr.person} />
    </>
  );
}
