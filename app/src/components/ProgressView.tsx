import { useMemo, useState } from "react";
import type { AttributeChange, HistoryPoint } from "../bindings";
import { attributeLabel } from "../lib/groups";
import { useApp } from "../lib/context";
import { formatDate } from "../lib/format";
import { formatMoney } from "../lib/money";
import {
  availableProgressRanges,
  buildChartGeometry,
  filterHistory,
  pointDate,
  PROGRESS_RANGES,
  summarizeAttributeChanges,
  summarizeProgress,
  type ProgressRange,
} from "../lib/progress";
import { radioGroupKeyDown } from "../lib/tabs";
import { useRefreshPulse } from "../lib/useRefreshPulse";

function fmtSigned(n: number): string {
  return n > 0 ? `+${n}` : n < 0 ? `−${Math.abs(n)}` : "0";
}

function deltaClass(n: number): string {
  return n > 0 ? "prog-up" : n < 0 ? "prog-down" : "muted";
}

const RANGE_WORDS: Record<Exclude<ProgressRange, "all">, string> = {
  "3m": "3 months",
  "6m": "6 months",
  "1y": "1 year",
};

/**
 * Player growth history tab powered by `person_snapshot` (`PlayerProfile.history`):
 * headline KPI cards, interactive SVG CA/PA progression chart, and chronological scan milestones.
 */
export function ProgressView({
  history,
  attributeHistory = [],
  currentCa,
  currentPa,
  currentClub,
}: {
  history: HistoryPoint[];
  attributeHistory?: AttributeChange[];
  currentCa: number;
  currentPa: number;
  currentClub: string | null;
}) {
  const { money } = useApp();
  const [range, setRange] = useState<ProgressRange>("all");
  const [hoveredIdx, setHoveredIdx] = useState<number | null>(null);
  const availableRanges = useMemo(() => new Set(availableProgressRanges(history)), [history]);
  const activeRange: ProgressRange = availableRanges.has(range) ? range : "all";
  const rangeRefresh = useRefreshPulse([activeRange]);

  const visible = useMemo(() => filterHistory(history, activeRange), [history, activeRange]);
  const summary = useMemo(() => summarizeProgress(visible), [visible]);
  const geom = useMemo(() => buildChartGeometry(visible), [visible]);
  const attrChanges = useMemo(
    () =>
      summarizeAttributeChanges(
        attributeHistory,
        activeRange,
        history.length > 0 ? pointDate(history[history.length - 1]) : undefined,
      ),
    [attributeHistory, activeRange, history],
  );

  if (history.length === 0) {
    return (
      <section className="card prog-empty">
        <h2>Progress</h2>
        <p className="muted">
          No scan history recorded for this player in the current save yet. Run another scan as the season progresses to
          track CA, PA, value, and club changes.
        </p>
      </section>
    );
  }

  const fmtVal = (pounds: number | null) => (pounds == null ? "—" : formatMoney(pounds, money));
  const fmtValDelta = (delta: number | null) => {
    if (delta == null) return "—";
    if (delta === 0) return "No change";
    const sign = delta > 0 ? "+" : "−";
    return `${sign}${formatMoney(Math.abs(delta), money)}`;
  };

  const activePoint =
    geom && hoveredIdx !== null && hoveredIdx < geom.points.length
      ? geom.points[hoveredIdx]
      : geom && geom.points.length > 0
        ? geom.points[geom.points.length - 1]
        : null;

  // Milestone rows newest-first with delta vs previous snapshot
  const milestones = [...visible]
    .map((pt, i) => {
      const prev = i > 0 ? visible[i - 1] : null;
      return {
        pt,
        date: pointDate(pt),
        caDelta: prev ? pt.ca - prev.ca : null,
        paDelta: prev ? pt.pa - prev.pa : null,
        valDelta: prev && pt.value != null && prev.value != null ? pt.value - prev.value : null,
        clubChanged: prev ? pt.club !== prev.club : false,
        isFirst: i === 0,
      };
    })
    .reverse();

  return (
    <div className="prog-view">
      {summary && (
        <div className="prog-kpis" data-refresh={rangeRefresh}>
          <div className="prog-kpi">
            <span className="prog-kpi-label">CA Change</span>
            <strong className={`prog-kpi-val ${deltaClass(summary.caDelta)}`}>
              {fmtSigned(summary.caDelta)} CA
            </strong>
            <span className="prog-kpi-sub">
              {summary.caStart} → {summary.caEnd} since {formatDate(summary.firstDate)}
            </span>
          </div>
          <div className="prog-kpi">
            <span className="prog-kpi-label">PA Headroom</span>
            <strong className="prog-kpi-val">
              {summary.paHeadroom > 0 ? `+${summary.paHeadroom} CA` : "At ceiling"}
            </strong>
            <span className="prog-kpi-sub">
              {summary.paPct}% of {currentPa} PA reached
            </span>
          </div>
          <div className="prog-kpi">
            <span className="prog-kpi-label">Value Change</span>
            <strong className={`prog-kpi-val ${summary.valueDelta != null ? deltaClass(summary.valueDelta) : "muted"}`}>
              {fmtValDelta(summary.valueDelta)}
            </strong>
            <span className="prog-kpi-sub">
              {fmtVal(summary.valueStart)} → {fmtVal(summary.valueEnd)}
            </span>
          </div>
          <div className="prog-kpi">
            <span className="prog-kpi-label">Club Moves</span>
            <strong className="prog-kpi-val">{summary.clubMoves}</strong>
            <span className="prog-kpi-sub">
              {currentClub ?? "Free agent"} · {summary.scanCount} {summary.scanCount === 1 ? "snapshot" : "snapshots"}
            </span>
          </div>
        </div>
      )}

      <section className="card prog-chart-card" data-card-refresh={rangeRefresh}>
        <div className="card-title">
          <h2>CA Progression</h2>
          <span className="seg" role="radiogroup" aria-label="Progress timeframe" onKeyDown={radioGroupKeyDown}>
            {PROGRESS_RANGES.map((r) => {
              const enabled = availableRanges.has(r.key);
              const on = activeRange === r.key;
              const tip =
                r.key === "all"
                  ? "Full scan history for this player"
                  : enabled
                    ? `Changes over the last ${RANGE_WORDS[r.key]}`
                    : `Needs scans spanning at least ${RANGE_WORDS[r.key]}`;
              return (
                <button
                  key={r.key}
                  type="button"
                  role="radio"
                  aria-checked={on}
                  tabIndex={on ? 0 : -1}
                  disabled={!enabled}
                  title={tip}
                  className={on ? "on" : undefined}
                  onClick={() => {
                    setRange(r.key);
                    setHoveredIdx(null);
                  }}
                >
                  {r.label}
                </button>
              );
            })}
          </span>
        </div>

        {history.length === 1 ? (
          <p className="muted small prog-single-note">
            Tracked since {formatDate(pointDate(history[0]))} (CA {currentCa}, PA {currentPa}). Run another scan as
            the season progresses to plot his growth curve.
          </p>
        ) : (
          geom && (
            <div className="prog-chart-wrap" data-refresh={rangeRefresh}>
              {activePoint && (
                <div className="prog-chart-tip">
                  <strong>{formatDate(pointDate(activePoint.point))}</strong>
                  {" · "}CA <strong>{activePoint.point.ca}</strong>
                  {activePoint.caDelta !== null && activePoint.caDelta !== 0 && (
                    <span className={deltaClass(activePoint.caDelta)}> ({fmtSigned(activePoint.caDelta)})</span>
                  )}
                  {" · "}PA {activePoint.point.pa}
                  {activePoint.point.value != null && <> · {fmtVal(activePoint.point.value)}</>}
                  {activePoint.point.club && <> · {activePoint.point.club}</>}
                </div>
              )}
              <svg
                className="prog-svg"
                viewBox={`0 0 ${geom.width} ${geom.height}`}
                role="img"
                aria-label="Player current ability progression over scans"
                onMouseLeave={() => setHoveredIdx(null)}
              >
                {/* Horizontal grid lines & Y-axis ticks */}
                {geom.yTicks.map((t) => (
                  <g key={t.value}>
                    <line
                      x1={geom.padLeft}
                      y1={t.y}
                      x2={geom.width - geom.padRight}
                      y2={t.y}
                      className="prog-grid"
                    />
                    <text x={geom.padLeft - 8} y={t.y + 4} textAnchor="end" className="prog-axis">
                      {t.value}
                    </text>
                  </g>
                ))}

                {/* PA ceiling dashed line */}
                <line
                  x1={geom.padLeft}
                  y1={geom.paY}
                  x2={geom.width - geom.padRight}
                  y2={geom.paY}
                  className="prog-pa-line"
                />
                <text x={geom.padLeft + 6} y={Math.max(12, geom.paY - 6)} className="prog-pa-label">
                  PA {geom.paValue}
                </text>

                {/* Area fill & CA polyline */}
                {geom.areaPath && <path d={geom.areaPath} className="prog-area" />}
                <polyline points={geom.linePoints} className="prog-line" />

                {/* Interactive data points */}
                {geom.points.map((p, idx) => {
                  const isActive =
                    hoveredIdx === idx || (hoveredIdx === null && idx === geom.points.length - 1);
                  return (
                    <g key={`${pointDate(p.point)}-${idx}`}>
                      <circle
                        cx={p.x}
                        cy={p.y}
                        r={isActive ? 6 : 4.5}
                        className={isActive ? "prog-pt active" : "prog-pt"}
                        onMouseEnter={() => setHoveredIdx(idx)}
                      />
                    </g>
                  );
                })}

                {/* X-axis first / middle / last date labels */}
                {geom.points.length >= 2 && (
                  <>
                    <text x={geom.points[0].x} y={geom.height - 8} textAnchor="start" className="prog-axis">
                      {formatDate(pointDate(geom.points[0].point))}
                    </text>
                    {geom.points.length >= 3 && (
                      <text
                        x={geom.points[Math.floor(geom.points.length / 2)].x}
                        y={geom.height - 8}
                        textAnchor="middle"
                        className="prog-axis"
                      >
                        {formatDate(pointDate(geom.points[Math.floor(geom.points.length / 2)].point))}
                      </text>
                    )}
                    <text
                      x={geom.points[geom.points.length - 1].x}
                      y={geom.height - 8}
                      textAnchor="end"
                      className="prog-axis"
                    >
                      {formatDate(pointDate(geom.points[geom.points.length - 1].point))}
                    </text>
                  </>
                )}
              </svg>
            </div>
          )
        )}
      </section>

      <section className="card" data-card-refresh={rangeRefresh}>
        <h2>Attribute Changes</h2>
        {attrChanges.length === 0 ? (
          <p className="muted small" data-refresh={rangeRefresh}>
            No attribute changes recorded in this window yet. Attribute diffs are tracked automatically on every new
            scan.
          </p>
        ) : (
          <div className="prog-attrs-grid" data-refresh={rangeRefresh}>
            {attrChanges.map((c) => (
              <div key={c.attribute} className="prog-attr-item">
                <span className="prog-attr-name">{attributeLabel(c.attribute)}</span>
                <span className="prog-attr-vals">
                  <span className="muted">{c.oldValue} →</span> <strong>{c.newValue}</strong>
                  <span className={`prog-attr-delta ${deltaClass(c.delta)}`}>{fmtSigned(c.delta)}</span>
                </span>
              </div>
            ))}
          </div>
        )}
      </section>

      <section className="card" data-card-refresh={rangeRefresh}>
        <h2>Scan Milestones</h2>
        <div className="prog-timeline" data-refresh={rangeRefresh}>
          {milestones.map((m, i) => (
            <div className="prog-trow" key={`${m.date}-${i}`}>
              <span className="prog-tdate">{formatDate(m.date)}</span>
              <span className="prog-tca">
                CA <strong>{m.pt.ca}</strong>
                {m.caDelta !== null && m.caDelta !== 0 ? (
                  <span className={`prog-tdelta ${deltaClass(m.caDelta)}`}> {fmtSigned(m.caDelta)}</span>
                ) : m.isFirst ? (
                  <span className="muted small"> baseline</span>
                ) : null}
              </span>
              <span className="prog-tval">
                {fmtVal(m.pt.value)}
                {m.valDelta !== null && m.valDelta !== 0 && (
                  <span className={`small ${deltaClass(m.valDelta)}`}> ({fmtValDelta(m.valDelta)})</span>
                )}
              </span>
              <span className="prog-tclub">
                {m.clubChanged ? (
                  <span className="badge info">{m.pt.club ? `Joined ${m.pt.club}` : "Became free agent"}</span>
                ) : (
                  <span className="muted">{m.pt.club ?? "Free agent"}</span>
                )}
              </span>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}
