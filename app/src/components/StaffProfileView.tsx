import type { StaffProfile } from "../bindings";
import { STAFF_GROUPS } from "../lib/groups";
import { useApp } from "../lib/context";
import { preferredJobName } from "../lib/jobs";
import { abilityBand } from "../lib/ratings";
import { AttributeGroup, Fact } from "./parts";
import { Personality, ProfileHeader } from "./PlayerProfileView";
import { ReputationBars } from "./ReputationBars";

export function StaffProfileView({ profile: sp }: { profile: StaffProfile }) {
  const { unverified } = useApp();
  const values = new Map(sp.attributes.map((a) => [a.name, a.value]));

  return (
    <>
      <ProfileHeader p={sp.person} />

      <section className="card">
        <h2>Ability and job</h2>
        <dl className="facts">
          <Fact label="Current / potential ability">
            <span className={`rated ${abilityBand(sp.ca)}`}>{sp.ca}</span> /{" "}
            <span className={`rated ${abilityBand(sp.pa)}`}>{sp.pa}</span>{" "}
            <span className="muted small">not shown in the game</span>
          </Fact>
          <Fact label="Reputation">
            <ReputationBars home={sp.home_reputation} current={sp.current_reputation} world={sp.world_reputation} />
          </Fact>
          <Fact label="Preferred job (index)">
            {sp.preferred_job ?? "none"}
            {preferredJobName(sp.preferred_job) ? ` (${preferredJobName(sp.preferred_job)})` : ""}{" "}
            <span className="muted small">only Scout and Assistant Manager have been matched to a name in FM</span>
          </Fact>
        </dl>
      </section>

      <section className="card">
        <h2>Attributes</h2>
        <p className="muted small">
          Grouped like FM's staff profile tabs (Coaching, Scouting, Medical, with Mental and Knowledge). Adaptability, which
          FM shows under Mental, is in Personality below.
        </p>
        <div className="attr-groups">
          {STAFF_GROUPS.map((g) => (
            <AttributeGroup key={g.title} group={g} values={values} isUnverified={(k) => unverified.staffAttribute(k)} />
          ))}
        </div>
      </section>

      <Personality p={sp.person} />
    </>
  );
}
