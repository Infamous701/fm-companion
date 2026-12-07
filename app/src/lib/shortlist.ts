// Shortlists in the UI: who is on which list, what a click on a star does, the star's tooltip, and the checks on a
// list's name. The save's lists hold a few hundred people at most, so the app keeps all of them in memory and every
// star reads from there. Pure; unit-tested.

import type { ReactNode } from "react";
import type { FieldDef, Filter, Shortlist, ShortlistEntry } from "../bindings";

/** The longest list name (as fm-store allows). */
export const MAX_LIST_NAME = 60;
/** The longest note (as fm-store allows). */
export const MAX_NOTE = 2000;
/** The field for "on any list", and the start of the field for one list (`list.<id>`). */
export const SHORTLISTED = "shortlisted";
export const LIST_PREFIX = "list.";
export const NOTE = "note";
/** The field for when someone went on the list shown (the first list they went on, when none is chosen). */
export const ADDED = "added";

export const listKey = (id: number) => `${LIST_PREFIX}${id}`;

/** The list a `list.<id>` field is for, or null for any other field. */
export function listIdOf(field: string): number | null {
  if (!field.startsWith(LIST_PREFIX)) return null;
  const n = Number(field.slice(LIST_PREFIX.length));
  return Number.isInteger(n) && n > 0 ? n : null;
}

/** Person -> the lists they are on, in list order (the oldest list first). */
export function membership(entries: readonly ShortlistEntry[]): Map<number, number[]> {
  const out = new Map<number, number[]>();
  for (const e of [...entries].sort((a, b) => a.list - b.list)) {
    const l = out.get(e.uid);
    if (l) {
      if (!l.includes(e.list)) l.push(e.list);
    } else out.set(e.uid, [e.list]);
  }
  return out;
}

/** The save's default list, the one a star adds to (the database keeps exactly one; null only before the lists are read). */
export function defaultList(lists: readonly Shortlist[]): Shortlist | null {
  return lists.find((l) => l.is_default) ?? lists[0] ?? null;
}

/** The default list's name ("Shortlist" until the lists are read). */
export function defaultListName(lists: readonly Shortlist[]): string {
  return defaultList(lists)?.name ?? "Shortlist";
}

/**
 * What a click on the star does: someone on no list goes on the default list; someone who is on the default list and
 * nowhere else comes off it (the star is a switch for the common case); anyone else gets the list menu.
 */
export function starAction(onLists: readonly number[], defaultId: number | null): "add" | "remove" | "menu" {
  if (onLists.length === 0) return "add";
  return onLists.length === 1 && onLists[0] === defaultId ? "remove" : "menu";
}

/** The star's tooltip: what a click will do, and which lists the person is on (the default list first). */
export function starTitle(onLists: readonly number[], lists: readonly Shortlist[], hotkey = false): string {
  const dflt = defaultList(lists);
  const key = hotkey ? " (S)" : "";
  if (onLists.length === 0) return `Add to ${defaultListName(lists)}${key}. Right-click to choose a list.`;
  const names = [...onLists]
    .sort((a, b) => Number(b === dflt?.id) - Number(a === dflt?.id))
    .map((id) => lists.find((l) => l.id === id)?.name)
    .filter((n): n is string => !!n);
  const on = names.length > 0 ? names.join(", ") : "a shortlist";
  return starAction(onLists, dflt?.id ?? null) === "remove"
    ? `On ${on}. Click to remove${key}. Right-click to choose lists.`
    : `On ${on}. Click to choose lists.`;
}

/** Why a list name cannot be used (null when it can): empty, too long, or another list's name ignoring case. */
export function listNameProblem(name: string, lists: readonly Shortlist[], except: number | null = null): string | null {
  const n = name.trim();
  if (n === "") return "A list needs a name.";
  if ([...n].length > MAX_LIST_NAME) return `A list name can be at most ${MAX_LIST_NAME} characters.`;
  if (lists.some((l) => l.id !== except && l.name.toLowerCase() === n.toLowerCase())) return `There is already a list called ${n}.`;
  return null;
}

/** Whether any filter is on a list or a note: such a list has to be read again when a star or note changes. */
export function usesShortlist(filters: readonly Filter[]): boolean {
  return filters.some((f) => f.field === SHORTLISTED || f.field === NOTE || listIdOf(f.field) !== null);
}

/**
 * The list a typed name means (`short:jan`): the list fields of the catalogue, by name ignoring case and anything
 * but letters and digits. An exact name wins; otherwise a name that starts with it, if only one does.
 */
export function resolveListName(word: string, defs: readonly FieldDef[]): { def: FieldDef } | { error: string } {
  const norm = (s: string) => s.toLowerCase().replace(/[^a-z0-9]/g, "");
  const w = norm(word);
  const lists = defs.filter((d) => listIdOf(d.key) !== null);
  if (lists.length === 0) return { error: "there are no shortlists yet" };
  const exact = lists.filter((d) => norm(d.label) === w);
  if (exact.length === 1) return { def: exact[0] };
  const starts = lists.filter((d) => norm(d.label).startsWith(w));
  if (w !== "" && starts.length === 1) return { def: starts[0] };
  if (starts.length > 1 && w !== "") return { error: `"${word}" could be ${starts.slice(0, 4).map((d) => d.label).join(", ")}` };
  return { error: `there is no shortlist called "${word}"` };
}

/**
 * How the Players and Staff tables are used on the Shortlists screen: their own saved filters, sort, columns and widths
 * (`store` is the prefix they are kept under), some filters that always apply and are not shown as chips (`locked`:
 * the selected list), and columns that are on by default there (`extraColumns`: the note).
 */
export interface ListScope {
  store: string;
  locked: Filter[];
  extraColumns: string[];
  /** Shown at the start of the table's count row (the Shortlists screen puts its heading and tabs there). */
  lead?: ReactNode;
  /** Leave out the "N players" text of the count row (the Shortlists screen shows the counts in its tabs). */
  hideCount?: boolean;
  /** Tick boxes before the names, and a bar to add, move or remove the ticked people. */
  selectable?: boolean;
  /** The list the table shows (null: everyone on any list); what a bulk move or remove acts on. */
  listId?: number | null;
}

/**
 * A table's columns when its screen starts: the saved ones, plus any of the screen's default extra columns that were
 * never offered before (a column added to the defaults in a later version reaches people who already saved a layout).
 * `offered` is the extras the saved layout has already had a chance to show or hide.
 */
export function withNewExtras(saved: readonly string[], extras: readonly string[], offered: readonly string[]): string[] {
  const fresh = extras.filter((k) => !offered.includes(k) && !saved.includes(k));
  return [...saved, ...fresh];
}

/**
 * Keyboard navigation in the Shortlists panel: moves between "All shortlisted" (null) and each list id on
 * ArrowUp, ArrowDown, Home, and End. Returns `undefined` when the key does not move the selection.
 */
export function nextShortlistId(ids: readonly number[], current: number | null, key: string): number | null | undefined {
  const order: (number | null)[] = [null, ...ids];
  const i = order.indexOf(current);
  if (key === "ArrowDown") return order[Math.min(order.length - 1, (i < 0 ? 0 : i) + 1)];
  if (key === "ArrowUp") return order[Math.max(0, (i < 0 ? 0 : i) - 1)];
  if (key === "Home") return order[0];
  if (key === "End") return order[order.length - 1];
  return undefined;
}
