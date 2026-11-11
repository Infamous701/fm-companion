// What the search box remembers, per save: the players opened from it and the searches run in it.
// Kept in the viewer's local storage and never sent anywhere. Pure list logic; unit-tested.


/** A player opened from the search box, as it looked then. */
export interface RecentPlayer {
  uid: number;
  name: string;
  age: number | null;
  club: string | null;
  ca: number;
  is_female: boolean;
}

export interface History {
  players: RecentPlayer[];
  /** What was typed and run: a name, or a line of filters. */
  searches: string[];
}

/** How many of each are kept. */
export const HISTORY_LIMIT = 8;

export const emptyHistory = (): History => ({ players: [], searches: [] });

export const isEmpty = (h: History): boolean => h.players.length === 0 && h.searches.length === 0;

export function isHistory(v: unknown): v is History {
  if (typeof v !== "object" || v === null) return false;
  const h = v as History;
  return (
    Array.isArray(h.searches) &&
    h.searches.every((s) => typeof s === "string") &&
    Array.isArray(h.players) &&
    h.players.every((p) => typeof p === "object" && p !== null && typeof p.uid === "number" && typeof p.name === "string")
  );
}

/** The storage key: each save has its own history, since ids differ between saves. */
export const historyKey = (saveId: number | null): string => `search.history.${saveId ?? "none"}`;

/** `hit` at the front (a player opened again moves up, not twice), the list capped. */
export function addPlayer(h: History, hit: RecentPlayer): History {
  const p: RecentPlayer = { uid: hit.uid, name: hit.name, age: hit.age, club: hit.club, ca: hit.ca, is_female: hit.is_female };
  return { ...h, players: [p, ...h.players.filter((x) => x.uid !== hit.uid)].slice(0, HISTORY_LIMIT) };
}

/** `text` at the front, ignoring case and extra spaces when it is already there. Blank text is not kept. */
export function addSearch(h: History, text: string): History {
  const t = text.trim().replace(/\s+/g, " ");
  if (t === "") return h;
  const same = (s: string) => s.toLowerCase() === t.toLowerCase();
  return { ...h, searches: [t, ...h.searches.filter((s) => !same(s))].slice(0, HISTORY_LIMIT) };
}
