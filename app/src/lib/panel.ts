// The filter panel's sections: which fields go where, how many filters are active in each, and which
// sections start open. Pure, so it is unit-tested; the panel only draws what this returns.

import type { FieldDef, Filter, Subject } from "../bindings";
import { t } from "../i18n";
import { PLAYER_GROUPS, STAFF_GROUPS } from "./groups";

/** Localized display title for a filter panel or column-set section. */
export function sectionTitle(title: string): string {
  return t(`screens:sections.${title}`, { defaultValue: title });
}
import { attributeSections, selectableFields } from "./sheet";
import { listIdOf, NOTE, SHORTLISTED } from "./shortlist";

/** The first section: one-click filters, which are not fields. */
export const QUICK_SECTION = "Quick filters";
/** The section with the save's shortlists and the note. */
export const SHORTLIST_SECTION = "Shortlists";
/** The section with the in-possession role score picker. */
export const ROLES_SECTION = "Roles";

/** Sections that start open; the rest start folded. */
export const DEFAULT_OPEN = [QUICK_SECTION, "Player", "Person", "Ability", "Club", "Squad"];

/** Fields placed by hand, by section; everything else in the catalogue goes under "More". */
const LAYOUT: { title: string; keys: string[] }[] = [
  { title: "Player", keys: ["name", "age", "nation", "height"] },
  { title: "Ability", keys: ["ca", "forecast_ca", "forecast_growth", "pa", "pa_gap", "best_position"] },
  { title: "Reputation", keys: ["current_reputation", "world_reputation", "home_reputation"] },
  { title: "Contract", keys: ["club", "division", "has_contract", "on_loan", "loan_from", "value", "wage", "expires", "release_clause"] },
  { title: "Availability", keys: ["listing", "listed_by_request", "not_for_sale"] },
  { title: "Condition", keys: ["injury", "injury_out"] },
  { title: "International", keys: ["intl_nation", "caps", "intl_goals", "youth_caps", "youth_goals"] },
  {
    title: "Season stats",
    keys: ["season_apps", "season_goals", "season_assists", "season_pom", "season_rating", "last_apps", "last_goals", "last_assists", "last_pom", "last_rating"],
  },
];

/** The virtual field representing the staff job suitability & willingness picker in the Job section. */
export const STAFF_JOB_FIELD = "staff_job";

/** The same for staff: no positions or listing, a Job section (added when job ratings exist), and Contract with Current job. */
const STAFF_LAYOUT: { title: string; keys: string[] }[] = [
  { title: "Person", keys: ["name", "age", "nation"] },
  { title: "Ability", keys: ["ca", "pa", "pa_gap"] },
  { title: "Reputation", keys: ["current_reputation", "world_reputation", "home_reputation"] },
  { title: "Contract", keys: ["job_type", "club", "division", "has_contract", "wage", "expires"] },
];

/** And for clubs: the club itself, its reputation, and its first team. No attributes or positions. */
const CLUB_LAYOUT: { title: string; keys: string[] }[] = [
  { title: "Club", keys: ["name", "nation", "division", "reputation", "reputation_level", "professional_status", "head_coach", "has_head_coach", "captain"] },
  { title: "Squad", keys: ["first_team_players", "first_team_avg_ca", "first_team_avg_pa", "first_team_avg_age"] },
  { title: "Facilities", keys: ["training_facilities", "youth_facilities", "academy_coaching", "youth_recruitment"] },
  { title: "Finances", keys: ["balance"] },
];

/** Positions in the order the game lists them (the position ratings section). */
export const POSITION_ORDER = ["GK", "DL", "DC", "DR", "WBL", "DM", "WBR", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST"];

/** Fields the "Listed for" toggles stand in for: not rows of their own, and counted under "listing". */
export const COVERED = new Set(["transfer_listed", "listed_for_loan"]);

export interface Section {
  title: string;
  defs: FieldDef[];
}

/** The sections for a list of fields (the catalogue), in display order; empty ones are left out. */
export function buildSections(all: FieldDef[], subject: Subject = "player"): Section[] {
  const staff = subject === "staff";
  const club = subject === "club";
  const defs = selectableFields(all);
  const byKey = new Map(defs.map((d) => [d.key, d]));
  const placed = new Set<string>();
  const pick = (keys: string[]) =>
    keys.map((k) => byKey.get(k)).filter((d): d is FieldDef => {
      if (!d) return false;
      placed.add(d.key);
      return true;
    });
  const out: Section[] = (club ? CLUB_LAYOUT : staff ? STAFF_LAYOUT : LAYOUT).map((s) => ({ title: s.title, defs: pick(s.keys) }));
  if (staff && defs.some((d) => isStaffJobKey(d.key))) {
    const jobSection: Section = { title: "Job", defs: [{ key: STAFF_JOB_FIELD, label: "Job", kind: "number", group: "Job" }] };
    const contractAt = out.findIndex((s) => s.title === "Contract");
    if (contractAt >= 0) out.splice(contractAt, 0, jobSection);
    else out.push(jobSection);
  }
  // the save's shortlists: on any list, on each one, and the note
  if (!club) out.push({ title: SHORTLIST_SECTION, defs: pick([SHORTLISTED, ...defs.filter((d) => listIdOf(d.key) !== null).map((d) => d.key), NOTE]) });
  // players and staff: Reputation comes after Shortlists (and, for players, Traits after it, above the attributes)
  if (!club) {
    const repAt = out.findIndex((s) => s.title === "Reputation");
    if (repAt >= 0) out.push(...out.splice(repAt, 1));
  }
  if (!staff && !club) out.push({ title: "Traits", defs: pick(["traits"]) });
  const personality = (): Section => ({ title: "Personality", defs: defs.filter((d) => d.group === "Personality" && pick([d.key]).length) });
  if (!club) {
    for (const g of attributeSections(staff ? STAFF_GROUPS : PLAYER_GROUPS)) {
      out.push({ title: g.hiddenInGame ? "Hidden" : g.title, defs: pick(g.keys.map((k) => `attr.${k}`)) });
      // staff: Personality right after Knowledge, as on the staff profile
      if (staff && g.title === "Knowledge") out.push(personality());
    }
  }
  if (!staff && !club) out.push({ title: "Position ratings", defs: pick(POSITION_ORDER.map((p) => `pos.${p}`)) });
  if (!staff && !club) out.push(personality());
  // Roles are clubbed under Best position in Ability, and staff job ratings/willingness under Job, so keep them out of "More".
  // Preferred job, best job, and best job score remain as table columns, but are omitted from staff filters.
  const staffHidden = new Set(["preferred_job", "best_job", "best_job_score"]);
  out.push({
    title: "More",
    defs: defs.filter(
      (d) =>
        !placed.has(d.key) &&
        !COVERED.has(d.key) &&
        !isRoleKey(d.key) &&
        !isStaffJobKey(d.key) &&
        !d.key.startsWith("trait.") &&
        !(staff && staffHidden.has(d.key)) &&
        !(club && d.key === "short_name") &&
        d.key !== "loan_until",
    ),
  });
  return out.filter((s) => s.defs.length > 0);
}

const isRoleKey = (field: string) =>
  field.startsWith("role.") ||
  field.startsWith("role_pa.") ||
  field.startsWith("role_forecast.") ||
  field.startsWith("role_any.") ||
  field.startsWith("role_any_pa.") ||
  field.startsWith("role_any_forecast.");

const isStaffJobKey = (field: string) =>
  field.startsWith("job.") || field.startsWith("job_pa.") || field.startsWith("will.");

/** The field a filter counts under: the transfer and loan flags count as the "listing" row; roles count under Ability; staff job scores/willingness under Job. */
const countedField = (f: Filter) =>
  COVERED.has(f.field) ? "listing" : isRoleKey(f.field) ? "best_position" : isStaffJobKey(f.field) ? STAFF_JOB_FIELD : f.field.startsWith("trait.") ? "traits" : f.field;

/** How many fields of a section have a filter (a field's min and max count once). */
export function activeCount(section: Section, filters: Filter[]): number {
  const keys = new Set(section.defs.map((d) => d.key));
  return new Set(filters.map(countedField).filter((f) => keys.has(f))).size;
}

/** The title of the section a field is shown in. */
export function sectionOfField(sections: Section[], field: string): string | null {
  const f = COVERED.has(field) ? "listing" : isRoleKey(field) ? "best_position" : isStaffJobKey(field) ? STAFF_JOB_FIELD : field.startsWith("trait.") ? "traits" : field;
  return sections.find((s) => s.defs.some((d) => d.key === f))?.title ?? null;
}

/** The filters without those on the section's fields. */
export function clearSection(filters: Filter[], section: Section): Filter[] {
  const keys = new Set(section.defs.map((d) => d.key));
  return filters.filter((f) => !keys.has(countedField(f)));
}

/** Whether a section is open: the remembered choice, or its default. */
export function isOpen(remembered: Record<string, boolean>, title: string): boolean {
  return title in remembered ? remembered[title] : DEFAULT_OPEN.includes(title);
}

/** A stored value that is a map of section title to open. */
export function isOpenMap(v: unknown): v is Record<string, boolean> {
  return typeof v === "object" && v !== null && !Array.isArray(v) && Object.values(v).every((x) => typeof x === "boolean");
}
