// Player height: stored in SQLite as whole centimetres (`height_cm`), shown everywhere in feet and
// inches (`6' 2"`), and accepted in filter inputs as either feet/inches (`6'2`, `6' 2"`, `6 2`, `6ft 2in`)
// or centimetres (`188`, `188cm`). Pure; unit-tested.

export const HEIGHT_FIELD = "height";

const CM_PER_INCH = 2.54;

/** Whole centimetres -> feet and inches, e.g. `188 -> "6' 2\""`, `183 -> "6' 0\""`. */
export function formatHeight(cm: number): string {
  const totalInches = Math.round(cm / CM_PER_INCH);
  const feet = Math.floor(totalInches / 12);
  const inches = totalInches % 12;
  return `${feet}' ${inches}"`;
}

/**
 * Parses a height typed in feet & inches (`6'2`, `6' 2"`, `6 2`, `6ft 2in`, `6'`) or centimetres
 * (`188`, `188cm`) into whole centimetres for the backend query. Returns `null` if invalid.
 */
export function parseHeight(text: string): number | null {
  const t = text
    .trim()
    .toLowerCase()
    .replace(/[’′]/g, "'")
    .replace(/[”″]/g, '"');
  if (t === "") return null;

  // Explicit feet and optional inches: 6'2, 6' 2", 6', 6ft 2in, 6 ft 2, 6ft
  const ftIn = /^(\d)\s*(?:'|ft\.?)\s*(?:(\d{1,2})\s*(?:"|in\.?)?)?$/.exec(t);
  if (ftIn) {
    const feet = Number(ftIn[1]);
    const inches = ftIn[2] !== undefined ? Number(ftIn[2]) : 0;
    if (feet < 1 || inches < 0 || inches >= 12) return null;
    return Math.round((feet * 12 + inches) * CM_PER_INCH);
  }

  // Space-separated feet and inches: "6 2"
  const spaced = /^(\d)\s+(\d{1,2})$/.exec(t);
  if (spaced) {
    const feet = Number(spaced[1]);
    const inches = Number(spaced[2]);
    if (feet < 1 || inches < 0 || inches >= 12) return null;
    return Math.round((feet * 12 + inches) * CM_PER_INCH);
  }

  // Plain centimetres: "185" or "185cm" or "185 cm"
  const cmMatch = /^(\d+(?:\.\d+)?)\s*(?:cm)?$/.exec(t);
  if (cmMatch) {
    const n = Number(cmMatch[1]);
    if (!Number.isFinite(n) || n <= 0) return null;
    return Math.round(n);
  }

  return null;
}
