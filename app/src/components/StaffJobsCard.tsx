import type { ReactNode } from "react";
import type { StaffJobRating } from "../bindings";
import { useTranslation } from "../i18n";
import { jobName } from "../lib/jobs";
import { barPercent, formatScore, scoreBand, scoreChange } from "../lib/roles";
import { radioGroupKeyDown } from "../lib/tabs";
import {
  jobScoreNow,
  jobWillingness,
  WILLING_MIN,
  type JobListMode,
} from "../lib/staffJobs";
import { InfoTip } from "./parts";
import type { RefreshPhase } from "../lib/useRefreshPulse";

const RING_R = 6.5;
const RING_C = 2 * Math.PI * RING_R;

function willingnessBand(rating: number): "v5" | "v4" | "v3" | "v1" {
  if (rating >= 15) return "v5";
  if (rating >= 10) return "v4";
  if (rating >= 5) return "v3";
  return "v1";
}

function WillingnessRing({ rating }: { rating: number | undefined }) {
  if (rating === undefined) {
    return (
      <span className="staff-job-will" title="No willing rating recorded" aria-label="No willing rating recorded">
        <svg className="staff-will-ring" viewBox="0 0 18 18" aria-hidden="true">
          <circle className="staff-will-track" cx="9" cy="9" r={RING_R} />
        </svg>
      </span>
    );
  }
  const frac = Math.max(0, Math.min(1, rating / 20));
  const offset = RING_C * (1 - frac);
  const band = willingnessBand(rating);
  return (
    <span
      className={`staff-job-will ${band}`}
      title={`FM willing: ${rating}/20`}
      aria-label={`FM willing ${rating} out of 20`}
    >
      <svg className="staff-will-ring" viewBox="0 0 18 18" aria-hidden="true">
        <circle className="staff-will-track" cx="9" cy="9" r={RING_R} />
        <circle
          className="staff-will-arc"
          cx="9"
          cy="9"
          r={RING_R}
          strokeDasharray={RING_C}
          strokeDashoffset={offset}
          strokeLinecap={frac > 0 && frac < 1 ? "round" : "butt"}
          transform="rotate(-90 9 9)"
        />
      </svg>
    </span>
  );
}

/**
 * Top jobs card (1A — mirrors the player profile's Roles card): compact single-column ranked list
 * with a Best Role / Preferred switch, a radial willingness ring (1–20) before the score bar,
 * attribute-fit score bar, numeric score, and PA delta. Clicking a job highlights its key and
 * preferable attributes.
 */
export function StaffJobsCard({
  top,
  now,
  prefs,
  mode,
  onModeChange,
  viewSwitch,
  selected,
  onSelect,
  refresh,
}: {
  /** The jobs to list, best first. */
  top: StaffJobRating[];
  /** Today's jobs, in the At PA view (for the score change); `null` in the Now view. */
  now: StaffJobRating[] | null;
  /** FM job-preference (willingness) lookup by job_index; empty if not scanned yet. */
  prefs: ReadonlyMap<number, number>;
  mode: JobListMode;
  onModeChange: (m: JobListMode) => void;
  /** The CA / PA switch, at the right of the heading (staff who can be projected only). */
  viewSwitch?: ReactNode;
  selected: string | undefined;
  onSelect: (id: string | null) => void;
  refresh?: RefreshPhase;
}) {
  const { t } = useTranslation("screens");
  if (top.length === 0) return null;
  const hasPrefs = prefs.size > 0;
  const hasPreferred = [...prefs.values()].some((r) => r >= WILLING_MIN);
  const activeMode: JobListMode = hasPreferred ? mode : "all";
  return (
    <section className="card staff-jobs-card" data-card-refresh={refresh}>
      <div className="card-title roles-title">
        <h2>{t("profile.topJobs")}</h2>
        <InfoTip
          text={
            hasPrefs
              ? "Click a job to highlight its key and preferable attributes (click again to clear). The ring shows FM's job willing rating (1–20); hover for the exact value."
              : "Click a job to highlight its key and preferable attributes (click again to clear). Re-scan to load FM job willing ratings."
          }
        />
        {hasPrefs && (
          <span className="seg staff-jobs-mode" role="radiogroup" aria-label="Filter jobs by FM willing rating" onKeyDown={radioGroupKeyDown}>
            <button
              type="button"
              role="radio"
              aria-checked={activeMode === "all"}
              tabIndex={activeMode === "all" ? 0 : -1}
              className={activeMode === "all" ? "on" : undefined}
              title="All 15 jobs ranked by attribute fit"
              onClick={() => onModeChange("all")}
            >
              {t("profile.bestRole")}
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={activeMode === "willing"}
              tabIndex={activeMode === "willing" ? 0 : -1}
              className={activeMode === "willing" ? "on" : undefined}
              disabled={!hasPreferred}
              title={hasPreferred ? `Preferred jobs (FM willing ${WILLING_MIN}+)` : `No jobs with FM willing ${WILLING_MIN}+`}
              onClick={() => onModeChange("willing")}
            >
              {t("profile.preferred")}
            </button>
          </span>
        )}
        {viewSwitch && <span className="roles-switch">{viewSwitch}</span>}
      </div>
      <ol
        className={`role-list staff-job-list${hasPrefs ? " with-prefs" : ""}${now ? " with-change" : ""}`}
        data-refresh={refresh}
      >
        {top.map((j) => {
          const change = now ? scoreChange(jobScoreNow(now, j.id), j.score) : "";
          const on = j.id === selected;
          const will = hasPrefs ? jobWillingness(j, prefs) : undefined;
          return (
            <li key={j.id}>
              <button
                className="role-row staff-job-row"
                aria-pressed={on}
                onClick={() => onSelect(on ? null : j.id)}
                title={`${j.name} (${j.department})${will !== undefined ? ` · FM willing ${will}/20` : ""}: ${j.key.length} key and ${j.preferable.length} preferable attributes. ${on ? "Click to clear highlight." : "Click to highlight them."}`}
              >
                <span className="role-name staff-job-name">
                  <span className="staff-job-title">{jobName(j.name)}</span>
                  {j.is_preferred && (
                    <span className="badge info staff-job-pref" title="Their preferred job in FM">
                      {t("profile.preferred")}
                    </span>
                  )}
                </span>
                {hasPrefs && <WillingnessRing rating={will} />}
                <span className="role-bar" aria-hidden="true">
                  <span className={scoreBand(j.score)} style={{ width: `${barPercent(j.score)}%` }} />
                </span>
                <span className="role-score">{formatScore(j.score)}</span>
                {now && (
                  <span className={`role-change${change.startsWith("+") ? " up" : change ? " down" : ""}`} aria-hidden={!change}>
                    {change}
                  </span>
                )}
              </button>
            </li>
          );
        })}
      </ol>
    </section>
  );
}
