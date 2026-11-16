// The words the game shows for a club's stored levels. Pure; unit-tested.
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
  if (level === 0) return "None";
  const band = SCALES[kind].find(([upTo]) => level <= upTo);
  return band && level >= 1 ? band[1] : String(level);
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
export const reputationLevelWord = (l: number | null | undefined): string => (l == null ? "" : (REPUTATION_LEVELS[l] ?? ""));

const STATUS: Record<number, string> = { 1: "Professional", 2: "Semi-Professional", 3: "Amateur" };

/** The game's words for professional status (1-3); anything else is empty. */
export const statusWord = (s: number | null | undefined): string => (s == null ? "" : (STATUS[s] ?? ""));
