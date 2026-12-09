// Sorting the players table by up to three columns: what a click on a heading does, how a saved sort is read, and
// how the sorts go to the database (the first as `sort`, the rest as `then_by`). Pure; unit-tested.

import type { Sort } from "../bindings";

/** The most columns a sort can use (`MAX_SORTS` in fm-store). */
export const MAX_SORTS = 3;

export const isSort = (v: unknown): v is Sort =>
  typeof v === "object" && v !== null && typeof (v as Sort).field === "string" && typeof (v as Sort).desc === "boolean";

/**
 * The sorts a saved value holds: a list, or the single sort that was saved before there could be several. Anything
 * else (or a list with something wrong in it) is null, so the default is used. A list is cut to `MAX_SORTS`.
 */
export function parseSavedSorts(v: unknown): Sort[] | null {
  if (isSort(v)) return [{ field: v.field, desc: v.desc }];
  if (!Array.isArray(v) || v.length === 0 || !v.every(isSort)) return null;
  const seen = new Set<string>();
  const out: Sort[] = [];
  for (const s of v) {
    if (seen.has(s.field)) return null;
    seen.add(s.field);
    out.push({ field: s.field, desc: s.desc });
  }
  return out.slice(0, MAX_SORTS);
}

/**
 * The sorts after a click on a heading. `firstDesc` is whether this column's first click sorts biggest first.
 *
 * - A plain click on the first sort's column turns that sort around (the others stay); a plain click on any other
 *   column sorts by it alone.
 * - Shift+click adds the column as the next sort (when the list is full, it takes the last place). On a column that
 *   is already a sort it turns that sort around, and the next Shift+click takes it out (the only sort stays).
 */
export function clickSort(sorts: readonly Sort[], field: string, additive: boolean, firstDesc: boolean): Sort[] {
  const at = sorts.findIndex((s) => s.field === field);
  if (!additive) {
    if (at === 0) return sorts.map((s, i) => (i === 0 ? { ...s, desc: !s.desc } : { ...s }));
    return [{ field, desc: firstDesc }];
  }
  if (at < 0) {
    const kept = sorts.length < MAX_SORTS ? sorts : sorts.slice(0, MAX_SORTS - 1);
    return [...kept.map((s) => ({ ...s })), { field, desc: firstDesc }];
  }
  if (sorts[at].desc === firstDesc) return sorts.map((s, i) => (i === at ? { ...s, desc: !s.desc } : { ...s }));
  // already turned around: take it out (unless it is all there is: then turn it back)
  if (sorts.length === 1) return [{ field, desc: firstDesc }];
  return sorts.filter((_, i) => i !== at).map((s) => ({ ...s }));
}

/** A column's place in the sort (1 to 3), or 0 when it is not sorted by. */
export const sortLevel = (sorts: readonly Sort[], field: string): number => sorts.findIndex((s) => s.field === field) + 1;

/** The sorts as a query carries them. */
export function querySorts(sorts: readonly Sort[]): { sort: Sort | null; then_by: Sort[] } {
  return { sort: sorts[0] ?? null, then_by: sorts.slice(1) };
}

/**
 * The sorts the list can ask for: a saved sort on a field this build no longer has (or never had, from another
 * branch) would only make the list fail, so it is dropped; with none left, the list's default.
 */
export function usableSorts(sorts: readonly Sort[], known: (field: string) => boolean, fallback: Sort): Sort[] {
  const kept = sorts.filter((s) => known(s.field));
  return kept.length > 0 ? kept : [fallback];
}

/** The sorts of a query or a saved view (empty when it has none). */
export function sortsOf(def: { sort?: Sort | null; then_by?: Sort[] }): Sort[] {
  return def.sort ? [def.sort, ...(def.then_by ?? [])] : [];
}
