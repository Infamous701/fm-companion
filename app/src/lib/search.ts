// The search box in the top bar. What is typed is either filters ("pa 150- age -21") or a name to look
// up ("odegaard", "#85139014", "p:smith"). Pure; unit-tested.

import type { FieldDef, Filter, PersonHit } from "../bindings";
import { parseCommand, resolveField, tokenize, type Parsed } from "./command";
import type { Gender } from "./gender";
import type { MoneySetting } from "./money";

/** What the search box asks the Players screen to do. `nonce` makes the same request twice still count. */
export type PlayersAsk =
  | { kind: "open"; uid: number }
  /** Add these filters, and show these fields as columns (keys; none when the line had no `col` term). */
  | { kind: "filters"; filters: Filter[]; columns?: string[] };
export type PlayersRequest = PlayersAsk & { nonce: number };

export type Intent =
  | { mode: "empty" }
  | { mode: "filter"; parsed: Parsed }
  /** `text` is what to look up; a leading "p:" (players only) or "#" has been removed. */
  | { mode: "name"; text: string; parsed: Parsed | null };

/** The most results the dropdown lists. */
export const DROPDOWN_LIMIT = 8;

/** The most the database returns for one search (`MAX_HITS` in fm-store). */
export const SEARCH_CAP = 50;

/**
 * Filters if the whole line reads as filters (or columns to show: "col fin,dri") with nothing wrong in it;
 * otherwise a name. So "pa 150- age -21" filters, while "pace smith" or just "fin" (a name that starts like a
 * field) is looked up as a name.
 */
export function classify(line: string, defs: FieldDef[], money: MoneySetting): Intent {
  const text = line.trim();
  if (text === "") return { mode: "empty" };
  const parsed = parseCommand(text, defs, money);
  if (parsed.errors.length === 0 && (parsed.filters.length > 0 || parsed.columns.length > 0)) return { mode: "filter", parsed };
  return { mode: "name", text: text.replace(/^(p:|#)\s*/i, ""), parsed };
}

/**
 * The hits to list: players only for now (the staff and club screens come later), and only the gender
 * chosen in the top bar. `total` is how many matched; `capped` says the database stopped at its limit.
 */
export function visibleHits(hits: PersonHit[], gender: Gender): { shown: PersonHit[]; total: number; capped: boolean } {
  const ok = hits.filter(
    (h) => (h.kind === "player" || h.kind === "player_staff") && (gender === "both" || h.is_female === (gender === "female")),
  );
  return { shown: ok.slice(0, DROPDOWN_LIMIT), total: ok.length, capped: hits.length >= SEARCH_CAP };
}

/**
 * What is wrong with a line that starts like a filter ("pa high", "age"), so a mistyped filter is not
 * just reported as a name with no matches. Nothing when the first word is not a field.
 */
export function filterTrouble(line: string, defs: FieldDef[], parsed: Parsed | null): string[] {
  if (!parsed || parsed.errors.length === 0) return [];
  const first = tokenize(line)[0] ?? "";
  const word = first.replace(/^!/, "").split(/(?:>=|<=|!=|=|:|>|<)/)[0];
  return "def" in resolveField(word, defs) ? parsed.errors : [];
}

/** The filter that lists everyone whose name matches, for "see all results". */
export const nameFilter = (text: string): Filter => ({ field: "name", op: "contains", value: text });
