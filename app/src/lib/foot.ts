/** Foot ratings are 1-20; at this level or above a foot counts as usable. */
const STRONG = 15;

/** "Right footed", "Left footed" or "Either foot"; null when the ratings are unknown. */
export function preferredFoot(left: number | null | undefined, right: number | null | undefined): string | null {
  if (left == null || right == null) return null;
  if (left >= STRONG && right >= STRONG) return "Either foot";
  if (left === right) return "Either foot";
  return right > left ? "Right footed" : "Left footed";
}
