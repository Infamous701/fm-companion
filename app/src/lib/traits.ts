// Player traits (the game's preferred moves) and the international record, as the profile shows them.
// Trait keys come from the layout (`person.traits` bits); the names here are the game's wording.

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
  const known = TRAIT_LABELS[key];
  if (known) return known;
  return key
    .split("_")
    .filter((w) => w.length > 0)
    .map((w) => w[0].toUpperCase() + w.slice(1))
    .join(" ");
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
