// One-line tips for the start screen. Each describes something the app really does.

export const TIPS: string[] = [
  "Press / or Ctrl+K to search players, staff and clubs from anywhere.",
  "Type filters straight into the search box, like pa 150- age -21 pos st, and press Enter.",
  "Right-click a column heading to add another column right after it.",
  "Shift+click a column heading to sort by a second column.",
  "Save the filters, sort and columns you like together as a View.",
  "Press [ and ] to turn pages, and Ctrl+Home or Ctrl+End to jump to the first or last.",
  "With a profile open, the ↑ and ↓ keys step through the list, across pages.",
  "Drag the edge of the filter panel to make it wider or narrower.",
  "Open a club to see its squad and staff, one team at a time.",
  "Press Ctrl+, to open the settings: theme, currency, wages, gender and pictures.",
  "Drag a column heading to move it, and its right edge to resize it.",
];

/** A tip for `random` (a number from 0 up to but not including 1, as `Math.random()` gives). */
export function pickTip(random: number): string {
  const i = Math.min(TIPS.length - 1, Math.max(0, Math.floor(random * TIPS.length)));
  return TIPS[i];
}
