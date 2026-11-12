// Where each position sits on a pitch drawn the way FM draws a formation: our goal at the bottom, the
// attack at the top. Pure, so the layout is unit-tested. There is no sweeper: the game stores a rating for
// SW, but it is 1 for every player in FM27, so it is not offered.

/** x: 0 left touchline to 100 right; y: 0 opposition goal line (top) to 100 our goal line (bottom). The pitch is drawn 100 wide and 110 tall. */
export const POSITION_SPOTS: Record<string, { x: number; y: number }> = {
  ST: { x: 50, y: 10 },
  AML: { x: 14, y: 25 },
  AMC: { x: 50, y: 25 },
  AMR: { x: 86, y: 25 },
  ML: { x: 11, y: 43 },
  MC: { x: 50, y: 43 },
  MR: { x: 89, y: 43 },
  DM: { x: 50, y: 57 },
  WBL: { x: 11, y: 65 },
  WBR: { x: 89, y: 65 },
  DL: { x: 17, y: 79.5 },
  DC: { x: 50, y: 79.5 },
  DR: { x: 83, y: 79.5 },
  GK: { x: 50, y: 92.5 },
};

/**
 * Where the markings of the pitch drawing are, as a percentage of its height (they come from the
 * drawing in PositionPitch: a 100 x 110 pitch with 16-unit penalty areas and a circle of radius 9.5).
 */
export const PITCH_MARKS = {
  halfway: 50,
  circleTop: 41.4,
  circleBottom: 58.6,
  /** The edge of our penalty area, and of theirs, and the line where the attacking third starts. */
  ownBoxTop: 84.1,
  theirBoxBottom: 15.9,
  attackingThird: 33.3,
};

/** The positions in the order they are read off the pitch: attack first, goalkeeper last. */
export const POSITIONS_TOP_DOWN: string[] = Object.keys(POSITION_SPOTS);

/** The lines of play that can be picked at once. The goalkeeper is one position, so it has no line. */
export const LINES: { name: string; positions: string[] }[] = [
  { name: "Attack", positions: ["ST", "AML", "AMC", "AMR"] },
  { name: "Midfield", positions: ["ML", "MC", "MR", "DM"] },
  { name: "Defence", positions: ["DL", "DC", "DR", "WBL", "WBR"] },
];

/**
 * The positions in the order they are read from our goal up the pitch, left to right along each line:
 * GK, DL DC DR, WBL WBR, DM, ML MC MR, AML AMC AMR, ST. For lists of positions (the Columns pickers).
 */
export const POSITIONS_BOTTOM_UP: string[] = Object.entries(POSITION_SPOTS)
  .sort(([, a], [, b]) => b.y - a.y || a.x - b.x)
  .map(([position]) => position);
