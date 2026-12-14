// The search box in the top bar. What is typed is either filters ("pa 150- age -21") or a name to look
// up ("odegaard", "#85139014", "p:smith"). Pure; unit-tested.

import type { FieldDef, Filter, PersonHit, PlaceHit, Sort } from "../bindings";
import { parseCommand, resolveField, tokenize, type Parsed } from "./command";
import type { Gender } from "./gender";
import type { MoneySetting } from "./money";
import type { QuickContext } from "./quick";

/** What the search box asks the Players screen to do. `nonce` makes the same request twice still count. */
export type PlayersAsk =
  | { kind: "open"; uid: number }
  /** Add (or replace, when `replace` is true) these filters, and show these fields as columns (keys; none when the line had no `col` term). */
  | { kind: "filters"; filters: Filter[]; columns?: string[]; replace?: boolean; sort?: Sort };
export type PlayersRequest = PlayersAsk & { nonce: number };

/** What the search box can ask for: something on the Players screen, or a profile on the Staff or Clubs screen. */
export type SearchAsk =
  | PlayersAsk
  | { kind: "staff"; uid: number }
  /** Add these filters to the Staff list ("Staff at this club", "See all staff", or a typed line), and show these
   *  fields as columns (keys; none when the line had no `col` term). */
  | { kind: "staffFilters"; filters: Filter[]; columns?: string[]; replace?: boolean; sort?: Sort }
  | { kind: "club"; uid: number }
  /** A nation's national teams, in a drawer over the screen on show. */
  | { kind: "nation"; uid: number }
  /** Add these filters to the Clubs list ("See all clubs", or a typed line on the Clubs screen), and show these
   *  fields as columns (keys; none when the line had no `col` term). */
  | { kind: "clubFilters"; filters: Filter[]; columns?: string[] };

/** What the Staff or Clubs screen is asked for: a profile to open, or filters to add. `nonce` makes the same one
 *  twice still count. */
export type OpenRequest = { uid: number | null; filters: Filter[]; columns?: string[]; replace?: boolean; sort?: Sort; nonce: number };

export type Intent =
  | { mode: "empty" }
  | { mode: "filter"; parsed: Parsed }
  /** `text` is what to look up; a leading "p:" (players only) or "#" has been removed. */
  | { mode: "name"; text: string; parsed: Parsed | null };

/** The most results the dropdown lists. */
export const DROPDOWN_LIMIT = 8;

/** The most staff the dropdown lists, under the players. */
export const STAFF_LIMIT = 4;

/** The most clubs the dropdown lists, under the staff. */
export const CLUB_LIMIT = 5;

/** The most the database returns for one search (`MAX_HITS` in fm-store). */
export const SEARCH_CAP = 50;

/**
 * Filters if the whole line reads as filters (or columns to show: "col fin,dri") with nothing wrong in it;
 * otherwise a name. So "pa 150- age -21" filters, while "pace smith" or just "fin" (a name that starts like a
 * field) is looked up as a name.
 */
export function classify(line: string, defs: FieldDef[], money: MoneySetting, quick?: QuickContext): Intent {
  const text = line.trim();
  if (text === "") return { mode: "empty" };
  const parsed = parseCommand(text, defs, money, quick);
  if (parsed.errors.length === 0 && (parsed.filters.length > 0 || parsed.columns.length > 0)) return { mode: "filter", parsed };
  return { mode: "name", text: text.replace(/^(p:|#)\s*/i, ""), parsed };
}

/**
 * The hits to list: players (or staff: people who are both count in each), and only the gender chosen in the top
 * bar. `total` is how many matched; `capped` says the database stopped at its limit.
 */
export function visibleHits(
  hits: PersonHit[],
  gender: Gender,
  who: "players" | "staff" = "players",
): { shown: PersonHit[]; total: number; capped: boolean } {
  const ok = hits.filter(
    (h) => (h.kind === "player_staff" || h.kind === (who === "players" ? "player" : "staff")) && (gender === "both" || h.is_female === (gender === "female")),
  );
  return { shown: ok.slice(0, who === "players" ? DROPDOWN_LIMIT : STAFF_LIMIT), total: ok.length, capped: hits.length >= SEARCH_CAP };
}

/** Clubs of the chosen gender, and every nation (a nation has both). */
export const visiblePlaces = (places: PlaceHit[], gender: Gender): PlaceHit[] =>
  places.filter((p) => p.is_female == null || gender === "both" || p.is_female === (gender === "female"));

/**
 * The club rows: the first few of the chosen gender, how many there are, how many the Gender setting hides, and
 * whether the database stopped at its limit. Nations are left out (they have their own rows).
 */
export function visibleClubs(places: PlaceHit[], gender: Gender): { shown: PlaceHit[]; total: number; hidden: number; capped: boolean } {
  const all = places.filter((p) => p.kind === "club");
  const ok = visiblePlaces(all, gender);
  return { shown: ok.slice(0, CLUB_LIMIT), total: ok.length, hidden: all.length - ok.length, capped: all.length >= SEARCH_CAP };
}

/** The grey text of a club row: women's side, nation, division (the parts that are known). */
export const clubMeta = (p: PlaceHit): string => [p.is_female ? "Women" : null, p.nation, p.division].filter(Boolean).join(" · ");

/** "12", or "50+" when the database stopped at its limit. */
export const countText = (n: number, capped: boolean): string => (capped ? `${n}+` : `${n}`);

/**
 * What is wrong with a line that starts like a filter ("pa high", "age"), so a mistyped filter is not
 * just reported as a name with no matches. Nothing when the first word is not a field.
 */
export function filterTrouble(line: string, defs: FieldDef[], parsed: Parsed | null): string[] {
  if (!parsed || parsed.errors.length === 0) return [];
  const first = tokenize(line)[0] ?? "";
  const word = first.replace(/^!/, "").split(/(?:>=|<=|!=|=|:|>|<)/)[0];
  if (/^role(?:_?pa)?$/i.test(word)) return parsed.errors;
  return "def" in resolveField(word, defs) ? parsed.errors : [];
}

/** The filter that lists everyone whose name matches, for "see all results". */
export const nameFilter = (text: string): Filter => ({ field: "name", op: "contains", value: text });
