import { t } from "../i18n";

/** Foot ratings are 1-20; at this level or above a foot counts as usable. */
const STRONG = 15;

/** "Right footed", "Left footed" or "Either foot"; null when the ratings are unknown. */
export function preferredFoot(left: number | null | undefined, right: number | null | undefined): string | null {
  if (left == null || right == null) return null;
  if (left >= STRONG && right >= STRONG) return t("fm:foot.either");
  if (left === right) return t("fm:foot.either");
  return right > left ? t("fm:foot.right") : t("fm:foot.left");
}
