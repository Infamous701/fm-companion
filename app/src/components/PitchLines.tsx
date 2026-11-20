/**
 * The markings of a vertical pitch (touchlines, halfway line, centre circle, both boxes), drawn over the grass of a
 * `.pitch` element: a 100 x 110 pitch with 16-unit penalty areas and a circle of radius 9.5 (see `PITCH_MARKS`).
 */
export function PitchLines() {
  return (
    <svg className="pitch-lines" viewBox="0 0 100 110" preserveAspectRatio="none" aria-hidden="true">
      <rect x="1.5" y="1.5" width="97" height="107" rx="2" />
      <path d="M1.5 55h97" />
      <circle cx="50" cy="55" r="9.5" />
      <rect x="22" y="1.5" width="56" height="16" />
      <rect x="37" y="1.5" width="26" height="6.5" />
      <rect x="22" y="92.5" width="56" height="16" />
      <rect x="37" y="102" width="26" height="6.5" />
    </svg>
  );
}
