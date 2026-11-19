// What the search box remembers, per save: the players, staff, clubs and nations opened from it and the searches run in it.
// Kept in the viewer's local storage and never sent anywhere. Pure list logic; unit-tested.

export type RecentKind = "player" | "staff" | "club" | "nation";

/** Something opened from the search box, as it looked then. */
export interface Recent {
  kind: RecentKind;
  uid: number;
  name: string;
  /** The grey text after the name: age and club, job and club, or the club's nation. */
  meta: string;
  /** Current ability, shown on the right (players and staff). */
  ca: number | null;
}

export interface History {
  /** Newest first, players, staff and clubs mixed. */
  opened: Recent[];
  /** What was typed and run: a name, or a line of filters. */
  searches: string[];
}

/** How many of each are kept. */
export const HISTORY_LIMIT = 8;

export const emptyHistory = (): History => ({ opened: [], searches: [] });

export const isEmpty = (h: History): boolean => h.opened.length === 0 && h.searches.length === 0;

const KINDS: readonly string[] = ["player", "staff", "club", "nation"];

const isRecent = (r: unknown): r is Recent => {
  if (typeof r !== "object" || r === null) return false;
  const x = r as Recent;
  return KINDS.includes(x.kind) && typeof x.uid === "number" && typeof x.name === "string" && typeof x.meta === "string" && (x.ca === null || typeof x.ca === "number");
};

const isSearches = (v: unknown): v is string[] => Array.isArray(v) && v.every((s) => typeof s === "string");

export function isHistory(v: unknown): v is History {
  if (typeof v !== "object" || v === null) return false;
  const h = v as History;
  return isSearches(h.searches) && Array.isArray(h.opened) && h.opened.every(isRecent);
}

/**
 * A stored history, in this shape or the earlier one (`players` only: `{uid, name, age, club, ca}`, kept as
 * players); anything else is an empty one.
 */
export function readHistory(v: unknown): History {
  if (isHistory(v)) return v;
  if (typeof v !== "object" || v === null) return emptyHistory();
  const old = v as { players?: unknown; searches?: unknown };
  if (!isSearches(old.searches) || !Array.isArray(old.players)) return emptyHistory();
  const opened: Recent[] = [];
  for (const p of old.players) {
    if (typeof p !== "object" || p === null) continue;
    const x = p as { uid?: unknown; name?: unknown; age?: unknown; club?: unknown; ca?: unknown };
    if (typeof x.uid !== "number" || typeof x.name !== "string") continue;
    const age = typeof x.age === "number" ? x.age : null;
    const club = typeof x.club === "string" ? x.club : null;
    opened.push({ kind: "player", uid: x.uid, name: x.name, meta: personMeta(age, club), ca: typeof x.ca === "number" ? x.ca : null });
  }
  return { opened: opened.slice(0, HISTORY_LIMIT), searches: old.searches.slice(0, HISTORY_LIMIT) };
}

/** "24 · Arsenal": the parts that are known. */
export const personMeta = (first: number | string | null | undefined, club: string | null | undefined): string =>
  [first != null && first !== "" ? `${first}` : null, club].filter(Boolean).join(" · ");

/** The storage key: each save has its own history, since ids differ between saves. */
export const historyKey = (saveId: number | null): string => `search.history.${saveId ?? "none"}`;

/** `item` at the front (one opened again moves up, not twice), the list capped. */
export function addOpened(h: History, item: Recent): History {
  const r: Recent = { kind: item.kind, uid: item.uid, name: item.name, meta: item.meta, ca: item.ca };
  const same = (x: Recent) => x.kind === r.kind && x.uid === r.uid;
  return { ...h, opened: [r, ...h.opened.filter((x) => !same(x))].slice(0, HISTORY_LIMIT) };
}

/** `text` at the front, ignoring case and extra spaces when it is already there. Blank text is not kept. */
export function addSearch(h: History, text: string): History {
  const t = text.trim().replace(/\s+/g, " ");
  if (t === "") return h;
  const same = (s: string) => s.toLowerCase() === t.toLowerCase();
  return { ...h, searches: [t, ...h.searches.filter((s) => !same(s))].slice(0, HISTORY_LIMIT) };
}
