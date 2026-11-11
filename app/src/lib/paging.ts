// Paging for the players table: the page size, which page numbers to show, keyboard paging, and what the
// profile panel's previous / next arrows do at the edge of a page. Pure; unit-tested.

/** Rows per page. */
export const PAGE_SIZE = 50;

/** How many pages `total` rows make (at least one, so an empty list still has a page 1). */
export const pageCount = (total: number, size: number): number => Math.max(1, Math.ceil(total / size));

/** A page number (0-based) kept inside the list. */
export const clampPage = (page: number, pages: number): number => Math.min(Math.max(0, Math.floor(page)), Math.max(0, pages - 1));

/**
 * The page buttons to show, 0-based, with "gap" for a run left out: the first two and last two pages, the
 * current one and the page either side of it. A gap that would hide a single page shows that page instead.
 * For example (page 100 of 200, shown 1-based): 1 2 … 99 100 101 … 199 200.
 */
export function pageWindow(current: number, pages: number): (number | "gap")[] {
  const keep = new Set<number>();
  for (const p of [0, 1, pages - 2, pages - 1, current - 1, current, current + 1]) if (p >= 0 && p < pages) keep.add(p);
  const sorted = [...keep].sort((a, b) => a - b);
  const out: (number | "gap")[] = [];
  sorted.forEach((p, i) => {
    const prev = sorted[i - 1];
    if (prev !== undefined && p - prev === 2) out.push(prev + 1);
    else if (prev !== undefined && p - prev > 2) out.push("gap");
    out.push(p);
  });
  return out;
}

/**
 * The page a key goes to, or null for any other key: `]` next, `[` previous, Ctrl+Home first, Ctrl+End last.
 * (The caller ignores keys typed into a box.)
 */
export function pageForKey(
  e: { key: string; ctrlKey: boolean; altKey: boolean; metaKey: boolean },
  current: number,
  pages: number,
): number | null {
  if (e.altKey || e.metaKey) return null;
  if (e.ctrlKey) {
    if (e.key === "Home") return 0;
    if (e.key === "End") return Math.max(0, pages - 1);
    return null;
  }
  if (e.key === "]") return clampPage(current + 1, pages);
  if (e.key === "[") return clampPage(current - 1, pages);
  return null;
}

/** What the profile panel's arrow does: open a neighbouring row, or go to another page and open its first / last row. */
export type Step = { kind: "row"; index: number } | { kind: "page"; page: number; open: "first" | "last" };

/**
 * Where the arrow goes from the open player. `index` is their row on this page (-1 if they are not on it, for
 * example opened from the search box), so there is nothing next to them. Past the end of a page the arrow
 * continues onto the next (or previous) page; at the very first or last player it stops.
 */
export function stepProfile(delta: -1 | 1, index: number, rowCount: number, page: number, pages: number): Step | null {
  if (index < 0 || rowCount === 0) return null;
  const to = index + delta;
  if (to >= 0 && to < rowCount) return { kind: "row", index: to };
  if (delta === 1 && page < pages - 1) return { kind: "page", page: page + 1, open: "first" };
  if (delta === -1 && page > 0) return { kind: "page", page: page - 1, open: "last" };
  return null;
}
