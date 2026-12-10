// The message for a list with no rows: on an empty database (nothing read from the game yet) it says how to fill it,
// since "No players match these filters" would suggest the filters are hiding someone. Pure, so it is unit-tested.

/** What an empty list says when nothing has been read from the game yet. */
export const NOTHING_READ_TEXT =
  "Nothing has been read from the game yet. Start Football Manager, load your save, then press Update from the game.";

/** `scanned`: whether the database holds a scan; null while that is not known yet (then the usual line). */
export function emptyListText(noun: string, scanned: boolean | null): string {
  return scanned === false ? NOTHING_READ_TEXT : `No ${noun} match these filters.`;
}
