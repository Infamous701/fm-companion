import { useEffect, useMemo, useState } from "react";
import type { DevelopmentRange, SquadDevelopmentView, SquadMoverRow } from "../bindings";
import { t } from "../i18n";
import { ListPhoto } from "./Badge";
import { CompareButton } from "./CompareButton";
import { SquadDevelopmentSkeleton } from "./SquadSkeletons";
import { Star } from "./Star";
import { useApp } from "../lib/context";
import {
  DEVELOPMENT_RANGES,
  DEVELOPMENT_SCOPES,
  filterByScope,
  formatAttrName,
  paPercent,
  shortAttrName,
  sortMovers,
  splitMovers,
  summarizeDevelopment,
  type DevelopmentScope,
  type DevelopmentSortKey,
} from "../lib/development";
import { formatDate } from "../lib/format";
import { formatMoney } from "../lib/money";
import { abilityBand } from "../lib/ratings";
import { useRefreshPulse } from "../lib/useRefreshPulse";

function fmtSigned(n: number): string {
  return n > 0 ? `+${n}` : n < 0 ? `−${Math.abs(n)}` : "0";
}

function deltaClass(n: number): string {
  return n > 0 ? "dev-up" : n < 0 ? "dev-down" : "muted";
}

function fmtMoneyDelta(delta: number | null, money: ReturnType<typeof useApp>["money"]): string {
  if (delta == null) return "—";
  if (delta === 0) return "0";
  const sign = delta > 0 ? "+" : "−";
  return `${sign}${formatMoney(Math.abs(delta), money)}`;
}

const RANGE_WORDS: Record<Exclude<DevelopmentRange, "all">, string> = {
  "3m": "3 months",
  "6m": "6 months",
  "1y": "1 year",
};

/**
 * Squad Development section rendered below the Pitch + Depth/Targets cards on the Squad -> Players tab.
 * Compact inline header bar (Option 2), side-by-side Risers & Fallers cards, and sortable All Players table.
 */
export function SquadDevelopment({
  data,
  loading,
  error,
  range,
  onRange,
  onRetry,
  onOpen,
}: {
  data: SquadDevelopmentView | null;
  loading: boolean;
  error: string | null;
  range: DevelopmentRange;
  onRange: (r: DevelopmentRange) => void;
  onRetry: () => void;
  onOpen: (uid: number) => void;
}) {
  const { money } = useApp();
  const [scope, setScope] = useState<DevelopmentScope>("all");
  const [sortKey, setSortKey] = useState<DevelopmentSortKey>("ca_delta");
  const [sortDesc, setSortDesc] = useState(true);
  const [showTable, setShowTable] = useState(true);
  const [changedOnly, setChangedOnly] = useState(false);
  const [search, setSearch] = useState("");

  const availableRanges = useMemo(
    () => new Set<DevelopmentRange>(data?.available_ranges ?? []),
    [data?.available_ranges],
  );
  const hasHistory = (data?.scan_count ?? 0) >= 2;
  const activeRange: DevelopmentRange =
    hasHistory && availableRanges.has(range) ? range : "all";

  // If the selected range is no longer supported by this save's scan span, snap back to All.
  useEffect(() => {
    if (hasHistory && !availableRanges.has(range) && availableRanges.has("all")) {
      onRange("all");
    }
  }, [hasHistory, availableRanges, range, onRange]);

  const scoped = useMemo(() => (data ? filterByScope(data.players, scope) : []), [data, scope]);
  const summary = useMemo(() => summarizeDevelopment(scoped), [scoped]);
  const { risers, fallers } = useMemo(() => splitMovers(scoped), [scoped]);
  const moversRefresh = useRefreshPulse([scope, data], !loading && data !== null);
  const dateRefresh = useRefreshPulse([data?.from_date, data?.to_date], !loading && data !== null);
  const tableRefresh = useRefreshPulse(
    [scope, data, changedOnly, sortKey, sortDesc, money.currency],
    !loading && data !== null,
  );
  const cardRefresh = useRefreshPulse([scope, data, changedOnly], !loading && data !== null);
  const updating = loading && data !== null;
  const tableRows = useMemo(() => {
    let rows = scoped;
    if (changedOnly) {
      rows = rows.filter(
        (p) => p.ca_delta !== 0 || p.attr_net !== 0 || (p.value_delta != null && p.value_delta !== 0),
      );
    }
    const q = search.trim().toLowerCase();
    if (q) {
      rows = rows.filter(
        (p) =>
          p.name.toLowerCase().includes(q) ||
          (p.position && p.position.toLowerCase().includes(q)) ||
          (p.loan_club && p.loan_club.toLowerCase().includes(q)),
      );
    }
    return sortMovers(rows, sortKey, sortDesc);
  }, [scoped, changedOnly, search, sortKey, sortDesc]);

  const toggleSort = (key: DevelopmentSortKey) => {
    if (sortKey === key) {
      setSortDesc((d) => !d);
    } else {
      setSortKey(key);
      setSortDesc(key !== "name" && key !== "age");
    }
  };

  const sortIndicator = (key: DevelopmentSortKey) =>
    sortKey === key ? (sortDesc ? " ↓" : " ↑") : "";

  const dateSpan =
    data?.from_date && data?.to_date && data.from_date !== data.to_date
      ? `${formatDate(data.from_date)} → ${formatDate(data.to_date)}`
      : data?.to_date
        ? formatDate(data.to_date)
        : null;

  return (
    <section className="dev-section" aria-label="Squad development">
      <div className="card dev-overview-card" data-card-refresh={cardRefresh}>
        <div className="dev-head">
          <div className="dev-head-left">
            <h3>{t("screens:squadViews.devTitle")}</h3>
            {data && data.scan_count >= 2 && (
              <div className="dev-inline-stats data-updating-target" data-refresh={moversRefresh} data-updating={updating ? "true" : undefined}>
                <span>
                  <strong className="dev-up">{summary.risers}↑</strong>
                  {" / "}
                  <strong className="dev-down">{summary.fallers}↓</strong>{" "}
                  <span className="muted">({summary.total})</span>
                </span>
                {summary.biggestGain && (
                  <>
                    <span className="dev-sep" aria-hidden="true">·</span>
                    <span>
                      <span className="muted">Top gain</span>{" "}
                      <button
                        type="button"
                        className="link-button dev-inline-link"
                        onClick={() => onOpen(summary.biggestGain!.uid)}
                      >
                        {summary.biggestGain.name}
                      </button>{" "}
                      <strong className="dev-up">{fmtSigned(summary.biggestGain.ca_delta)}</strong>
                    </span>
                  </>
                )}
                {summary.biggestDrop && (
                  <>
                    <span className="dev-sep" aria-hidden="true">·</span>
                    <span>
                      <span className="muted">Top drop</span>{" "}
                      <button
                        type="button"
                        className="link-button dev-inline-link"
                        onClick={() => onOpen(summary.biggestDrop!.uid)}
                      >
                        {summary.biggestDrop.name}
                      </button>{" "}
                      <strong className="dev-down">{fmtSigned(summary.biggestDrop.ca_delta)}</strong>
                    </span>
                  </>
                )}
                {summary.biggestValueGain && summary.biggestValueGain.value_delta != null && (
                  <>
                    <span className="dev-sep" aria-hidden="true">·</span>
                    <span>
                      <span className="muted">Top value</span>{" "}
                      <button
                        type="button"
                        className="link-button dev-inline-link"
                        onClick={() => onOpen(summary.biggestValueGain!.uid)}
                      >
                        {summary.biggestValueGain.name}
                      </button>{" "}
                      <strong className="dev-up">
                        {fmtMoneyDelta(summary.biggestValueGain.value_delta, money)}
                      </strong>
                    </span>
                  </>
                )}
                {summary.biggestValueDrop && summary.biggestValueDrop.value_delta != null && (
                  <>
                    <span className="dev-sep" aria-hidden="true">·</span>
                    <span>
                      <span className="muted">Value drop</span>{" "}
                      <button
                        type="button"
                        className="link-button dev-inline-link"
                        onClick={() => onOpen(summary.biggestValueDrop!.uid)}
                      >
                        {summary.biggestValueDrop.name}
                      </button>{" "}
                      <strong className="dev-down">
                        {fmtMoneyDelta(summary.biggestValueDrop.value_delta, money)}
                      </strong>
                    </span>
                  </>
                )}
                {summary.totalValueDelta != null && summary.totalValueDelta !== 0 && (
                  <>
                    <span className="dev-sep" aria-hidden="true">·</span>
                    <span>
                      <span className="muted">Net value</span>{" "}
                      <strong className={deltaClass(summary.totalValueDelta)}>
                        {fmtMoneyDelta(summary.totalValueDelta, money)}
                      </strong>
                    </span>
                  </>
                )}
                {summary.playersWithAttrChanges > 0 && (
                  <>
                    <span className="dev-sep" aria-hidden="true">·</span>
                    <span>
                      <span className="muted">Net attrs</span>{" "}
                      <strong className={deltaClass(summary.totalAttrNet)}>
                        {fmtSigned(summary.totalAttrNet)}
                      </strong>
                    </span>
                  </>
                )}
              </div>
            )}
          </div>

          <div className="dev-controls">
            <div className="squad-switch" role="group" aria-label="Team scope">
              {DEVELOPMENT_SCOPES.map((s) => (
                <button
                  key={s.key}
                  type="button"
                  aria-pressed={scope === s.key}
                  onClick={() => setScope(s.key)}
                >
                  {s.label}
                </button>
              ))}
            </div>
            <div className="dev-range-group">
              {dateSpan && (
                <span className="dev-date-span" data-refresh-fade={dateRefresh} title="Scan date window">
                  {dateSpan}
                </span>
              )}
              <div className="squad-switch" role="group" aria-label="Development timeframe">
                {DEVELOPMENT_RANGES.map((r) => {
                  const enabled = hasHistory && availableRanges.has(r.key);
                  const tip =
                    r.key === "all"
                      ? enabled
                        ? "Full scan history in this save"
                        : "Needs at least two scans in this save"
                      : enabled
                        ? `Changes over the last ${RANGE_WORDS[r.key]}`
                        : `Needs scans spanning at least ${RANGE_WORDS[r.key]}`;
                  return (
                    <button
                      key={r.key}
                      type="button"
                      aria-pressed={activeRange === r.key}
                      disabled={!enabled}
                      title={tip}
                      onClick={() => onRange(r.key)}
                    >
                      {r.label}
                    </button>
                  );
                })}
              </div>
            </div>
          </div>
        </div>

        {error ? (
          <div className="dev-empty" role="alert">
            <p className="muted">{error}</p>
            <button type="button" className="btn" onClick={onRetry}>
              Try again
            </button>
          </div>
        ) : loading && !data ? (
          <SquadDevelopmentSkeleton />
        ) : !data || data.scan_count < 2 ? (
          <div className="dev-empty">
            <p className="muted">
              Growth tracking needs at least two scans of this save. Run another scan as the season progresses to see
              CA, value, and attribute movers across your squad and loanees.
            </p>
          </div>
        ) : (
          <div
            className="dev-movers-split data-updating-target"
            data-refresh={moversRefresh}
            data-updating={updating ? "true" : undefined}
          >
            <MoverColumn
              title="Improved"
              emptyText="No players improved in this window."
              players={risers}
              money={money}
              onOpen={onOpen}
            />
            <MoverColumn
              title="Declined"
              emptyText="No players declined in this window."
              players={fallers}
              money={money}
              onOpen={onOpen}
            />
          </div>
        )}

        {data && data.scan_count >= 2 && (
          <div className="dev-table-section" role="region" aria-label="Squad growth table">
            <div className="dev-table-head">
              <div className="dev-head-title">
                <h4>
                  All Players <span className="dev-count">({tableRows.length})</span>
                </h4>
                <span className="dev-sub">click any header to sort</span>
              </div>
              <div className="dev-table-tools">
                <input
                  type="search"
                  className="dev-search"
                  placeholder="Filter player, pos, loan…"
                  value={search}
                  onChange={(e) => setSearch(e.target.value)}
                  aria-label="Filter squad development table"
                />
                <button
                  type="button"
                  className={`btn dev-toggle-btn${changedOnly ? " primary" : ""}`}
                  aria-pressed={changedOnly}
                  onClick={() => setChangedOnly((v) => !v)}
                >
                  Changed only
                </button>
                <button
                  type="button"
                  className="btn dev-toggle-btn"
                  aria-expanded={showTable}
                  onClick={() => setShowTable((v) => !v)}
                >
                  {showTable ? "Hide table" : "Show table"}
                </button>
              </div>
            </div>
            {showTable && (
              <div className="dev-table-wrap data-updating-target" data-updating={updating ? "true" : undefined}>
                <table className="dev-table">
                  <thead>
                    <tr>
                      <th>
                        <button type="button" className="dev-sort" onClick={() => toggleSort("name")}>
                          Player{sortIndicator("name")}
                        </button>
                      </th>
                      <th className="num">
                        <button type="button" className="dev-sort" onClick={() => toggleSort("age")}>
                          Age{sortIndicator("age")}
                        </button>
                      </th>
                      <th className="num">
                        <button type="button" className="dev-sort" onClick={() => toggleSort("ca")}>
                          CA{sortIndicator("ca")}
                        </button>
                      </th>
                      <th className="num">
                        <button type="button" className="dev-sort" onClick={() => toggleSort("ca_delta")}>
                          CA Δ{sortIndicator("ca_delta")}
                        </button>
                      </th>
                      <th className="num">
                        <button type="button" className="dev-sort" onClick={() => toggleSort("forecast_ca")}>
                          3Y{sortIndicator("forecast_ca")}
                        </button>
                      </th>
                      <th className="num">
                        <button type="button" className="dev-sort" onClick={() => toggleSort("pa")}>
                          PA{sortIndicator("pa")}
                        </button>
                      </th>
                      <th className="dev-bar-col">PA Progress</th>
                      <th className="num">
                        <button type="button" className="dev-sort" onClick={() => toggleSort("value")}>
                          Value{sortIndicator("value")}
                        </button>
                      </th>
                      <th className="num">
                        <button type="button" className="dev-sort" onClick={() => toggleSort("value_delta")}>
                          Value Δ{sortIndicator("value_delta")}
                        </button>
                      </th>
                      <th className="num">
                        <button type="button" className="dev-sort" onClick={() => toggleSort("attr_net")}>
                          Attrs Δ{sortIndicator("attr_net")}
                        </button>
                      </th>
                      <th>Top Attribute Changes</th>
                    </tr>
                  </thead>
                  <tbody data-refresh={tableRefresh}>
                    {tableRows.map((p) => {
                      const pct = paPercent(p.ca, p.pa);
                      const headroom = Math.max(0, p.pa - p.ca);
                      return (
                        <tr key={p.uid} onClick={() => onOpen(p.uid)} className="dev-row">
                          <td className="dev-player-cell">
                            <span className="dev-actions" onClick={(e) => e.stopPropagation()}>
                              <CompareButton uid={p.uid} name={p.name} kind="player" />
                              <Star uid={p.uid} name={p.name} />
                            </span>
                            <ListPhoto uid={p.uid} name={p.name} />
                            <div className="dev-player-info">
                              <span className="dev-player-name">{p.name}</span>
                              <span className="dev-player-meta">
                                {p.position ?? "—"}
                                {p.on_loan
                                  ? ` · Loan (${p.loan_club ?? "away"})`
                                  : p.team_type != null && p.team_type > 0
                                    ? " · Youth"
                                    : ""}
                              </span>
                            </div>
                          </td>
                          <td className="num">{p.age ?? "—"}</td>
                          <td className={`num val ${abilityBand(p.ca)}`}>{p.ca}</td>
                          <td className={`num dev-delta ${deltaClass(p.ca_delta)}`}>{fmtSigned(p.ca_delta)}</td>
                          <td className="num muted">{p.forecast_ca ?? "—"}</td>
                          <td className={`num val ${abilityBand(p.pa)}`}>{p.pa}</td>
                          <td className="dev-bar-cell" title={`${pct}% of PA (${headroom} headroom left)`}>
                            <div className="dev-pa-track">
                              <div className="dev-pa-fill" style={{ width: `${pct}%` }} />
                            </div>
                            <span className="dev-pa-pct">{pct}%</span>
                          </td>
                          <td className="num muted">{p.value != null ? formatMoney(p.value, money) : "—"}</td>
                          <td className={`num ${p.value_delta != null ? deltaClass(p.value_delta) : "muted"}`}>
                            {fmtMoneyDelta(p.value_delta, money)}
                          </td>
                          <td className={`num dev-delta ${deltaClass(p.attr_net)}`}>
                            {p.attr_net !== 0 ? fmtSigned(p.attr_net) : "—"}
                          </td>
                          <td>
                            <AttrPills changes={p.top_attr_changes} />
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </div>
        )}
      </div>
    </section>
  );
}

function MoverColumn({
  title,
  emptyText,
  players,
  money,
  onOpen,
}: {
  title: string;
  emptyText: string;
  players: SquadMoverRow[];
  money: ReturnType<typeof useApp>["money"];
  onOpen: (uid: number) => void;
}) {
  return (
    <div className="dev-mover-col" aria-label={title}>
      <div className="dev-card-head">
        <h4>
          {title} <span className="dev-count">({players.length})</span>
        </h4>
      </div>
      {players.length === 0 ? (
        <p className="muted dev-empty-small">{emptyText}</p>
      ) : (
        <ul className="dev-mover-list">
          {players.map((p) => {
            const startCa = p.ca - p.ca_delta;
            const pct = paPercent(p.ca, p.pa);
            const headroom = Math.max(0, p.pa - p.ca);
            return (
              <li key={p.uid} className="dev-mover-item" onClick={() => onOpen(p.uid)}>
                <div className="dev-mover-left">
                  <span className="dev-actions" onClick={(e) => e.stopPropagation()}>
                    <CompareButton uid={p.uid} name={p.name} kind="player" />
                    <Star uid={p.uid} name={p.name} />
                  </span>
                  <ListPhoto uid={p.uid} name={p.name} />
                  <div className="dev-mover-id">
                    <span className="dev-player-name">{p.name}</span>
                    <span className="dev-player-meta">
                      {p.position ?? "—"} · {p.age ?? "?"}y
                      {p.on_loan
                        ? ` · Loan (${p.loan_club ?? "away"})`
                        : p.team_type != null && p.team_type > 0
                          ? " · Youth"
                          : ""}
                    </span>
                  </div>
                </div>
                <div className="dev-mover-progress" title={`${pct}% of PA (${headroom} headroom left)`}>
                  <div className="dev-mover-progress-meta">
                    <span>
                      CA <span className="muted">{startCa} →</span>{" "}
                      <strong className={`val ${abilityBand(p.ca)}`}>{p.ca}</strong>{" "}
                      <span className="muted">({pct}%)</span>
                    </span>
                    <span className="muted">
                      {p.forecast_ca != null ? `3Y ${p.forecast_ca} · ` : ""}PA {p.pa}
                    </span>
                  </div>
                  <div className="dev-pa-track">
                    {p.forecast_ca != null && p.forecast_ca > p.ca && (
                      <div
                        className="dev-pa-forecast"
                        style={{ width: `${paPercent(p.forecast_ca, p.pa)}%` }}
                      />
                    )}
                    <div className="dev-pa-fill" style={{ width: `${pct}%` }} />
                  </div>
                  {p.top_attr_changes.length > 0 && <AttrPills changes={p.top_attr_changes} />}
                </div>
                <div className="dev-mover-right">
                  <span className={`dev-badge ${deltaClass(p.ca_delta)}`}>{fmtSigned(p.ca_delta)} CA</span>
                  <span className="dev-val-pair">
                    {p.value != null && <span className="muted">{formatMoney(p.value, money)}</span>}
                    {p.value_delta != null && p.value_delta !== 0 && (
                      <span className={`dev-val-delta ${deltaClass(p.value_delta)}`}>
                        {fmtMoneyDelta(p.value_delta, money)}
                      </span>
                    )}
                  </span>
                </div>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}

function AttrPills({ changes }: { changes: SquadMoverRow["top_attr_changes"] }) {
  if (changes.length === 0) return <span className="muted dev-no-attr">—</span>;
  return (
    <span className="dev-attr-pills">
      {changes.map((c) => (
        <span
          key={c.attribute}
          className={`dev-attr-pill ${c.delta > 0 ? "up" : "down"}`}
          title={`${formatAttrName(c.attribute)}: ${c.old_value} → ${c.new_value} (${fmtSigned(c.delta)})`}
        >
          {shortAttrName(c.attribute)} {fmtSigned(c.delta)}
        </span>
      ))}
    </span>
  );
}
