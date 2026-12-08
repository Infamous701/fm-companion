import { useState } from "react";
import type { ProjectedValue, StaffProfile } from "../bindings";
import { CA_TITLE, MIN_HEADROOM, loadAttrView, saveAttrView, type AttrView } from "../lib/atPa";
import { STAFF_GROUPS } from "../lib/groups";
import { radioGroupKeyDown } from "../lib/tabs";
import { useApp } from "../lib/context";
import { preferredJobName } from "../lib/jobs";
import { filterJobsByMode, jobMarksFor, jobsFor, pickedJob, topJobs, willingnessMap, type JobListMode } from "../lib/staffJobs";
import { AttributeGroup, Fact } from "./parts";
import { AbilityTiles, InternationalsFact, NationalJobsFact, PersonalityGroup, ProfileHeader } from "./PlayerProfileView";
import { intlText } from "../lib/traits";
import { ReputationBars } from "./ReputationBars";
import { StaffJobsCard } from "./StaffJobsCard";
import { useRefreshPulse } from "../lib/useRefreshPulse";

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
  const [picked, setPicked] = useState<string | null>(null);
  const [jobMode, setJobMode] = useState<JobListMode>("all");
  const attrRefresh = useRefreshPulse([showPa]);
  const jobsRefresh = useRefreshPulse([showPa, jobMode]);
  const prefs = willingnessMap(sp.job_preferences);
  const shownJobs = filterJobsByMode(jobsFor(sp, showPa), prefs, jobMode);
  const top = topJobs(shownJobs);
  const selected = pickedJob(top, picked);
  const marks = jobMarksFor(selected);

  // Coaching, Mental, Knowledge, then Personality in Scouting's place, Medical, Scouting, and the hidden ones last
  const group = (title: string) => STAFF_GROUPS.filter((g) => g.title === title);
  const before = ["Coaching", "Mental", "Knowledge"].flatMap(group);
  const after = ["Medical", "Scouting"].flatMap(group);
  const hidden = STAFF_GROUPS.filter((g) => g.hiddenInGame);
  const jobLabel = preferredJobName(sp.preferred_job);
  const paTooltip = jobLabel
    ? `Potential ability: projected as ${jobLabel}.`
    : "Potential ability.";
  const viewSwitch = hasModel ? (
    <span className="seg" role="radiogroup" aria-label="Show attributes and jobs at" onKeyDown={radioGroupKeyDown}>
      <button type="button" role="radio" aria-checked={!showPa} tabIndex={!showPa ? 0 : -1} aria-label={`Current ability ${sp.ca}`} title={CA_TITLE} className={!showPa ? "on" : undefined} onClick={() => pickView("now")}>
        CA {sp.ca}
      </button>
      <button type="button" role="radio" aria-checked={showPa} tabIndex={showPa ? 0 : -1} aria-label={`Potential ability ${sp.pa}`} title={paTooltip} className={showPa ? "on" : undefined} onClick={() => pickView("pa")}>
        PA {sp.pa}
      </button>
    </span>
  ) : undefined;
  return (
    <>
      <ProfileHeader
        p={sp.person}
        compareAs="staff"
        nationalJob={sp.national_jobs.length > 0}
        under={<AbilityTiles ca={sp.ca} pa={sp.pa} />}
        national={
          sp.national_jobs.length > 0 || intlText(sp.person) ? (
            <>
              <InternationalsFact p={sp.person} />
              <NationalJobsFact jobs={sp.national_jobs} />
            </>
          ) : undefined
        }
        person={
          <>
            <Fact label="Reputation">
              <ReputationBars home={sp.home_reputation} current={sp.current_reputation} world={sp.world_reputation} />
            </Fact>
            <Fact label="Preferred job">{jobLabel ?? "none"}</Fact>
          </>
        }
      />

      <StaffJobsCard
        top={top}
        now={showPa ? sp.jobs : null}
        prefs={prefs}
        mode={jobMode}
        onModeChange={setJobMode}
        viewSwitch={viewSwitch}
        selected={selected?.id}
        onSelect={setPicked}
        refresh={jobsRefresh}
      />

      <section className="card" data-card-refresh={attrRefresh}>
        <div className="card-title">
          <h2>Attributes</h2>
          <span className="title-right">
            {selected && (
              <span className="mark-legend small">
                <span className="muted">{selected.name}:</span> <i className="mark-key">key</i>{" "}
                <i className="mark-preferable">preferable</i>
              </span>
            )}
            {top.length === 0 ? (
              viewSwitch
            ) : showPa ? (
              <span className="badge card-tag pa" title={paTooltip}>
                PA
              </span>
            ) : null}
          </span>
        </div>
        <div className="attr-groups" data-refresh={attrRefresh}>
          {before.map((g) => (
            <AttributeGroup key={g.title} group={g} values={values} projected={projected} marks={marks} isUnverified={(k) => unverified.staffAttribute(k)} />
          ))}
          <PersonalityGroup p={sp.person} />
          {[...after, ...hidden].map((g) => (
            <AttributeGroup key={g.title} group={g} values={values} projected={projected} marks={marks} isUnverified={(k) => unverified.staffAttribute(k)} />
          ))}
        </div>
      </section>
    </>
  );
}
