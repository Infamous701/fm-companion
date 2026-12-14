// Pure helpers for the Squad -> Staff 3-category minimal view. Unit-tested.

import type { ClubStaffOverviewRow, Filter, NamedValue, Sort, StaffAreaSummary, StaffSquadView } from "../bindings";

export const STAFF_CATEGORIES = ["Coaching", "Recruitment", "Medical"] as const;
export type StaffDepartment = (typeof STAFF_CATEGORIES)[number];
export type StaffCategoryTab = StaffDepartment;

export type EffectiveRoleStatus = "covered" | "thin" | "missing" | "over";

const ATTR_SHORT: Record<string, string> = {
  coaching_attacking: "ATT",
  coaching_defending: "DEF",
  coaching_possession: "POS",
  coaching_technical: "TEC",
  coaching_tactical: "TAC",
  coaching_fitness: "FIT",
  coaching_set_pieces: "SET",
  gk_shot_stopping: "GKS",
  gk_handling: "GKH",
  gk_distribution: "GKD",
  determination: "DET",
  motivating: "MOT",
  people_management: "MAN",
  working_with_youngsters: "WWY",
  judging_player_ability: "JPA",
  judging_player_potential: "JPP",
  judging_staff_ability: "JSA",
  analysing_data: "ANA",
  tactical_knowledge: "TKN",
  negotiating: "NEG",
  physiotherapy: "PHY",
  sports_science: "SSC",
};

/** 3-letter code for a staff attribute key (e.g. `gk_shot_stopping` -> `GKS`). */
export function shortAttrCode(key: string): string {
  return ATTR_SHORT[key] ?? key.replace(/[^a-zA-Z]/g, "").slice(0, 3).toUpperCase();
}

/** Compact inline summary of a staff member's top attributes (e.g. `GKS 13 · DET 12 · MOT 11`). */
export function formatTopAttrs(attrs: readonly NamedValue[]): string {
  if (attrs.length === 0) return "—";
  // a no-break space keeps each code with its value, so a narrow table wraps the list between attributes
  return attrs.map((a) => `${shortAttrCode(a.name)} ${a.value}`).join(" · ");
}

/** True when `expires` (YYYY-MM-DD) is within `months` (default 6) of `gameDate` (YYYY-MM-DD). */
export function isExpiringSoon(
  expires: string | null | undefined,
  gameDate: string | null | undefined,
  months = 6,
): boolean {
  if (!expires || !gameDate) return false;
  const exp = Date.parse(`${expires.slice(0, 10)}T00:00:00Z`);
  const now = Date.parse(`${gameDate.slice(0, 10)}T00:00:00Z`);
  if (Number.isNaN(exp) || Number.isNaN(now)) return false;
  const cutoffMs = months * 30.4375 * 86_400_000;
  return exp - now <= cutoffMs;
}

/** Top-level roles for a department (excludes sub-areas like Attacking/GK that live under Coaches). */
export function topLevelRoles(areas: readonly StaffAreaSummary[], dept: StaffDepartment): StaffAreaSummary[] {
  return areas.filter((a) => a.group === dept && a.parent_id === null);
}

/** Child training-focus areas belonging to a parent role (e.g. `coaches`). */
export function childAreas(areas: readonly StaffAreaSummary[], parentId: string): StaffAreaSummary[] {
  return areas.filter((a) => a.parent_id === parentId);
}

/** Effective status accounting for an optional user-entered board cap and any thin/missing child areas. */
export function effectiveRoleStatus(
  area: StaffAreaSummary,
  children: readonly StaffAreaSummary[],
  cap: number | null | undefined,
): EffectiveRoleStatus {
  const effectiveCap = area.singleton ? 1 : cap != null && cap > 0 ? cap : null;
  if (effectiveCap !== null && area.count > effectiveCap) return "over";
  if (area.count === 0) return "missing";
  if (children.some((c) => c.status === "missing" || c.status === "thin")) return "thin";
  return area.status;
}

/** Compact count/cap string shown inside a role pill: `0/1`, `4/14`, or `4` when no board cap is set. */
export function roleCapLabel(count: number, singleton: boolean, cap: number | null | undefined): string {
  if (singleton) return `${count}/1`;
  if (cap != null && cap > 0) return `${count}/${cap}`;
  return `${count}`;
}

/** Department summary for the 3 category tabs (headcount + whether any role needs attention). */
export function departmentSummary(
  view: StaffSquadView,
  dept: StaffDepartment,
  caps: Record<string, number>,
): { staffCount: number; hasAttention: boolean; roles: StaffAreaSummary[] } {
  const roles = topLevelRoles(view.areas, dept);
  const staffCount = view.all_staff.filter((s) => s.department === dept).length;
  const hasAttention = roles.some((r) => {
    const status = effectiveRoleStatus(r, childAreas(view.areas, r.id), caps[r.id]);
    return status !== "covered";
  });
  return { staffCount, hasAttention, roles };
}

/** Overall top-level role coverage (`covered` out of `total`). */
export function roleCoverageCounts(
  view: StaffSquadView,
  caps: Record<string, number>,
): { covered: number; total: number } {
  const top = view.areas.filter((a) => a.parent_id === null);
  let covered = 0;
  for (const r of top) {
    if (effectiveRoleStatus(r, childAreas(view.areas, r.id), caps[r.id]) === "covered") {
      covered += 1;
    }
  }
  return { covered, total: top.length };
}

const ATTENTION_PRIORITY: Record<EffectiveRoleStatus, number> = {
  missing: 0,
  over: 1,
  thin: 2,
  covered: 3,
};

/** Top-level roles across all departments that need attention (missing, over cap, or thin), ordered by severity. */
export function attentionRoles(
  view: StaffSquadView,
  caps: Record<string, number>,
): Array<{ area: StaffAreaSummary; status: EffectiveRoleStatus }> {
  const items: Array<{ area: StaffAreaSummary; status: EffectiveRoleStatus }> = [];
  for (const area of view.areas) {
    if (area.parent_id !== null) continue;
    const status = effectiveRoleStatus(area, childAreas(view.areas, area.id), caps[area.id]);
    if (status !== "covered") {
      items.push({ area, status });
    }
  }
  return items.sort((a, b) => {
    const priDiff = ATTENTION_PRIORITY[a.status] - ATTENTION_PRIORITY[b.status];
    if (priDiff !== 0) return priDiff;
    // Keep head_coach after other backroom roles of the same severity
    const aHead = a.area.id === "head_coach" ? 1 : 0;
    const bHead = b.area.id === "head_coach" ? 1 : 0;
    return aHead - bHead;
  });
}

/** Backroom staff whose contract expires within `months` (default 12) of `view.game_date`, soonest first. */
export function expiringStaff(view: StaffSquadView, months = 12): ClubStaffOverviewRow[] {
  if (!view.game_date) return [];
  return view.all_staff
    .filter((s) => isExpiringSoon(s.contract_expires, view.game_date, months))
    .sort((a, b) => {
      const aDate = a.contract_expires?.slice(0, 10) ?? "";
      const bDate = b.contract_expires?.slice(0, 10) ?? "";
      if (aDate !== bDate) return aDate.localeCompare(bDate);
      return b.score - a.score;
    });
}

/** Initial role to select on the Staff dashboard: first non-head-coach issue, else first issue, else first role. */
export function defaultSelectedRoleId(view: StaffSquadView, caps: Record<string, number>): string | null {
  const issues = attentionRoles(view, caps);
  const nonHead = issues.find((i) => i.area.id !== "head_coach");
  if (nonHead) return nonHead.area.id;
  if (issues.length > 0) return issues[0].area.id;
  const firstTop = view.areas.find((a) => a.parent_id === null);
  return firstTop?.id ?? null;
}

const AREA_TO_JOB_ID: Record<string, string> = {
  head_coach: "head_coach",
  youth_dev: "youth_dev",
  coaches: "coach",
  goalkeeping: "goalkeeping",
  fitness: "fitness",
  set_pieces: "set_pieces",
  head_analysis: "analysis",
  analysis: "analysis",
  general_manager: "general_manager",
  chief_scout: "scouting",
  scouting: "scouting",
  technical_director: "technical_director",
  rec_analysis: "rec_analysis",
  loan_manager: "loan_manager",
  physio: "physio",
  chief_doctor: "physio",
  doctor: "physio",
  head_sports_science: "sports_science",
  sports_science: "sports_science",
};

/** Builds Staff-list filters, extra columns, and sort matching the Squad -> Staff "Better targets" query. */
export function staffTargetsAsk(
  area: Pick<StaffAreaSummary, "id" | "best_score" | "key_attributes">,
  atPa: boolean,
  freeOnly: boolean,
  realistic: boolean,
  maxWage: number | null,
  clubUid?: number,
  prefOnly = false,
): { filters: Filter[]; columns?: string[]; sort?: Sort } {
  const filters: Filter[] = [];
  if (clubUid != null) {
    filters.push({ field: "club_uid", op: "ne", value: clubUid });
  }
  const jobId = AREA_TO_JOB_ID[area.id];
  const columns: string[] = [];
  let sort: Sort | undefined;
  if (jobId) {
    const scoreField = `${atPa ? "job_pa" : "job"}.${jobId}`;
    columns.push(scoreField);
    sort = { field: scoreField, desc: true };
    if (area.best_score !== null) {
      filters.push({ field: scoreField, op: "gte", value: Math.floor(area.best_score * 10) / 10 });
    }
    if (area.best_score === null || prefOnly) {
      filters.push({ field: `will.${jobId}`, op: "gte", value: 15 });
    }
  } else {
    for (const k of area.key_attributes.slice(0, 3)) {
      columns.push(k);
    }
  }
  if (freeOnly) {
    filters.push({ field: "free_agent", op: "eq", value: true });
  }
  if (realistic && maxWage !== null) {
    filters.push({ field: "wage", op: "lte", value: maxWage });
  }
  return { filters, columns: columns.length > 0 ? columns : undefined, sort };
}
