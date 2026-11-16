// Ticking rows on the Shortlists screen to change their lists in bulk: the selected set, what the page's tick state is,
// which lists a bulk action may offer, and the sentence that says what it did. Pure; unit-tested.

import type { Shortlist } from "../bindings";

/** The set with `uid` added, or taken out if it was in. */
export function toggled(sel: ReadonlySet<number>, uid: number): Set<number> {
  const next = new Set(sel);
  if (!next.delete(uid)) next.add(uid);
  return next;
}

/** The set with every one of `uids` added. */
export function withAll(sel: ReadonlySet<number>, uids: readonly number[]): Set<number> {
  const next = new Set(sel);
  for (const u of uids) next.add(u);
  return next;
}

/** How much of the page is ticked. */
export function pageState(sel: ReadonlySet<number>, pageUids: readonly number[]): "none" | "some" | "all" {
  const n = pageUids.filter((u) => sel.has(u)).length;
  return n === 0 ? "none" : n === pageUids.length ? "all" : "some";
}

/** The lists a bulk "add to" or "move to" may offer: all but the one being looked at (the default list first, as given). */
export function targetLists(lists: readonly Shortlist[], current: number | null): Shortlist[] {
  return lists.filter((l) => l.id !== current);
}

export type BulkKind = "add" | "move" | "remove";

/**
 * What a bulk action did, in a sentence. `n` is what the store reported (added, moved, entries removed), `people` how
 * many were ticked, `list` the list's name (the target of an add or move, the source of a remove; none for "all lists").
 */
export function bulkMessage(kind: BulkKind, n: number, people: number, list: string | null): string {
  const who = (k: number) => (k === 1 ? "1 person" : `${k} people`);
  switch (kind) {
    case "add":
      if (n === 0) return `Already on ${list}`;
      return n === people ? `Added ${who(n)} to ${list}` : `Added ${n} to ${list} (${people - n} already there)`;
    case "move":
      if (n === 0) return `Nobody to move`;
      return n === people ? `Moved ${who(n)} to ${list}` : `Moved ${n} to ${list} (${people - n} not on the list)`;
    case "remove":
      return list ? `Removed ${who(people)} from ${list}` : `Removed ${who(people)} from all lists`;
  }
}

/** The set without any of `uids`. */
export function withoutAll(sel: ReadonlySet<number>, uids: readonly number[]): Set<number> {
  const next = new Set(sel);
  for (const u of uids) next.delete(u);
  return next;
}

/** The most people one bulk action may name (as the store allows): "select all" is offered only up to this many. */
export const MAX_BULK = 2000;
/** How many people to ask for at a time when collecting everyone a table matches (the list queries allow 500). */
const CHUNK = 500;

/**
 * The ids of everyone a table matches, `total` of them, read a chunk at a time through `page(offset, limit)`. Stops
 * early if a chunk comes back empty (the list shrank meanwhile).
 */
export async function collectUids(total: number, page: (offset: number, limit: number) => Promise<number[]>): Promise<number[]> {
  const out: number[] = [];
  while (out.length < Math.min(total, MAX_BULK)) {
    const got = await page(out.length, Math.min(CHUNK, MAX_BULK - out.length));
    if (got.length === 0) break;
    out.push(...got);
  }
  return out;
}

/** Who a confirmation is about: the names when there are up to three and all are known, else how many. */
export function whoText(count: number, names: readonly (string | undefined)[]): string {
  const known = names.filter((n): n is string => !!n);
  if (count > 0 && count <= 3 && known.length === count) return known.join(", ");
  return count === 1 ? "1 person" : `${count} people`;
}

/** The question asked before a bulk action: what will happen, to whom, and between which lists. */
export function confirmQuestion(kind: BulkKind, who: string, to: string | null, from: string | null): string {
  switch (kind) {
    case "add":
      return `Add ${who} to ${to}?`;
    case "move":
      return from ? `Move ${who} from ${from} to ${to}?` : `Move ${who} to ${to}?`;
    case "remove":
      return from ? `Remove ${who} from ${from}?` : `Remove ${who} from all lists?`;
  }
}

/** The label of the button that goes ahead. */
export function confirmLabel(kind: BulkKind): string {
  return kind === "add" ? "Add" : kind === "move" ? "Move" : "Remove";
}
