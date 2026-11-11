// How abilities and positions are coloured. Pure, so the thresholds are unit-tested.

/** Position groups, to colour the badge the way a pitch is read: keeper, defence, midfield, attack. */
export function positionGroup(pos: string): "gk" | "def" | "mid" | "att" {
  if (pos === "GK") return "gk";
  if (/^(D[LCR]$|WB|SW)/.test(pos)) return "def";
  if (pos === "DM" || /^M[LCR]$/.test(pos)) return "mid";
  return "att";
}

/** Ability bands on the game's 1-200 scale, for colour: v1 weakest to v5 strongest. */
export function abilityBand(n: number): "v1" | "v2" | "v3" | "v4" | "v5" {
  return n < 100 ? "v1" : n < 130 ? "v2" : n < 150 ? "v3" : n < 170 ? "v4" : "v5";
}
