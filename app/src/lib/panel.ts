// The filter panel's sections: which fields go where, how many filters are active in each, and which
// sections start open. Pure, so it is unit-tested; the panel only draws what this returns.

import type { FieldDef, Filter } from "../bindings";
import { PLAYER_GROUPS } from "./groups";
import { attributeSections, selectableFields } from "./sheet";

/** The first section: one-click filters, which are not fields. */
export const QUICK_SECTION = "Quick filters";

/** Sections that start open; the rest start folded. */
export const DEFAULT_OPEN = [QUICK_SECTION, "Player", "Ability"];

/** Fields placed by hand, by section; everything else in the catalogue goes under "More". */
const LAYOUT: { title: string; keys: string[] }[] = [
  { title: "Player", keys: ["name", "age", "nation", "female", "height"] },
  { title: "Ability", keys: ["ca", "pa", "best_position", "current_reputation", "world_reputation", "home_reputation"] },
  { title: "Contract", keys: ["club", "division", "has_contract", "value", "wage", "expires", "release_clause"] },
  { title: "Availability", keys: ["listing", "listed_by_request", "not_for_sale"] },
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
export function buildSections(all: FieldDef[]): Section[] {
  const defs = selectableFields(all);
  const byKey = new Map(defs.map((d) => [d.key, d]));
  const placed = new Set<string>();
  const pick = (keys: string[]) =>
    keys.map((k) => byKey.get(k)).filter((d): d is FieldDef => {
      if (!d) return false;
      placed.add(d.key);
      return true;
    });
  const out: Section[] = LAYOUT.map((s) => ({ title: s.title, defs: pick(s.keys) }));
  for (const g of attributeSections(PLAYER_GROUPS)) out.push({ title: g.title, defs: pick(g.keys.map((k) => `attr.${k}`)) });
  out.push({ title: "Position ratings", defs: pick(POSITION_ORDER.map((p) => `pos.${p}`)) });
  out.push({ title: "Personality (hidden)", defs: defs.filter((d) => d.group === "Personality" && pick([d.key]).length) });
  out.push({ title: "More", defs: defs.filter((d) => !placed.has(d.key) && !COVERED.has(d.key)) });
  return out.filter((s) => s.defs.length > 0);
}

/** The field a filter counts under: the transfer and loan flags count as the "listing" row. */
const countedField = (f: Filter) => (COVERED.has(f.field) ? "listing" : f.field);

/** How many fields of a section have a filter (a field's min and max count once). */
export function activeCount(section: Section, filters: Filter[]): number {
  const keys = new Set(section.defs.map((d) => d.key));
  return new Set(filters.map(countedField).filter((f) => keys.has(f))).size;
}

/** The title of the section a field is shown in. */
export function sectionOfField(sections: Section[], field: string): string | null {
  const f = COVERED.has(field) ? "listing" : field;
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
