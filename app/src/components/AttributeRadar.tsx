import { ratingBand } from "../lib/ratings";
import { radarPoint, radarPolygon } from "../lib/radar";

export type RadarVariant =
  | "player"
  | "ghost"
  | "league"
  | "my-league"
  | "cmp-0"
  | "cmp-1"
  | "cmp-2"
  | "cmp-3"
  | "cmp-4";

export interface RadarSeries {
  id: string;
  label: string;
  values: number[];
  /** CSS modifier class for polygon stroke/fill styling. */
  variant: RadarVariant;
}

export interface RadarAxisLabel {
  key: string;
  label: string;
  /** Optional numeric value displayed beside the axis label (omit for multi-player comparisons). */
  value?: number;
  /** Optional hover tooltip explaining the axis or showing per-series values. */
  tip?: string;
}

const CX = 190;
const CY = 148;
const MAX_R = 96;
const RINGS = [5, 10, 15, 20];

/**
 * FM-style 8-axis SVG attribute octagon.
 * Supports 1+ overlaid series (Player solid polygon, optional CA ghost or League / My League dashed polygons)
 * with clean untruncated labels and color-coded numeric scores.
 */
export function AttributeRadar({
  axes,
  series,
  showLegend = false,
  legendPosition = "bottom",
  hiddenIds,
  onToggleSeries,
}: {
  axes: RadarAxisLabel[];
  series: RadarSeries[];
  showLegend?: boolean;
  legendPosition?: "bottom" | "side";
  hiddenIds?: ReadonlySet<string>;
  onToggleSeries?: (id: string) => void;
}) {
  const n = axes.length;
  if (n < 3) return null;
  const visibleSeries = hiddenIds ? series.filter((s) => !hiddenIds.has(s.id)) : series;

  return (
    <div className={legendPosition === "side" ? "radar-wrap legend-side" : "radar-wrap"}>
      <svg
        className="radar-svg"
        viewBox="0 0 380 296"
        role="img"
        aria-label="Attribute radar chart"
      >
        {/* Concentric octagon rings */}
        {RINGS.map((ring) => (
          <polygon
            key={ring}
            points={radarPolygon(Array(n).fill(ring), CX, CY, MAX_R)}
            className={ring === 20 ? "radar-ring outer" : "radar-ring"}
          />
        ))}

        {/* Radial spokes */}
        {axes.map((a, i) => {
          const end = radarPoint(CX, CY, MAX_R, i, n);
          return <line key={a.key} x1={CX} y1={CY} x2={end.x} y2={end.y} className="radar-spoke" />;
        })}

        {/* Overlaid polygons (draw secondary overlays first so primary player polygon sits crisp on top) */}
        {visibleSeries.map((s) => {
          const drawDots = s.variant === "player" || s.variant.startsWith("cmp-");
          return (
            <g key={s.id} className={`radar-series ${s.variant}`}>
              <polygon points={radarPolygon(s.values, CX, CY, MAX_R)} className="radar-poly" />
              {drawDots &&
                s.values.map((v, i) => {
                  const pt = radarPoint(CX, CY, (MAX_R * Math.max(0, Math.min(20, v))) / 20, i, n);
                  return <circle key={axes[i]?.key ?? i} cx={pt.x} cy={pt.y} r={3.2} className="radar-dot" />;
                })}
            </g>
          );
        })}

        {/* Axis labels + optional color-coded numeric score */}
        {axes.map((a, i) => {
          const angle = -Math.PI / 2 + (i * 2 * Math.PI) / n;
          const cos = Math.cos(angle);
          const sin = Math.sin(angle);
          const lx = Math.round((CX + (MAX_R + 18) * cos) * 10) / 10;
          const ly = Math.round((CY + (MAX_R + 16) * sin) * 10) / 10;
          const anchor = Math.abs(cos) < 0.15 ? "middle" : cos > 0 ? "start" : "end";
          const isTopOrBottom = Math.abs(cos) < 0.15;

          if (a.value == null) {
            return (
              <g key={a.key} className="radar-lbl-group">
                {a.tip && <title>{a.tip}</title>}
                <text
                  x={lx}
                  y={isTopOrBottom ? (sin < 0 ? ly - 2 : ly + 12) : ly + 4}
                  textAnchor={anchor}
                  className="radar-lbl"
                >
                  {a.label}
                </text>
              </g>
            );
          }

          const rounded = Math.round(a.value);
          const band = ratingBand(rounded);

          return (
            <g key={a.key} className="radar-lbl-group">
              {a.tip && <title>{a.tip}</title>}
              {isTopOrBottom ? (
                <>
                  <text
                    x={lx}
                    y={sin < 0 ? ly - 10 : ly + 22}
                    textAnchor="middle"
                    className="radar-lbl"
                  >
                    {a.label}
                  </text>
                  <text
                    x={lx}
                    y={sin < 0 ? ly + 5 : ly + 7}
                    textAnchor="middle"
                    className={`radar-score ${band}`}
                  >
                    {rounded}
                  </text>
                </>
              ) : cos > 0 ? (
                <text x={lx} y={ly + 4} textAnchor={anchor} className="radar-lbl">
                  <tspan className={`radar-score ${band}`}>{rounded}</tspan>
                  {"  "}
                  {a.label}
                </text>
              ) : (
                <text x={lx} y={ly + 4} textAnchor={anchor} className="radar-lbl">
                  {a.label}
                  {"  "}
                  <tspan className={`radar-score ${band}`}>{rounded}</tspan>
                </text>
              )}
            </g>
          );
        })}
      </svg>

      {showLegend && series.length > 1 && (
        <div className="radar-legend">
          {series.map((s) => {
            const off = hiddenIds?.has(s.id) ?? false;
            return onToggleSeries ? (
              <button
                key={s.id}
                type="button"
                className={`radar-leg-item radar-leg-btn ${s.variant}${off ? " off" : ""}`}
                aria-pressed={!off}
                onClick={() => onToggleSeries(s.id)}
                title={off ? `Show ${s.label} on chart` : `Hide ${s.label} on chart`}
              >
                <i className="radar-swatch" aria-hidden="true" />
                {s.label}
              </button>
            ) : (
              <span key={s.id} className={`radar-leg-item ${s.variant}`}>
                <i className="radar-swatch" aria-hidden="true" />
                {s.label}
              </span>
            );
          })}
        </div>
      )}
    </div>
  );
}
