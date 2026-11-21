import { useState } from "react";
import type { ProjectedValue, StaffProfile } from "../bindings";
import { CA_TITLE, MIN_HEADROOM, loadAttrView, saveAttrView, type AttrView } from "../lib/atPa";
import { STAFF_GROUPS } from "../lib/groups";
import { useApp } from "../lib/context";
import { preferredJobName } from "../lib/jobs";
import { AttributeGroup, Fact } from "./parts";
import { AbilityTiles, NationalJobsFact, PersonalityGroup, ProfileHeader } from "./PlayerProfileView";
import { ReputationBars } from "./ReputationBars";

export function StaffProfileView({ profile: sp }: { profile: StaffProfile }) {
  const { unverified } = useApp();
  const values = new Map(sp.attributes.map((a) => [a.name, a.value]));
  const [view, setView] = useState<AttrView>(loadAttrView);
  const pickView = (v: AttrView) => {
    setView(v);
    saveAttrView(v);
  };
  const hasModel = sp.pa - sp.ca >= MIN_HEADROOM && (sp.at_pa?.length ?? 0) > 0;
  const showPa = hasModel && view === "pa";
  const projected: Map<string, ProjectedValue> | undefined = showPa
    ? new Map((sp.at_pa ?? []).map((p) => [p.name, p]))
    : undefined;
  // Coaching, Mental, Knowledge, then Personality in Scouting's place, Medical, Scouting, and the hidden ones last
  const group = (title: string) => STAFF_GROUPS.filter((g) => g.title === title);
  const before = ["Coaching", "Mental", "Knowledge"].flatMap(group);
  const after = ["Medical", "Scouting"].flatMap(group);
  const hidden = STAFF_GROUPS.filter((g) => g.hiddenInGame);
  const jobLabel = preferredJobName(sp.preferred_job);
  const paTooltip = jobLabel
    ? `Potential ability: projected as ${jobLabel}.`
    : "Potential ability.";
  return (
    <>
      <ProfileHeader
        p={sp.person}
        compareAs="staff"
        nationalJob={sp.national_jobs.length > 0}
        under={<AbilityTiles ca={sp.ca} pa={sp.pa} />}
        national={sp.national_jobs.length > 0 ? <NationalJobsFact jobs={sp.national_jobs} /> : undefined}
        person={
          <>
            <Fact label="Reputation">
              <ReputationBars home={sp.home_reputation} current={sp.current_reputation} world={sp.world_reputation} />
            </Fact>
            <Fact label="Preferred job">{jobLabel ?? "none"}</Fact>
          </>
        }
      />

      <section className="card">
        <div className="card-title">
          <h2>Attributes</h2>
          <span className="title-right">
            {hasModel && (
              <span className="seg" role="radiogroup" aria-label="Show attributes at">
                <button role="radio" aria-checked={!showPa} aria-label={`Current ability ${sp.ca}`} title={CA_TITLE} className={!showPa ? "on" : undefined} onClick={() => pickView("now")}>
                  CA {sp.ca}
                </button>
                <button role="radio" aria-checked={showPa} aria-label={`Potential ability ${sp.pa}`} title={paTooltip} className={showPa ? "on" : undefined} onClick={() => pickView("pa")}>
                  PA {sp.pa}
                </button>
              </span>
            )}
          </span>
        </div>
        <div className="attr-groups">
          {before.map((g) => (
            <AttributeGroup key={g.title} group={g} values={values} projected={projected} isUnverified={(k) => unverified.staffAttribute(k)} />
          ))}
          <PersonalityGroup p={sp.person} />
          {[...after, ...hidden].map((g) => (
            <AttributeGroup key={g.title} group={g} values={values} projected={projected} isUnverified={(k) => unverified.staffAttribute(k)} />
          ))}
        </div>
      </section>
    </>
  );
}
