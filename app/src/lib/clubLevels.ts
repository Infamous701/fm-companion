// The words the game shows for a club's stored levels, and filtering by them. Pure; unit-tested.
import type { Filter } from "../bindings";
import { t } from "../i18n";

export function clubLevelLabel(word: string): string {
  return t(`fm:clubLevels.${word}`, { defaultValue: word });
}
//
// Read off FM27's Facilities page (27.0.1.0, 2026-11-15) for about 30 clubs against the stored byte
// (layouts/fm27-27.0.json, club_info). A value never seen on a game screen has no word here: it shows as its number.

/** Training and youth facilities (the same scale): bands of two, 20 on its own. */
const FACILITIES: [number, string][] = [
  [3, "Poor"],
  [5, "Basic"],
  [7, "Below Average"],
  [9, "Adequate"],
  [11, "Average"],
  [13, "Good"],
  [15, "Great"],
  [17, "Excellent"],
  [19, "Superb"],
  [20, "State of the Art"],
];

/** Academy coaching (20: F.C. Barcelona). One club, C.D. Eldense, showed Good for 9. */
const COACHING: [number, string][] = [
  [2, "Basic"],
  [5, "Fairly Basic"],
  [9, "Average"],
  [13, "Adequate"],
  [16, "Good"],
  [19, "Excellent"],
  [20, "Exceptional"],
];

/** Youth recruitment. */
const RECRUITMENT: [number, string][] = [
  [2, "Limited"],
  [5, "Basic"],
  [8, "Fairly Basic"],
  [11, "Average"],
  [14, "Above Average"],
  [16, "Good"],
  [19, "Excellent"],
  [20, "Exceptional"],
];

export type LevelKind = "facilities" | "coaching" | "recruitment";

const SCALES: Record<LevelKind, [number, string][]> = { facilities: FACILITIES, coaching: COACHING, recruitment: RECRUITMENT };

/** The game's word for a stored level: 0 is "None" (the game stores 255 for a club without a youth set-up),
 *  1-20 by the scale's bands; a value outside what was seen in the game shows as its number. */
export function levelWord(kind: LevelKind, level: number | null | undefined): string {
  if (level == null) return "";
  if (level === 0) return clubLevelLabel("None");
  const band = SCALES[kind].find(([upTo]) => level <= upTo);
  return band && level >= 1 ? clubLevelLabel(band[1]) : String(level);
}

/** Which column or profile field uses which scale. */
export const LEVEL_KIND: Record<string, LevelKind> = {
  training_facilities: "facilities",
  youth_facilities: "facilities",
  academy_coaching: "coaching",
  youth_recruitment: "recruitment",
};

/** The reputation level the game shows (computed per scan: fixed at the top, relative to the league's country below). */
const REPUTATION_LEVELS = ["Obscure", "Local", "Regional", "National", "Continental", "Worldwide"];
export const reputationLevelWord = (l: number | null | undefined): string =>
  l == null ? "" : REPUTATION_LEVELS[l] ? clubLevelLabel(REPUTATION_LEVELS[l]) : "";

const STATUS: Record<number, string> = { 1: "Professional", 2: "Semi-Professional", 3: "Amateur" };

/** The game's words for professional status (1-3); anything else is empty. */
export const statusWord = (s: number | null | undefined): string =>
  s == null ? "" : STATUS[s] ? clubLevelLabel(STATUS[s]) : "";

// ---------------------------------------------------------------------------------------------
// Filtering by the words: each word stands for the stored numbers it covers, so a filter on words matches exactly
// the clubs whose column shows those words.

/** One word of a field's scale and the stored values it covers, lowest first. */
export interface WordOption {
  word: string;
  values: number[];
}

const range = (from: number, to: number): number[] => Array.from({ length: to - from + 1 }, (_, i) => from + i);

/** A banded scale as options, worst first; "None" (stored 0) first where the game has it for that field. */
function bandOptions(kind: LevelKind, withNone: boolean): WordOption[] {
  let from = 1;
  const out: WordOption[] = withNone ? [{ word: "None", values: [0] }] : [];
  for (const [upTo, word] of SCALES[kind]) {
    out.push({ word, values: range(from, upTo) });
    from = upTo + 1;
  }
  return out;
}

/**
 * The club fields filtered by the game's words, and their words in order (worst or lowest first). Youth facilities,
 * academy coaching and youth recruitment have "None" (no youth set-up); training facilities never do.
 */
export const WORD_FIELDS: Readonly<Record<string, readonly WordOption[]>> = {
  training_facilities: bandOptions("facilities", false),
  youth_facilities: bandOptions("facilities", true),
  academy_coaching: bandOptions("coaching", true),
  youth_recruitment: bandOptions("recruitment", true),
  reputation_level: REPUTATION_LEVELS.map((word, i) => ({ word, values: [i] })),
  professional_status: Object.entries(STATUS).map(([code, word]) => ({ word, values: [Number(code)] })),
};

export const isWordField = (field: string): boolean => field in WORD_FIELDS;

/** Whether a stored value passes a number filter (eq, ne, gte, lte, between, in). */
function passes(f: Filter, n: number): boolean {
  const v = f.value;
  switch (f.op) {
    case "eq":
      return v === n;
    case "ne":
      return v !== n;
    case "gte":
      return typeof v === "number" && n >= v;
    case "lte":
      return typeof v === "number" && n <= v;
    case "between":
      return Array.isArray(v) && typeof v[0] === "number" && typeof v[1] === "number" && n >= v[0] && n <= v[1];
    case "in":
      return Array.isArray(v) && v.includes(n);
    default:
      return false;
  }
}

/**
 * The words a field's filters pick: a word is picked when every value it covers passes all of them. No filters picks
 * none (no filter means any club, not every word ticked).
 */
export function pickedWords(field: string, filters: Filter[]): Set<string> {
  const mine = filters.filter((f) => f.field === field);
  const options = WORD_FIELDS[field] ?? [];
  if (mine.length === 0) return new Set();
  return new Set(options.filter((o) => o.values.every((n) => mine.every((f) => passes(f, n)))).map((o) => o.word));
}

/** The filter for the picked words: the values they cover ("in", or "eq" for one); null when none is picked. */
export function wordsFilter(field: string, picked: ReadonlySet<string>): Filter | null {
  const values = (WORD_FIELDS[field] ?? []).filter((o) => picked.has(o.word)).flatMap((o) => o.values);
  if (values.length === 0) return null;
  return values.length === 1 ? { field, op: "eq", value: values[0] } : { field, op: "in", value: values };
}

/**
 * A word field's filters as words, for its chip: "Great, Excellent". When the filters cut a word in two (typed
 * numbers, "training 15-"), that word is marked: "part of Great, Excellent, Superb, State of the Art"; "none" when no
 * word is reached. Null when the field has no words or no filter.
 */
export function wordsCover(field: string, filters: Filter[]): { text: string; exact: boolean } | null {
  const text = describeWords(field, filters);
  if (text === null) return null;
  return { text, exact: !text.includes("part of") };
}

/** See `wordsCover`. */
export function describeWords(field: string, filters: Filter[]): string | null {
  const options = WORD_FIELDS[field];
  const mine = filters.filter((f) => f.field === field);
  if (!options || mine.length === 0) return null;
  const whole = options.filter((o) => o.values.every((n) => mine.every((f) => passes(f, n))));
  const touched = options.filter((o) => o.values.some((n) => mine.every((f) => passes(f, n))));
  if (touched.length === 0) return "none";
  if (touched.length === whole.length) return whole.map((o) => o.word).join(", ");
  return touched.map((o) => (whole.includes(o) ? o.word : `part of ${o.word}`)).join(", ");
}
