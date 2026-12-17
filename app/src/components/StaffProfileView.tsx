import { useState } from "react";
import type { ProjectedValue, StaffProfile } from "../bindings";
import { useTranslation } from "../i18n";
import { CA_TITLE, MIN_HEADROOM, gainText, loadAttrView, projectedTitle, saveAttrView, type AttrView } from "../lib/atPa";
import { STAFF_GROUPS, attributeLabel } from "../lib/groups";
import { loadJson, saveJson } from "../lib/persist";
import { isTopRating, ratingBand } from "../lib/ratings";
import { radioGroupKeyDown } from "../lib/tabs";
import { useApp } from "../lib/context";
import { preferredJobName } from "../lib/jobs";
import { filterJobsByMode, jobMarksFor, jobsFor, pickedJob, topJobs, willingnessMap, type JobListMode } from "../lib/staffJobs";
import { ChevronIcon } from "./Icons";
import { AttributeGroup, Fact } from "./parts";
import { AbilityTiles, InternationalsFact, NationalJobsFact, PersonalityGroup, ProfileHeader } from "./PlayerProfileView";
import { intlText } from "../lib/traits";
import { ReputationBars } from "./ReputationBars";
import { StaffJobsCard } from "./StaffJobsCard";
import { useRefreshPulse } from "../lib/useRefreshPulse";

export function StaffProfileView({ profile: sp }: { profile: StaffProfile }) {
  const { t } = useTranslation(["screens", "common"]);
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
  const [pickedByUid, setPickedByUid] = useState<{ uid: number; id: string | null } | null>(null);
  const picked: string | null | undefined = pickedByUid?.uid === sp.person.uid ? pickedByUid.id : undefined;
  const setPicked = (id: string | null) => setPickedByUid({ uid: sp.person.uid, id });
  const [jobMode, setJobMode] = useState<JobListMode>("all");
  const [hiddenOpen, setHiddenOpen] = useState<boolean>(() =>
    loadJson("staff.hiddenOpen", false, (v): v is boolean => typeof v === "boolean"),
  );
  const toggleHidden = () => {
    setHiddenOpen((prev) => {
      const next = !prev;
      saveJson("staff.hiddenOpen", next);
      return next;
    });
  };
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
  const hiddenKeys = STAFF_GROUPS.filter((g) => g.hiddenInGame)
    .flatMap((g) => g.keys)
    .filter((k) => values.has(k));
  const hiddenCols = (() => {
    const cols = 3;
    const perCol = Math.ceil(hiddenKeys.length / cols);
    return Array.from({ length: cols }, (_, i) => hiddenKeys.slice(i * perCol, (i + 1) * perCol)).filter((c) => c.length > 0);
  })();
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
            <Fact label={t("screens:profile.reputation")}>
              <ReputationBars home={sp.home_reputation} current={sp.current_reputation} world={sp.world_reputation} />
            </Fact>
            <Fact label={t("screens:staffProfile.preferredJob")}>{jobLabel ?? t("common:common.none").toLowerCase()}</Fact>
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
          <h2>{t("screens:profile.attributes")}</h2>
          <span className="title-right">
            {selected && (
              <span className="mark-legend small">
                <span className="muted">{selected.name}:</span> <i className="mark-key">{t("screens:profile.keyAttr")}</i>{" "}
                <i className="mark-preferable">{t("screens:profile.preferableAttr")}</i>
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
          {after.map((g) => (
            <AttributeGroup key={g.title} group={g} values={values} projected={projected} marks={marks} isUnverified={(k) => unverified.staffAttribute(k)} />
          ))}
        </div>
        {hiddenKeys.length > 0 && (
          <div className={`staff-hidden-section${hiddenOpen ? " open" : ""}`}>
            <button
              type="button"
              className="staff-hidden-toggle"
              aria-expanded={hiddenOpen}
              onClick={toggleHidden}
            >
              <span className="staff-hidden-chev">
                <ChevronIcon />
              </span>
              <span className="staff-hidden-title">{t("screens:staffProfile.hidden")}</span>
              <span className="staff-hidden-count">{hiddenKeys.length}</span>
              <span className="staff-hidden-action">{hiddenOpen ? t("screens:staffProfile.hide") : t("screens:staffProfile.show")}</span>
            </button>
            {hiddenOpen && (
              <div className="staff-hidden-cols hidden-group" data-refresh={attrRefresh}>
                {hiddenCols.map((col, idx) => (
                  <div key={idx} className="attr-group">
                    <ul>
                      {col.map((key) => {
                        const val = values.get(key) as number;
                        const p = projected?.get(key);
                        const shown = p ? p.value : val;
                        const gain = p ? gainText(val, p.value) : "";
                        return (
                          <li key={key}>
                            <span className="attr-name">{attributeLabel(key)}</span>
                            {projected && (
                              <span className={`attr-gain${gain.startsWith("+") ? " up" : gain ? " down" : ""}`} aria-hidden={!gain}>
                                {gain}
                              </span>
                            )}
                            <span
                              className={`attr-val ${ratingBand(shown)}${isTopRating(shown) ? " top" : ""}${p?.uncertain ? " uncertain" : ""}`}
                              title={p ? projectedTitle(val, p, "pa") : undefined}
                            >
                              {shown}
                            </span>
                          </li>
                        );
                      })}
                    </ul>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}
      </section>
    </>
  );
}
