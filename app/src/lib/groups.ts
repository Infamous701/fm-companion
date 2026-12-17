// How FM groups attributes on a profile, so a screen here can be compared with the game side by
// side. The keys are the layout's names; a test checks that every key of the layout is placed in
// exactly one group, so a new attribute cannot silently disappear from the screen.

import { t } from "../i18n";

export interface Group {
  title: string;
  keys: string[];
  /** Not shown on FM's attribute screens: stored, but cannot be compared on screen. */
  hiddenInGame?: boolean;
}

export const PLAYER_GROUPS: Group[] = [
  {
    title: "Technical",
    keys: [
      "corners", "crossing", "dribbling", "finishing", "first_touch", "free_kicks", "heading",
      "long_shots", "long_throws", "marking", "passing", "penalty_taking", "tackling", "technique",
    ],
  },
  {
    title: "Mental",
    keys: [
      "aggression", "anticipation", "bravery", "composure", "concentration", "decisions",
      "determination", "flair", "leadership", "off_the_ball", "positioning", "teamwork", "vision", "work_rate",
    ],
  },
  {
    title: "Physical",
    keys: ["acceleration", "agility", "balance", "jumping_reach", "natural_fitness", "pace", "stamina", "strength"],
  },
  {
    title: "Goalkeeping",
    keys: [
      "aerial_reach", "command_of_area", "communication", "eccentricity", "handling", "kicking",
      "one_on_ones", "punching", "reflexes", "rushing_out", "throwing",
    ],
  },
  {
    title: "Hidden",
    keys: ["consistency", "dirtiness", "important_matches", "injury_proneness", "versatility", "left_foot", "right_foot"],
    hiddenInGame: true,
  },
];

// FM's staff profile tabs: Coaching, Scouting, Medical; Mental and Knowledge appear on each.
export const STAFF_GROUPS: Group[] = [
  {
    title: "Coaching",
    keys: [
      "coaching_attacking", "coaching_defending", "coaching_fitness", "gk_shot_stopping", "coaching_possession",
      "coaching_set_pieces", "coaching_tactical", "coaching_technical", "working_with_youngsters",
    ],
  },
  { title: "Mental", keys: ["authority", "determination", "motivating", "people_management"] },
  {
    title: "Knowledge",
    keys: ["judging_player_ability", "judging_player_potential", "judging_staff_ability", "negotiating", "tactical_knowledge"],
  },
  { title: "Medical", keys: ["physiotherapy", "sports_science"] },
  { title: "Scouting", keys: ["analysing_data"] },
  {
    title: "Hidden",
    keys: [
      "business", "buying_players", "defensive_line", "depth", "directness", "dirtiness_allowance",
      "eccentricity", "fluidity", "flexibility", "free_roles", "gk_distribution", "gk_handling",
      "hardness_of_training", "interference", "marking", "mind_games", "offside", "patience",
      "pressing_intensity", "resources", "sitting_back", "squad_rotation", "tactical_attacking", "tempo",
      "use_of_playmaker", "use_of_substitutions", "versatility", "width",
    ],
    hiddenInGame: true,
  },
];

/** Names that FM shows differently from the layout key. */
const LABELS: Record<string, string> = {
  free_kicks: "Free Kick Taking",
  first_touch: "First Touch",
  off_the_ball: "Off The Ball",
  one_on_ones: "One On Ones",
  rushing_out: "Rushing Out (Tendency)",
  punching: "Punching (Tendency)",
  gk_shot_stopping: "Goalkeeping",
  gk_handling: "GK Handling",
  gk_distribution: "GK Distribution",
  coaching_attacking: "Attacking",
  coaching_defending: "Defending",
  coaching_fitness: "Fitness",
  coaching_possession: "Possession",
  coaching_set_pieces: "Set Pieces",
  coaching_tactical: "Tactical",
  coaching_technical: "Technical",
  analysing_data: "Analysing Data",
};

/** "free_kicks" -> "Free Kick Taking"; anything not listed is its key in Title Case. */
export function attributeLabel(key: string): string {
  const fallback = LABELS[key] ?? key.split("_").map((w) => w.charAt(0).toUpperCase() + w.slice(1)).join(" ");
  return t(`fm:attributes.${key}`, { defaultValue: fallback });
}

/** Localized attribute group heading ("Technical", "Mental", etc.). */
export function groupTitle(title: string): string {
  return t(`fm:groups.${title}`, { defaultValue: title });
}

/** Every key of a list of groups. */
export function allKeys(groups: Group[]): string[] {
  return groups.flatMap((g) => g.keys);
}

/** The technical attributes a goalkeeper keeps: the profile and the Goalkeeping column set show them with the goalkeeping ones. */
export const GK_TECHNICAL_KEYS = ["passing", "first_touch", "technique"];
