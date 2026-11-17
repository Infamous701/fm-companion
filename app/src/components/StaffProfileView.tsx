import type { StaffProfile } from "../bindings";
import { STAFF_GROUPS } from "../lib/groups";
import { useApp } from "../lib/context";
import { contractJobName, preferredJobName, showContractJob } from "../lib/jobs";
import { AttributeGroup, Fact } from "./parts";
import { AbilityTiles, PersonalityGroup, ProfileHeader } from "./PlayerProfileView";
import { ReputationBars } from "./ReputationBars";

export function StaffProfileView({ profile: sp }: { profile: StaffProfile }) {
  const { unverified } = useApp();
  const values = new Map(sp.attributes.map((a) => [a.name, a.value]));
  // Coaching, Mental, Knowledge, then Personality in Scouting's place, Medical, Scouting, and the hidden ones last
  const group = (title: string) => STAFF_GROUPS.filter((g) => g.title === title);
  const before = ["Coaching", "Mental", "Knowledge"].flatMap(group);
  const after = ["Medical", "Scouting"].flatMap(group);
  const hidden = STAFF_GROUPS.filter((g) => g.hiddenInGame);
  // the contract job comes before the reputation, the preferred job after it
  const contract = sp.person.contract;
  const job = contract && showContractJob(sp.person.kind, contract.job_type) ? contractJobName(contract.job_type) ?? `Job type ${contract.job_type}` : null;

  return (
    <>
      <ProfileHeader
        p={sp.person}
        compareAs="staff"
        under={<AbilityTiles ca={sp.ca} pa={sp.pa} />}
        extra={
          <>
            <Fact label="Gender">{sp.person.is_female ? "Female" : "Male"}</Fact>
            {job && <Fact label="Job">{job}</Fact>}
            <Fact label="Reputation">
              <ReputationBars home={sp.home_reputation} current={sp.current_reputation} world={sp.world_reputation} />
            </Fact>
          </>
        }
        afterExtra={<Fact label="Preferred job">{preferredJobName(sp.preferred_job) ?? "none"}</Fact>}
      />

      <section className="card">
        <h2>Attributes</h2>
        <div className="attr-groups">
          {before.map((g) => (
            <AttributeGroup key={g.title} group={g} values={values} isUnverified={(k) => unverified.staffAttribute(k)} />
          ))}
          <PersonalityGroup p={sp.person} />
          {[...after, ...hidden].map((g) => (
            <AttributeGroup key={g.title} group={g} values={values} isUnverified={(k) => unverified.staffAttribute(k)} />
          ))}
        </div>
      </section>
    </>
  );
}
