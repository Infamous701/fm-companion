// The Columns menu's data: every field that can be a column, grouped as the filter panel groups them, and a
// search over them. Pure; unit-tested.

import type { FieldDef } from "../bindings";

/** A field that can be a column. `label` is the heading it would have; `short` its short heading, if it has one. */
export interface MenuField {
  key: string;
  label: string;
  group: string;
  /** The acronym the table's heading uses ("Fin"), shown beside the name and found by a search. */
  short?: string;
}

export interface MenuGroup {
  group: string;
  fields: MenuField[];
}

/** The fields in groups, in the order the groups (and the fields in them) first appear. */
export function groupFields(fields: MenuField[]): MenuGroup[] {
  const out: MenuGroup[] = [];
  for (const f of fields) {
    const g = out.find((x) => x.group === f.group);
    if (g) g.fields.push(f);
    else out.push({ group: f.group, fields: [f] });
  }
  return out;
}

/** How many of a group's fields are shown. */
export const shownIn = (g: MenuGroup, shown: readonly string[]): number => g.fields.filter((f) => shown.includes(f.key)).length;

const words = (s: string) => s.toLowerCase().split(/[^a-z0-9]+/).filter(Boolean);

/**
 * How well one search word fits a field (lower is better, null is no fit): the heading or the acronym is
 * exactly it, the heading or acronym starts with it, a word of the heading starts with it, the heading or the
 * field's own name contains it, the group does.
 */
function fit(word: string, f: MenuField, def: string): number | null {
  const label = f.label.toLowerCase();
  const short = f.short?.toLowerCase() ?? "";
  if (label === word || short === word) return 0;
  if (label.startsWith(word) || (short !== "" && short.startsWith(word))) return 1;
  if (words(f.label).some((w) => w.startsWith(word))) return 2;
  if (label.includes(word) || def.includes(word) || f.key.toLowerCase().includes(word)) return 3;
  if (f.group.toLowerCase().includes(word)) return 4;
  return null;
}

/**
 * The fields that fit every word of `query`, best first (then in menu order). `names` gives a field's full
 * name from the catalogue where it differs from its heading ("Pos" is "Best position").
 */
export function searchFields(fields: MenuField[], query: string, names: ReadonlyMap<string, string> = new Map()): MenuField[] {
  const qs = words(query);
  if (qs.length === 0) return [];
  const scored: { f: MenuField; score: number; at: number }[] = [];
  fields.forEach((f, at) => {
    const def = (names.get(f.key) ?? "").toLowerCase();
    let score = 0;
    for (const q of qs) {
      const s = fit(q, f, def);
      if (s === null) return;
      score = Math.max(score, s);
    }
    scored.push({ f, score, at });
  });
  return scored.sort((a, b) => a.score - b.score || a.at - b.at).map((s) => s.f);
}

/** The menu's fields from the catalogue: the pinned column left out, headings from `labelOf`, acronyms from `shortOf`. */
export function menuFields(
  defs: FieldDef[],
  pinned: string,
  labelOf: (d: FieldDef) => string,
  shortOf: (d: FieldDef) => string | null = () => null,
): MenuField[] {
  return defs
    .filter((d) => d.key !== pinned)
    .map((d) => {
      const short = shortOf(d);
      return short ? { key: d.key, label: labelOf(d), group: d.group, short } : { key: d.key, label: labelOf(d), group: d.group };
    });
}

/**
 * The heading to offer when a filter chip on `field` could add it as a column: the field can be a column
 * (it is in the menu) and is not one yet. Null when there is nothing to offer.
 */
export function columnOffer(field: string, shown: readonly string[], available: readonly MenuField[]): string | null {
  if (shown.includes(field)) return null;
  return available.find((f) => f.key === field)?.label ?? null;
}

/** The distinct fields among a row of chips that could be added as columns, in chip order. */
export function offeredFields(chipFields: readonly string[], offer: (field: string) => string | null): string[] {
  return [...new Set(chipFields)].filter((f) => offer(f) !== null);
}

/**
 * The groups with each group's fields in alphabetical order of their headings (the groups keep their order).
 * A group named in `fixed` puts the keys listed there first, in that order (the positions, in pitch order),
 * then any others A to Z.
 */
export function sortedGroups(groups: MenuGroup[], fixed: Readonly<Record<string, readonly string[]>> = {}): MenuGroup[] {
  const byLabel = (a: MenuField, b: MenuField) => a.label.localeCompare(b.label, "en", { sensitivity: "base", numeric: true });
  return groups.map((g) => {
    const listed = fixed[g.group];
    const rank = (f: MenuField) => {
      const i = listed ? listed.indexOf(f.key) : -1;
      return i < 0 ? Infinity : i;
    };
    const cmp = (a: MenuField, b: MenuField) => {
      const ra = rank(a);
      const rb = rank(b);
      return ra === rb ? byLabel(a, b) : ra < rb ? -1 : 1;
    };
    return { group: g.group, fields: [...g.fields].sort(cmp) };
  });
}
