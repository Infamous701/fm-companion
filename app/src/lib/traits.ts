// Player traits (the game's preferred moves) and the international record, as the profile shows them.
// Trait keys come from the layout (`person.traits` bits); the names here are the game's wording.

import type { FieldDef, Filter } from "../bindings";
import { t } from "../i18n";

const TRAIT_LABELS: Record<string, string> = {
  runs_with_ball_through_centre: "Runs With Ball Through Centre",
  likes_to_try_to_beat_offside_trap: "Tries To Beat Offside Trap",
  plays_one_twos: "Plays One-Twos",
  looks_for_pass_rather_than_attempting_to_score: "Looks For Pass Rather Than Attempting To Score",
  moves_ball_to_right_foot_before_dribble_attempt: "Moves Ball To Right Foot Before Dribble Attempt",
  moves_ball_to_left_foot_before_dribble_attempt: "Moves Ball To Left Foot Before Dribble Attempt",
  arrives_late_in_opponents_area: "Arrives Late In Opponents' Area",
  does_not_dive_into_tackles: "Does Not Dive Into Tackles",
  does_not_move_into_channels: "Does Not Move Into Channels",
};

/** A trait's name as the game shows it (every word capitalised), from its layout key:
 *  `cuts_inside_from_right_wing` -> "Cuts Inside From Right Wing". */
export function traitLabel(key: string): string {
  const fallback =
    TRAIT_LABELS[key] ??
    key
      .split("_")
      .filter((w) => w.length > 0)
      .map((w) => w[0].toUpperCase() + w.slice(1))
      .join(" ");
  return t(`fm:traits.${key}`, { defaultValue: fallback });
}

export function traitGroupTitle(title: string): string {
  return t(`fm:traitGroups.${title}`, { defaultValue: title });
}

/** The game's traits by what they are about, every layout key once (`traits.test.ts` checks them against the layout). */
export const TRAIT_GROUPS: { title: string; keys: string[] }[] = [
  {
    title: "Dribbling",
    keys: [
      "runs_with_ball_often", "runs_with_ball_rarely", "runs_with_ball_down_left", "runs_with_ball_down_right",
      "runs_with_ball_through_centre", "cuts_inside_from_left_wing", "cuts_inside_from_right_wing", "cuts_inside_from_both_wings",
      "knocks_ball_past_opponent", "likes_to_beat_opponent_repeatedly", "tries_tricks", "moves_ball_to_left_foot_before_dribble_attempt",
      "moves_ball_to_right_foot_before_dribble_attempt", "dwells_on_ball", "brings_ball_out_of_defence", "avoids_using_weaker_foot",
    ],
  },
  {
    title: "Movement",
    keys: [
      "gets_forward_whenever_possible", "gets_into_opposition_area", "arrives_late_in_opponents_area", "moves_into_channels",
      "likes_to_try_to_beat_offside_trap", "does_not_move_into_channels", "plays_with_back_to_goal", "comes_deep_to_get_ball", "likes_ball_played_into_feet",
      "hugs_line", "stays_back_at_all_times",
    ],
  },
  {
    title: "Passing",
    keys: [
      "plays_short_simple_passes", "plays_one_twos", "tries_killer_balls_often", "plays_no_through_balls", "tries_long_range_passes",
      "likes_to_switch_ball_to_other_flank", "crosses_early", "dictates_tempo", "stops_play", "looks_for_pass_rather_than_attempting_to_score",
      "tries_to_play_way_out_of_trouble", "uses_outside_of_foot",
    ],
  },
  {
    title: "Shooting",
    keys: [
      "shoots_from_distance", "refrains_from_taking_long_shots", "shoots_with_power", "places_shots", "curls_ball",
      "tries_first_time_shots", "likes_to_round_keeper", "likes_to_lob_keeper", "attempts_overhead_kicks",
    ],
  },
  { title: "Defending", keys: ["marks_opponent_tightly", "dives_into_tackles", "does_not_dive_into_tackles"] },
  {
    title: "Set pieces and throws",
    keys: [
      "demands_to_take_free_kicks", "demands_to_take_penalties", "tries_long_range_free_kicks", "hits_free_kick_with_power",
      "possesses_long_flat_throw", "uses_long_throw_to_start_counter_attacks",
    ],
  },
  { title: "Character", keys: ["argues_with_officials", "winds_up_opponents", "gets_crowd_going", "will_play_football_as_long_as_possible"] },
];

/** The one filter field for traits: a list of keys, each wanted or (with a leading `!`) ruled out. */
export const TRAITS_FIELD = "traits";

/** A traits filter taken apart: the traits wanted, those ruled out, and whether a player needs all wanted ones. */
export interface TraitPick {
  want: string[];
  not: string[];
  /** Every wanted trait (`contains`) or at least one (`in`). */
  all: boolean;
}

export const NO_TRAITS: TraitPick = { want: [], not: [], all: true };

/** The picks in a traits filter (none when there is no filter, or it is not one). */
export function traitPick(f: Filter | undefined): TraitPick {
  if (!f || f.field !== TRAITS_FIELD) return NO_TRAITS;
  const words = (Array.isArray(f.value) ? f.value : [f.value]).filter((v): v is string => typeof v === "string");
  const want: string[] = [];
  const not: string[] = [];
  for (const w of words) {
    const [list, key] = w.startsWith("!") ? [not, w.slice(1)] : [want, w];
    if (key !== "" && !list.includes(key)) list.push(key);
  }
  return { want, not, all: f.op !== "in" };
}

/** The filter for some picks; `null` when nothing is picked. */
export function traitsFilter(p: TraitPick): Filter | null {
  if (p.want.length === 0 && p.not.length === 0) return null;
  return { field: TRAITS_FIELD, op: p.all ? "contains" : "in", value: [...p.want, ...p.not.map((k) => `!${k}`)] };
}

/** The picks with `key` wanted (`out` false) or ruled out (`out` true); it leaves the other side if it was there. */
export function withTrait(p: TraitPick, key: string, out: boolean): TraitPick {
  const want = p.want.filter((k) => k !== key);
  const not = p.not.filter((k) => k !== key);
  return out ? { ...p, want, not: [...not, key] } : { ...p, want: [...want, key], not };
}

/** The picks without `key`. */
export function withoutTrait(p: TraitPick, key: string): TraitPick {
  return { ...p, want: p.want.filter((k) => k !== key), not: p.not.filter((k) => k !== key) };
}

/** Two traits filters as one: the added picks on top of the current ones (its any/all choice wins when it has two or more wanted). */
export function mergeTraits(current: Filter | undefined, added: Filter): Filter | null {
  const a = traitPick(added);
  let p = traitPick(current);
  for (const k of a.want) p = withTrait(p, k, false);
  for (const k of a.not) p = withTrait(p, k, true);
  if (current === undefined || a.want.length > 1) p = { ...p, all: a.all };
  return traitsFilter(p);
}

/** The chip: "Traits: Curls Ball", "Traits: Curls Ball, Shoots With Power (all) · not Dives Into Tackles". */
export function describeTraits(f: Filter): string {
  const p = traitPick(f);
  const names = (keys: string[]) => keys.map(traitLabel).join(", ");
  const not = p.not.length > 0 ? `not ${names(p.not)}` : "";
  if (p.want.length === 0) return `Traits: ${not}`;
  const want = p.want.length === 1 ? names(p.want) : `${names(p.want)} (${p.all ? "all" : "any"})`;
  return `Traits: ${want}${not ? ` · ${not}` : ""}`;
}

/** Every trait key, in group order. */
export const TRAIT_KEYS: string[] = TRAIT_GROUPS.flatMap((g) => g.keys);

/**
 * The traits a word names ("curls", "cuts inside", "dives_into_tackles"): an exact name, else those whose name starts
 * with it, else those that contain it (by the game's name or the key).
 */
export function findTraits(word: string): string[] {
  const norm = (s: string) => s.toLowerCase().replace(/[^a-z0-9]/g, "");
  const w = norm(word);
  if (w === "") return [];
  const names = (k: string) => [norm(traitLabel(k)), norm(k)];
  for (const test of [(n: string) => n === w, (n: string) => n.startsWith(w), (n: string) => n.includes(w)]) {
    const hits = TRAIT_KEYS.filter((k) => names(k).some(test));
    if (hits.length > 0) return hits;
  }
  return [];
}

/** The traits whose names contain every typed word, for the picker ("cut left" finds Cuts Inside From Left Wing). */
export function searchTraits(text: string): string[] {
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  if (words.length === 0) return TRAIT_KEYS;
  return TRAIT_KEYS.filter((k) => {
    const name = traitLabel(k).toLowerCase();
    return words.every((w) => name.includes(w));
  });
}

type IntlRecord = {
  intl_caps: number | null;
  intl_goals: number | null;
  youth_caps: number | null;
  youth_goals: number | null;
};

/**
 * A person's whole international record on one line: "207 caps, 125 goals · Yth 18 caps, 14 goals". Either half
 * is left out when it has no caps ("Yth 4 caps, 1 goal" for a youth international only); `null` when neither has.
 */
export function intlText(p: IntlRecord): string | null {
  const senior = capsText(p.intl_caps, p.intl_goals);
  const youth = capsText(p.youth_caps, p.youth_goals);
  if (senior && youth) return `${senior} · Yth ${youth}`;
  if (youth) return `Yth ${youth}`;
  return senior;
}

/** Whether the line from `intlText` shows youth caps. */
export function hasYouthCaps(p: IntlRecord): boolean {
  return capsText(p.youth_caps, p.youth_goals) != null;
}

/** "121 caps, 85 goals", "1 cap, 0 goals"; `null` when there are no caps (or they were not scanned). */
export function capsText(caps: number | null | undefined, goals: number | null | undefined): string | null {
  if (caps == null || caps <= 0) return null;
  const c = `${caps} ${caps === 1 ? "cap" : "caps"}`;
  if (goals == null) return c;
  return `${c}, ${goals} ${goals === 1 ? "goal" : "goals"}`;
}

/** A trait's own yes/no column: `trait.<key>`. */
export const TRAIT_COLUMN_PREFIX = "trait.";

/** The trait a column key is for, or null. */
export function traitOfColumn(key: string): string | null {
  return key.startsWith(TRAIT_COLUMN_PREFIX) ? key.slice(TRAIT_COLUMN_PREFIX.length) : null;
}

/** The catalogue with a yes/no column for every trait (players only: added when it has the traits filter). */
export function withTraitColumns(defs: FieldDef[]): FieldDef[] {
  if (!defs.some((d) => d.key === TRAITS_FIELD)) return defs;
  const known = new Set(defs.map((d) => d.key));
  const cols = TRAIT_KEYS.map((k) => ({ key: TRAIT_COLUMN_PREFIX + k, label: traitLabel(k), group: "Traits", kind: "bool" as const }));
  return [...defs, ...cols.filter((c) => !known.has(c.key))];
}

/**
 * The trait columns a traits filter shows without being asked: one per wanted trait when any of them will do (two or
 * more wanted), so each row shows which it has; not those already shown. They are not saved: dropping the trait, or
 * switching to All, takes them away again.
 */
export function autoTraitColumns(filters: Filter[], shown: readonly string[]): string[] {
  const p = traitPick(filters.find((f) => f.field === TRAITS_FIELD));
  if (p.all || p.want.length < 2) return [];
  return p.want.map((k) => TRAIT_COLUMN_PREFIX + k).filter((k) => !shown.includes(k));
}

/** One chip of a traits filter: a trait, its text, and the filter that is left when its × is pressed. */
export interface TraitChip {
  key: string;
  /** The trait's own column (so the chip can offer it, and a click opens the Traits section). */
  field: string;
  text: string;
  out: boolean;
  without: Filter | null;
}

/** A chip per trait: "Curls Ball", "Shoots With Power · any", "Not Dives Into Tackles". */
export function traitChips(f: Filter): TraitChip[] {
  const p = traitPick(f);
  const tag = !p.all && p.want.length > 1 ? " · any" : "";
  return [
    ...p.want.map((k) => ({ k, out: false, text: traitLabel(k) + tag })),
    ...p.not.map((k) => ({ k, out: true, text: `Not ${traitLabel(k)}` })),
  ].map(({ k, out, text }) => ({ key: `traits-${out ? "!" : ""}${k}`, field: TRAIT_COLUMN_PREFIX + k, text, out, without: traitsFilter(withoutTrait(p, k)) }));
}

/** The group a trait is listed under in the picker ("Shooting"), or null for a key it does not know. */
export function traitGroupOf(key: string): string | null {
  return TRAIT_GROUPS.find((g) => g.keys.includes(key))?.title ?? null;
}

/** Traits in the picker's order (by group: dribbling, movement, passing, shooting, ...); unknown keys last. */
export function inTraitOrder(keys: readonly string[]): string[] {
  const at = (k: string) => (TRAIT_KEYS.includes(k) ? TRAIT_KEYS.indexOf(k) : TRAIT_KEYS.length);
  return [...keys].sort((a, b) => at(a) - at(b));
}
