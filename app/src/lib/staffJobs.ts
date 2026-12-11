// The staff profile's Top jobs card: their best jobs across Coaching, Recruitment and Medical, how to read their
// scores, FM willingness filtering, and which attributes to highlight. Pure; unit-tested.
import type { StaffJobPreference, StaffJobRating, StaffProfile } from "../bindings";
import type { Mark } from "./roles";

/** How many jobs the card lists. */
export const TOP_JOBS = 5;

/** Minimum FM job-preference (willingness) rating shown in the "Willing" view (10+ is green in FM27). */
export const WILLING_MIN = 10;

export type JobListMode = "willing" | "all";

/** Maps a `StaffJobRating.id` to FM's 0-14 `job_preferences` index. */
const JOB_INDEX_BY_ID: Record<string, number> = {
  head_coach: 0,
  assistant_manager: 1,
  coach: 2,
  physio: 3,
  scouting: 4,
  goalkeeping: 5,
  fitness: 6,
  set_pieces: 7,
  general_manager: 9,
  youth_dev: 10,
  loan_manager: 11,
  analysis: 12,
  rec_analysis: 12,
  sports_science: 13,
  technical_director: 14,
};

/** FM's 0-14 `job_preferences` index for a scored job id. */
export function jobIndexFor(id: string): number | undefined {
  return JOB_INDEX_BY_ID[id];
}

/** Lookup map from FM `job_index` (0-14) to willingness rating (1-20). */
export function willingnessMap(preferences: readonly StaffJobPreference[]): Map<number, number> {
  return new Map(preferences.map((p) => [p.job_index, p.rating]));
}

/** FM willingness rating (1-20) for a job, or `undefined` if preferences have not been scanned. */
export function jobWillingness(job: Pick<StaffJobRating, "id">, prefs: ReadonlyMap<number, number>): number | undefined {
  const idx = JOB_INDEX_BY_ID[job.id];
  return idx === undefined ? undefined : prefs.get(idx);
}

/** Filters jobs to those with willingness >= `WILLING_MIN` in "willing" mode; falls back to all if none qualify. */
export function filterJobsByMode(
  jobs: readonly StaffJobRating[],
  prefs: ReadonlyMap<number, number>,
  mode: JobListMode,
): StaffJobRating[] {
  if (mode === "all" || prefs.size === 0) return [...jobs];
  const willing = jobs.filter((j) => (jobWillingness(j, prefs) ?? 0) >= WILLING_MIN);
  return willing.length > 0 ? willing : [...jobs];
}

/** The jobs to rank: today's, or projected jobs when the At PA view is on and exists. */
export function jobsFor(sp: Pick<StaffProfile, "jobs" | "jobs_at_pa">, atPa: boolean): StaffJobRating[] {
  return atPa && sp.jobs_at_pa.length > 0 ? sp.jobs_at_pa : sp.jobs;
}

/** Their best `n` jobs (the store already returns them sorted best first). */
export function topJobs(jobs: readonly StaffJobRating[], n: number = TOP_JOBS): StaffJobRating[] {
  return jobs.slice(0, n);
}

/**
 * The active job in the list shown:
 * - `undefined` (default, nothing explicitly picked yet): the top job (`list[0]`).
 * - `null` (user clicked the active job to clear the highlight): none (`undefined`).
 * - `string`: that job if it is in the list shown, otherwise falls back to the top job (`list[0]`).
 */
export function pickedJob(list: readonly StaffJobRating[], id: string | null | undefined): StaffJobRating | undefined {
  if (id === null) return undefined;
  if (id === undefined) return list[0];
  return list.find((j) => j.id === id) ?? list[0];
}

/** Today's score of a job by id, for the change shown at PA. */
export function jobScoreNow(now: readonly StaffJobRating[] | null, id: string): number | undefined {
  return now?.find((j) => j.id === id)?.score;
}

/** Staff job departments in display order. */
export const STAFF_JOB_DEPARTMENTS = ["Coaching", "Recruitment", "Medical"] as const;
export type StaffJobDepartment = (typeof STAFF_JOB_DEPARTMENTS)[number];

const JOB_DEPARTMENT_BY_ID: Record<string, StaffJobDepartment> = {
  head_coach: "Coaching",
  assistant_manager: "Coaching",
  coach: "Coaching",
  youth_dev: "Coaching",
  goalkeeping: "Coaching",
  fitness: "Coaching",
  set_pieces: "Coaching",
  analysis: "Coaching",
  general_manager: "Recruitment",
  technical_director: "Recruitment",
  scouting: "Recruitment",
  rec_analysis: "Recruitment",
  loan_manager: "Recruitment",
  physio: "Medical",
  sports_science: "Medical",
};

/** Department (`Coaching`, `Recruitment`, or `Medical`) for a scored job id. */
export function staffJobDepartment(id: string): StaffJobDepartment | undefined {
  return JOB_DEPARTMENT_BY_ID[id];
}

/** Attribute key to how the job treats it. Key wins if an attribute ever appears in both lists. */
export function jobMarksFor(job: StaffJobRating | undefined): Map<string, Mark> {
  const m = new Map<string, Mark>();
  if (!job) return m;
  for (const k of job.preferable) m.set(k, "preferable");
  for (const k of job.key) m.set(k, "key");
  return m;
}
