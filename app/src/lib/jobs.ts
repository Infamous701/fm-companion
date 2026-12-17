// Job names matched to FM's screens by the user (2026-11-14: one person per preferred index, checked in FM).
// Preferred job: the index (0-14) of the highest entry of the staff member's job table. Index 8 covers the
// board roles; FM shows Chairperson (Khaldoon Al Mubarak) and President (Florentino Pérez) under it.
import { t } from "../i18n";

const PREFERRED_JOB: Record<number, string> = {
  0: "Head Coach",
  1: "Assistant Manager",
  2: "Coach",
  3: "Physio",
  4: "Scout",
  5: "Goalkeeper Coach",
  6: "Fitness Coach",
  7: "Set Piece Coach",
  8: "Chairperson",
  9: "General Manager",
  10: "Head of Youth Development",
  11: "Loan Manager",
  12: "Performance Analyst",
  13: "Sports Scientist",
  14: "Technical Director",
};
// Contract job type: named only where FM showed it (2, 14, 20, 88 and the block below) or where every person with the code (at least
// 2,900 each) has the same preferred job, so the preferred job's name is the code's name too. The other
// codes stay numbers; they pair with a preferred job only 43-93% of the time.
const CONTRACT_JOB: Record<number, string> = {
  20: "Assistant Manager",
  14: "Scout",
  2: "Coach", // Willy Caballero, Coach at Manchester City (preferred job Assistant Manager)
  88: "Technical Director", // João Portilha (preferred job Technical Director too)
  // matched in FM on 2026-11-14, one person per code (the person is the one to look up again if a name looks wrong)
  4: "Chairperson", // Khaldoon Al Mubarak
  16: "Head Coach", // Enzo Maresca
  60: "Performance Analyst", // Mark Leyland
  48: "Sports Scientist", // Barry Hamilton
  6: "Director", // Simon Pearce
  58: "Recruitment Analyst", // Chris Baker
  10: "General Manager", // Hugo Viana
  64: "Head of Youth Development", // Thomas Krücken
  86: "Loan Manager", // James Walker
  46: "Doctor", // Eduardo Mauri
  38: "Chief Doctor", // Max Sala
  62: "Head Performance Analyst", // Harry Dunn
  44: "Chief Scout", // Gary Worthington
  40: "Head of Sports Science", // Christopher Elderkin
  8: "Managing Director", // Ferran Soriano
  66: "Owner", // Sheikh Mansour
  70: "President", // Florentino Pérez
  24: "General Manager", // Miguel Ribeiro
  12: "Physio",
  50: "Physio",
  22: "Set Piece Coach",
  26: "Fitness Coach",
  34: "Goalkeeper Coach",
};

/** Localized display name of an FM staff job (falls back to the English job name). */
export function jobName(name: string): string {
  return t(`fm:jobs.${name}`, { defaultValue: name });
}

export function jobGroupName(group: JobGroup): string {
  return t(`fm:jobGroups.${group}`, { defaultValue: group });
}

export const preferredJobName = (i: number | null | undefined): string | undefined => {
  if (i == null) return undefined;
  const raw = PREFERRED_JOB[i];
  return raw ? jobName(raw) : undefined;
};
export const contractJobName = (c: number | null | undefined): string | undefined => {
  if (c == null) return undefined;
  const raw = CONTRACT_JOB[c];
  return raw ? jobName(raw) : undefined;
};

/** Every player's contract has job type 1 (all 198,090 in a full scan), which says nothing, so a profile only
 *  shows the field for staff, and for a player-and-staff person only when it is something other than 1. */
export const showContractJob = (kind: string, c: number | null | undefined): boolean =>
  c != null && !(kind !== "staff" && c === 1);

/** The job a staff list shows: the job on the contract (its name if known, else the code), or nothing without a contract.
 *  The preferred job is a different thing (Willy Caballero is a Coach at Manchester City but prefers Assistant Manager). */
export function staffJobLabel(contract: number | null | undefined): string {
  if (contract == null) return "";
  return contractJobName(contract) ?? t("fm:jobs.unknownType", { code: contract });
}

/** A job a filter dropdown offers: its name and every code that has it (a name can cover several codes). */
export type JobOption = { name: string; codes: number[] };

const options = (table: Record<number, string>): JobOption[] => {
  const by = new Map<string, number[]>();
  for (const [code, name] of Object.entries(table)) by.set(name, [...(by.get(name) ?? []), Number(code)]);
  return [...by.entries()].map(([name, codes]) => ({ name, codes: codes.sort((a, b) => a - b) })).sort((a, b) => a.name.localeCompare(b.name));
};

/** The jobs to choose from, by field: \`preferred_job\` (the index) and \`job_type\` (the contract's code). */
export const JOB_OPTIONS: Record<"preferred_job" | "job_type", JobOption[]> = {
  preferred_job: options(PREFERRED_JOB),
  job_type: options(CONTRACT_JOB),
};

/** Display groups for job filter dropdowns (`Current Job` and `Preferred Job`). */
export const JOB_GROUPS = ["Coaching", "Recruitment", "Medical", "Board"] as const;
export type JobGroup = (typeof JOB_GROUPS)[number];

const JOB_GROUP_BY_NAME: Record<string, JobGroup> = {
  "Head Coach": "Coaching",
  "Assistant Manager": "Coaching",
  Coach: "Coaching",
  "Head of Youth Development": "Coaching",
  "Goalkeeper Coach": "Coaching",
  "Fitness Coach": "Coaching",
  "Set Piece Coach": "Coaching",
  "Performance Analyst": "Coaching",
  "Head Performance Analyst": "Coaching",
  "General Manager": "Recruitment",
  "Technical Director": "Recruitment",
  "Chief Scout": "Recruitment",
  Scout: "Recruitment",
  "Recruitment Analyst": "Recruitment",
  "Loan Manager": "Recruitment",
  "Chief Doctor": "Medical",
  Doctor: "Medical",
  Physio: "Medical",
  "Head of Sports Science": "Medical",
  "Sports Scientist": "Medical",
  Chairperson: "Board",
  Director: "Board",
  "Managing Director": "Board",
  Owner: "Board",
  President: "Board",
};

/** Display order within each group (matching FM's staff hierarchy and the Job dropdown). */
const JOB_ORDER: readonly string[] = [
  // Coaching
  "Head Coach",
  "Assistant Manager",
  "Coach",
  "Head of Youth Development",
  "Goalkeeper Coach",
  "Fitness Coach",
  "Set Piece Coach",
  "Head Performance Analyst",
  "Performance Analyst",
  // Recruitment
  "General Manager",
  "Technical Director",
  "Chief Scout",
  "Scout",
  "Recruitment Analyst",
  "Loan Manager",
  // Medical
  "Chief Doctor",
  "Doctor",
  "Physio",
  "Head of Sports Science",
  "Sports Scientist",
  // Board
  "Owner",
  "President",
  "Chairperson",
  "Managing Director",
  "Director",
];

/** Sort key for a job option name so dropdowns follow FM's hierarchy order. */
export function jobOrderIndex(name: string): number {
  const idx = JOB_ORDER.indexOf(name);
  return idx === -1 ? JOB_ORDER.length : idx;
}

/** Group (`Coaching`, `Recruitment`, `Medical`, or `Board`) for a job option name. */
export function jobOptionGroup(name: string): JobGroup | undefined {
  return JOB_GROUP_BY_NAME[name];
}

export const isJobField = (key: string): key is "preferred_job" | "job_type" => key === "preferred_job" || key === "job_type";

/** The job a filter's value names (one code, or the codes of one name), or null. */
export function jobOfFilter(key: "preferred_job" | "job_type", value: unknown): JobOption | null {
  const codes = (Array.isArray(value) ? value : [value]).map(Number).sort((a, b) => a - b);
  return JOB_OPTIONS[key].find((o) => o.codes.length === codes.length && o.codes.every((c, i) => c === codes[i])) ?? null;
}

/** Which job option names a filter value covers (all codes of an option must be present). */
export function jobsOfFilter(key: "preferred_job" | "job_type", value: unknown): Set<string> {
  const codes = new Set((Array.isArray(value) ? value : [value]).map(Number));
  return new Set(JOB_OPTIONS[key].filter((o) => o.codes.every((c) => codes.has(c))).map((o) => o.name));
}

/** Builds a filter matching any of the selected job option names (`null` when empty). */
export function jobsToFilter(
  key: "preferred_job" | "job_type",
  picked: ReadonlySet<string>,
): { field: "preferred_job" | "job_type"; op: "eq" | "in"; value: number | number[] } | null {
  const codes = [
    ...new Set(
      JOB_OPTIONS[key]
        .filter((o) => picked.has(o.name))
        .flatMap((o) => o.codes),
    ),
  ].sort((a, b) => a - b);
  if (codes.length === 0) return null;
  return codes.length === 1 ? { field: key, op: "eq", value: codes[0] } : { field: key, op: "in", value: codes };
}
