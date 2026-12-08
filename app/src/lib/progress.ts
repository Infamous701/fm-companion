// Pure calculations for the Player Profile Progress tab: timeframe filtering, CA/value/club summaries, and SVG chart points.

import type { AttributeChange, HistoryPoint } from "../bindings";

export type ProgressRange = "3m" | "6m" | "1y" | "all";

export const PROGRESS_RANGES: { key: ProgressRange; label: string }[] = [
  { key: "3m", label: "3m" },
  { key: "6m", label: "6m" },
  { key: "1y", label: "1y" },
  { key: "all", label: "All" },
];

const MIN_GAME_DATE = "1990-01-01";

/** Returns `d` only when it is a real in-game date (ignores FM's `1900-01-01` sentinel). */
function validGameDate(d: string | null): string | null {
  return d != null && d >= MIN_GAME_DATE ? d : null;
}

/** Display date for a snapshot: prefers the in-game date, falling back to the scan timestamp's yyyy-mm-dd prefix. */
export function pointDate(pt: HistoryPoint): string {
  return validGameDate(pt.game_date) ?? pt.scanned_at.slice(0, 10);
}

/** Shifts an ISO yyyy-mm-dd date backward by `months` months. */
function subtractMonths(iso: string, months: number): string {
  const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(iso);
  if (!m) return iso;
  const total = Number(m[1]) * 12 + (Number(m[2]) - 1) - months;
  const year = Math.floor(total / 12);
  const month = (total % 12) + 1;
  const last = new Date(Date.UTC(year, month, 0)).getUTCDate();
  const day = Math.min(Number(m[3]), last);
  return `${String(year).padStart(4, "0")}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

/** Comparable date for range cutoffs: ignores wall-clock `scanned_at` and sentinel dates when in-game dates exist. */
function comparableDate(pt: HistoryPoint, hasGameDates: boolean): string | null {
  return hasGameDates ? validGameDate(pt.game_date) : pt.scanned_at.slice(0, 10);
}

/** Timeframes supported by `points` (bounded ranges require a snapshot at or before the cutoff). */
export function availableProgressRanges(points: HistoryPoint[]): ProgressRange[] {
  if (points.length < 2) return ["all"];
  const hasGameDates = points.some((p) => validGameDate(p.game_date) != null);
  let latest: string | null = null;
  for (let i = points.length - 1; i >= 0; i--) {
    const d = comparableDate(points[i], hasGameDates);
    if (d) {
      latest = d;
      break;
    }
  }
  if (!latest) return ["all"];
  const out: ProgressRange[] = [];
  for (const [key, months] of [
    ["3m", 3],
    ["6m", 6],
    ["1y", 12],
  ] as const) {
    const cutoff = subtractMonths(latest, months);
    const hasBase = points.some((p, idx) => {
      if (idx === points.length - 1) return false;
      const d = comparableDate(p, hasGameDates);
      return d != null && d <= cutoff;
    });
    if (hasBase) out.push(key);
  }
  out.push("all");
  return out;
}

/**
 * Filters chronological history points to the chosen range relative to the latest point's date.
 * Always keeps at least the last point before the cutoff (if one exists) so the chart shows the baseline entering the window.
 */
export function filterHistory(points: HistoryPoint[], range: ProgressRange): HistoryPoint[] {
  if (range === "all" || points.length <= 1) return points;
  const months = range === "3m" ? 3 : range === "6m" ? 6 : 12;
  const hasGameDates = points.some((p) => validGameDate(p.game_date) != null);
  let latest: string | null = null;
  for (let i = points.length - 1; i >= 0; i--) {
    const d = comparableDate(points[i], hasGameDates);
    if (d) {
      latest = d;
      break;
    }
  }
  if (!latest) return points;
  const cutoff = subtractMonths(latest, months);
  const firstIn = points.findIndex((p) => {
    const d = comparableDate(p, hasGameDates);
    return d != null && d >= cutoff;
  });
  if (firstIn <= 0) return points;
  // Include one anchor point immediately before the cutoff so growth across the boundary is visible
  return points.slice(firstIn - 1);
}

export interface AttrChangeSummary {
  attribute: string;
  oldValue: number;
  newValue: number;
  delta: number;
}

function attrChangeDate(c: AttributeChange): string {
  return validGameDate(c.game_date) ?? c.scanned_at.slice(0, 10);
}

/**
 * Aggregates chronological attribute changes into net per-attribute deltas over `range` relative to `latestDate`
 * (or the latest change date if omitted). Zero-net changes are excluded; sorted by |delta| desc, gains first.
 */
export function summarizeAttributeChanges(
  changes: AttributeChange[],
  range: ProgressRange,
  latestDate?: string,
): AttrChangeSummary[] {
  if (changes.length === 0) return [];
  let filtered = changes;
  if (range !== "all") {
    const months = range === "3m" ? 3 : range === "6m" ? 6 : 12;
    const ref = latestDate ?? attrChangeDate(changes[changes.length - 1]);
    const cutoff = subtractMonths(ref, months);
    filtered = changes.filter((c) => attrChangeDate(c) >= cutoff);
  }
  const byAttr = new Map<string, { oldValue: number; newValue: number }>();
  for (const c of filtered) {
    const existing = byAttr.get(c.attribute);
    if (existing) {
      existing.newValue = c.new_value;
    } else {
      byAttr.set(c.attribute, { oldValue: c.old_value, newValue: c.new_value });
    }
  }
  const out: AttrChangeSummary[] = [];
  for (const [attribute, { oldValue, newValue }] of byAttr) {
    const delta = newValue - oldValue;
    if (delta !== 0) {
      out.push({ attribute, oldValue, newValue, delta });
    }
  }
  out.sort((a, b) => Math.abs(b.delta) - Math.abs(a.delta) || b.delta - a.delta || a.attribute.localeCompare(b.attribute));
  return out;
}

/** Map of attribute key -> net change over the full save, for inline profile badges. */
export function attributeDeltaMap(changes: AttributeChange[]): Map<string, AttrChangeSummary> {
  const m = new Map<string, AttrChangeSummary>();
  for (const s of summarizeAttributeChanges(changes, "all")) {
    m.set(s.attribute, s);
  }
  return m;
}

export interface ProgressSummary {
  firstDate: string;
  latestDate: string;
  caStart: number;
  caEnd: number;
  caDelta: number;
  paEnd: number;
  paHeadroom: number;
  paPct: number;
  valueStart: number | null;
  valueEnd: number | null;
  valueDelta: number | null;
  clubMoves: number;
  scanCount: number;
}

/** Computes headline KPIs for a chronological list of history points (returns null if empty). */
export function summarizeProgress(points: HistoryPoint[]): ProgressSummary | null {
  if (points.length === 0) return null;
  const first = points[0];
  const last = points[points.length - 1];
  let clubMoves = 0;
  for (let i = 1; i < points.length; i++) {
    if (points[i].club !== points[i - 1].club) clubMoves++;
  }
  const valueDelta = first.value != null && last.value != null ? last.value - first.value : null;
  const paHeadroom = Math.max(0, last.pa - last.ca);
  const paPct = last.pa > 0 ? Math.min(100, Math.round((last.ca / last.pa) * 100)) : 0;
  return {
    firstDate: pointDate(first),
    latestDate: pointDate(last),
    caStart: first.ca,
    caEnd: last.ca,
    caDelta: last.ca - first.ca,
    paEnd: last.pa,
    paHeadroom,
    paPct,
    valueStart: first.value,
    valueEnd: last.value,
    valueDelta,
    clubMoves,
    scanCount: points.length,
  };
}

export interface ChartPoint {
  x: number;
  y: number;
  caDelta: number | null;
  point: HistoryPoint;
}

export interface ChartGeometry {
  width: number;
  height: number;
  padLeft: number;
  padRight: number;
  padTop: number;
  padBottom: number;
  minY: number;
  maxY: number;
  paY: number;
  paValue: number;
  yTicks: { value: number; y: number }[];
  points: ChartPoint[];
  linePoints: string;
  areaPath: string;
}

/** Maps chronological history points into SVG coordinates for the CA progression chart. */
export function buildChartGeometry(
  points: HistoryPoint[],
  width = 760,
  height = 210,
): ChartGeometry | null {
  if (points.length === 0) return null;
  const padLeft = 48;
  const padRight = 24;
  const padTop = 26;
  const padBottom = 32;
  const plotW = width - padLeft - padRight;
  const plotH = height - padTop - padBottom;

  const lastPa = points[points.length - 1].pa;
  const cas = points.map((p) => p.ca);
  const rawMin = Math.min(...cas);
  const rawMax = Math.max(...cas, lastPa);
  const span = Math.max(10, rawMax - rawMin);
  const minY = Math.max(0, Math.floor((rawMin - span * 0.15) / 5) * 5);
  const maxY = Math.min(200, Math.ceil((rawMax + span * 0.1) / 5) * 5);
  const ySpan = Math.max(5, maxY - minY);

  const toY = (v: number) => padTop + plotH - ((v - minY) / ySpan) * plotH;

  // Space points proportionally by calendar date when dates differ, else evenly
  const times = points.map((p) => Date.parse(pointDate(p)));
  const validTimes = times.every((t) => Number.isFinite(t));
  const tMin = validTimes ? Math.min(...times) : 0;
  const tMax = validTimes ? Math.max(...times) : 0;
  const tSpan = tMax - tMin;

  const mapped: ChartPoint[] = points.map((point, idx) => {
    const frac =
      points.length === 1
        ? 0.5
        : validTimes && tSpan > 0
          ? (times[idx] - tMin) / tSpan
          : idx / (points.length - 1);
    return {
      x: Math.round((padLeft + frac * plotW) * 10) / 10,
      y: Math.round(toY(point.ca) * 10) / 10,
      caDelta: idx === 0 ? null : point.ca - points[idx - 1].ca,
      point,
    };
  });

  const linePoints = mapped.map((p) => `${p.x},${p.y}`).join(" ");
  const baselineY = padTop + plotH;
  const areaPath =
    mapped.length >= 2
      ? `M ${mapped[0].x} ${mapped[0].y} ` +
        mapped
          .slice(1)
          .map((p) => `L ${p.x} ${p.y}`)
          .join(" ") +
        ` L ${mapped[mapped.length - 1].x} ${baselineY} L ${mapped[0].x} ${baselineY} Z`
      : "";

  const mid = Math.round((minY + maxY) / 2);
  const yTicks = [maxY, mid, minY].map((value) => ({ value, y: Math.round(toY(value) * 10) / 10 }));

  return {
    width,
    height,
    padLeft,
    padRight,
    padTop,
    padBottom,
    minY,
    maxY,
    paY: Math.round(toY(lastPa) * 10) / 10,
    paValue: lastPa,
    yTicks,
    points: mapped,
    linePoints,
    areaPath,
  };
}
