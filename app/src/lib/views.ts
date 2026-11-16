// Saved views: the filters, sort and columns of a list table (players, staff), kept together under a name. These are the
// steps between the table's state and a stored `PresetDef`. Pure; unit-tested.

import type { Filter, PresetDef, Sort } from "../bindings";
import { PINNED } from "./columns";
import { querySorts, sortsOf } from "./sorting";

/** The sort the players table starts with (and what a view saved with no sort gives back). */
export const DEFAULT_SORT: Sort = { field: "pa", desc: true };

/** The view for the table as it is: the shown columns in the order the table shows them (Name first). */
export function viewDef(filters: Filter[], sorts: readonly Sort[], shown: readonly string[], order: readonly string[]): PresetDef {
  const columns = order.filter((k) => k === PINNED || shown.includes(k));
  for (const k of shown) if (!columns.includes(k)) columns.push(k);
  const { sort, then_by } = querySorts(sorts);
  return { filters, sort, then_by, columns };
}

/**
 * The columns a view asks for, made safe for this table: a column the table does not have (a field the database
 * no longer knows) is dropped, Name is first, and the columns the view does not mention keep their order after
 * the view's own. Null when the view has no columns (an older one), meaning the table's columns stay as they are.
 */
export function applyColumns(
  viewColumns: readonly string[] | undefined,
  currentOrder: readonly string[],
  known: ReadonlySet<string>,
): { shown: string[]; order: string[] } | null {
  if (!viewColumns || viewColumns.length === 0) return null;
  const shown = [PINNED, ...new Set(viewColumns.filter((k) => k !== PINNED && known.has(k)))];
  const order = [...shown, ...currentOrder.filter((k) => !shown.includes(k))];
  return { shown, order };
}

/**
 * Whether the table is showing exactly this view. A view with no columns (an older one) is compared on its
 * filters and sort alone, and one with no sort on the table's default sort.
 */
export function isView(view: PresetDef, current: PresetDef, defaultSort: Sort = DEFAULT_SORT): boolean {
  const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);
  if (!same(view.filters, current.filters)) return false;
  const sortsOrDefault = (def: PresetDef) => (sortsOf(def).length > 0 ? sortsOf(def) : [defaultSort]);
  if (!same(sortsOrDefault(view), sortsOrDefault(current))) return false;
  const columns = view.columns ?? [];
  return columns.length === 0 || same(columns, current.columns ?? []);
}
