// Pure math for the FM-style 8-axis Attribute Octagon (outfield & goalkeeper).

export interface RadarSpec {
  key: string;
  label: string;
  attrs: readonly string[];
}

export const OUTFIELD_RADAR: readonly RadarSpec[] = [
  { key: "defending", label: "Defending", attrs: ["marking", "tackling", "positioning"] },
  { key: "physical", label: "Physical", attrs: ["agility", "balance", "stamina", "strength"] },
  { key: "speed", label: "Speed", attrs: ["acceleration", "pace"] },
  { key: "vision", label: "Vision", attrs: ["flair", "passing", "vision"] },
  { key: "attacking", label: "Attacking", attrs: ["crossing", "finishing", "long_shots", "off_the_ball"] },
  { key: "technical", label: "Technical", attrs: ["dribbling", "first_touch", "technique"] },
  { key: "aerial", label: "Aerial", attrs: ["heading", "jumping_reach"] },
  {
    key: "mental",
    label: "Mental",
    attrs: ["anticipation", "bravery", "composure", "concentration", "decisions", "determination", "teamwork", "work_rate"],
  },
];

export const GK_RADAR: readonly RadarSpec[] = [
  { key: "shot_stopping", label: "Shot Stopping", attrs: ["reflexes", "one_on_ones", "handling"] },
  { key: "physical", label: "Physical", attrs: ["agility", "balance", "strength"] },
  { key: "speed", label: "Speed", attrs: ["acceleration", "pace"] },
  { key: "distribution", label: "Distribution", attrs: ["kicking", "throwing", "passing", "first_touch"] },
  { key: "communication", label: "Communication", attrs: ["communication", "leadership"] },
  { key: "sweeping", label: "Sweeping", attrs: ["rushing_out", "punching"] },
  { key: "aerial", label: "Aerial", attrs: ["aerial_reach", "command_of_area", "jumping_reach"] },
  { key: "mental", label: "Mental", attrs: ["anticipation", "composure", "concentration", "decisions", "positioning"] },
];

export interface RadarItem {
  key: string;
  label: string;
  value: number;
  attrs: readonly string[];
}

/** Computes the 8 FM octagon axis averages (0–20) from a map of attribute values. */
export function computeRadar(values: ReadonlyMap<string, number>, goalkeeper: boolean): RadarItem[] {
  const specs = goalkeeper ? GK_RADAR : OUTFIELD_RADAR;
  return specs.map((s) => {
    const nums = s.attrs.map((k) => values.get(k)).filter((v): v is number => v !== undefined);
    const avg = nums.length > 0 ? nums.reduce((a, b) => a + b, 0) / nums.length : 0;
    return {
      key: s.key,
      label: s.label,
      value: Math.round(avg * 10) / 10,
      attrs: s.attrs,
    };
  });
}

/** Point on an N-gon at axis index `i` (0 = 12 o'clock, clockwise) and radius `r`. */
export function radarPoint(cx: number, cy: number, r: number, i: number, count: number): { x: number; y: number } {
  const angle = -Math.PI / 2 + (i * 2 * Math.PI) / count;
  return {
    x: Math.round((cx + r * Math.cos(angle)) * 10) / 10,
    y: Math.round((cy + r * Math.sin(angle)) * 10) / 10,
  };
}

/** SVG `points` attribute for a polygon whose vertices have 0–20 values. */
export function radarPolygon(values: readonly number[], cx: number, cy: number, maxR: number): string {
  const n = values.length;
  return values
    .map((v, i) => {
      const frac = Math.max(0, Math.min(20, v)) / 20;
      const p = radarPoint(cx, cy, maxR * frac, i, n);
      return `${p.x},${p.y}`;
    })
    .join(" ");
}
