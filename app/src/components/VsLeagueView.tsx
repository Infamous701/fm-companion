import { useEffect, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { LadderEntry, LeagueMetric, PlayerVsLeague } from "../bindings";
import { t } from "../i18n";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { useNav } from "../lib/nav";
import {
  ageDelta,
  ageYears,
  attributeColumns,
  divergingScale,
  fullRankingAsk,
  ladderRows,
  personalityColumns,
  rowMode,
  summaryColumns,
  type MetricColumn,
  type VsMode,
} from "../lib/vsLeague";
import { attributeLabel } from "../lib/groups";
import { formatWage } from "../lib/money";
import { formatMonthYear } from "../lib/format";
import { abilityBand } from "../lib/ratings";
import { radioGroupKeyDown } from "../lib/tabs";
import { titleCase } from "../lib/titleCase";
import { AttributeRadar, type RadarSeries } from "./AttributeRadar";
import { Badge } from "./Badge";
import { CompareButton } from "./CompareButton";
import { Dropdown } from "./Dropdown";
import { ArrowRightIcon } from "./Icons";
import { Star } from "./Star";
import { useRefreshPulse, type RefreshPhase } from "../lib/useRefreshPulse";
import { PlayerValue } from "./PlayerValue";

function fmtMetricVal(m: LeagueMetric, wageFmt: (p: number) => string): string {
  if (m.kind === "wage") return wageFmt(m.value);
  if (m.kind === "age") return ageYears(m.value);
  if (m.kind === "role") return m.value.toFixed(1);
  return String(Math.round(m.value));
}

function fmtMetricAvg(m: LeagueMetric, wageFmt: (p: number) => string): string {
  if (m.kind === "wage") return wageFmt(m.league_avg);
  if (m.kind === "rep") return String(Math.round(m.league_avg));
  return m.league_avg.toFixed(1);
}

function fmtDelta(m: LeagueMetric, wageFmt: (p: number) => string): string {
  if (m.kind === "age") return ageDelta(m.delta);
  if (m.kind === "rep") {
    const d = Math.round(m.delta);
    return d === 0 ? "avg" : `${d > 0 ? "+" : "−"}${Math.abs(d)}`;
  }
  if (m.kind === "wage") {
    if (Math.abs(m.delta) < 1) return "avg";
    const sign = m.delta > 0 ? "+" : "−";
    return `${sign}${wageFmt(Math.abs(m.delta))}`;
  }
  if (Math.abs(m.delta) < 0.05) return "0.0";
  const sign = m.delta > 0 ? "+" : "−";
  return `${sign}${Math.abs(m.delta).toFixed(1)}`;
}

function deltaClass(m: LeagueMetric): string {
  if (m.kind === "wage" || m.kind === "age") return "muted"; // neither higher nor lower is better
  const effective = m.kind === "attr_low" ? -m.delta : m.delta;
  if (effective >= 0.5) return "prog-up";
  if (effective <= -0.5) return "prog-down";
  return "muted";
}

/** One benchmark row. With `pick`, the row is also a radio button (the CA / Forecast / PA rows pick the tab's mode). */
function MetricRow({
  m,
  wageFmt,
  isSquad = false,
  pick,
}: {
  m: LeagueMetric;
  wageFmt: (p: number) => string;
  isSquad?: boolean;
  pick?: { on: boolean; onPick: () => void; title: string };
}) {
  const isAttr = m.kind === "attr" || m.kind === "attr_low";
  const label = isAttr ? titleCase(attributeLabel(m.label)) : m.label;
  const valPct = Math.max(0, Math.min(100, (m.value / m.max_scale) * 100));
  const avgPct = Math.max(0, Math.min(100, (m.league_avg / m.max_scale) * 100));
  const effective = m.kind === "attr_low" ? -m.delta : m.delta;
  const fillClass =
    m.kind === "wage" || m.kind === "age"
      ? "vsl-fill neutral"
      : effective >= 0.5
        ? "vsl-fill good"
        : effective <= -0.5
          ? "vsl-fill low"
          : "vsl-fill neutral";
  const rankText = m.kind === "age" ? `#${m.rank} youngest of ${m.total}` : `#${m.rank} of ${m.total}`;
  const inlineRank =
    m.kind === "age" || isSquad || m.total <= 10 ? `#${m.rank}/${m.total}` : `Top ${m.top_pct}%`;

  const body = (
    <>
      <span className="vsl-label">
        {pick && <span className="vsl-radio-dot" aria-hidden="true" />}
        <span className="vsl-label-text">{label}</span>
        {m.emphasis === "key" && <span className="vsl-tag key">key</span>}
        {m.emphasis === "preferable" && <span className="vsl-tag pref">pref</span>}
        {m.emphasis === "hidden" && <span className="vsl-tag">hidden</span>}
      </span>
      <strong className="vsl-val">{fmtMetricVal(m, wageFmt)}</strong>
      <div
        className="vsl-track"
        title={`${label}: ${fmtMetricVal(m, wageFmt)} vs ${isSquad ? "squad" : "league"} avg ${fmtMetricAvg(m, wageFmt)} (${rankText} · Top ${m.top_pct}%)`}
      >
        <div className={fillClass} style={{ width: `${valPct}%` }} />
        <span className="vsl-avg-tick" style={{ left: `${avgPct}%` }} />
      </div>
      <span
        className={`vsl-delta ${deltaClass(m)}`}
        title={`${rankText} · Top ${m.top_pct}%`}
      >
        {fmtDelta(m, wageFmt)}
        <span className="vsl-pct"> · {inlineRank}</span>
      </span>
    </>
  );
  if (!pick) return <div className="vsl-row">{body}</div>;
  return (
    <button
      type="button"
      role="radio"
      aria-checked={pick.on}
      tabIndex={pick.on ? 0 : -1}
      className={pick.on ? "vsl-row vsl-pick on" : "vsl-row vsl-pick"}
      title={pick.title}
      onClick={pick.onPick}
    >
      {body}
    </button>
  );
}

/** Diverging delta row for role attributes and personality/hidden traits: centered on peer avg, growing right (good) or left (below). */
function DivergingMetricRow({
  m,
  scale,
  wageFmt,
  isSquad = false,
}: {
  m: LeagueMetric;
  scale: number;
  wageFmt: (p: number) => string;
  isSquad?: boolean;
}) {
  const label = titleCase(attributeLabel(m.label));
  const effective = m.kind === "attr_low" ? -m.delta : m.delta;
  const widthPct = Math.min(50, (Math.abs(effective) / scale) * 50);
  const barClass =
    effective >= 0.5 ? "vsl-div-bar pos" : effective <= -0.5 ? "vsl-div-bar neg" : "vsl-div-bar neu";
  const rankText = `#${m.rank} of ${m.total}`;
  const inlineRank = isSquad || m.total <= 10 ? `#${m.rank}/${m.total}` : `Top ${m.top_pct}%`;
  const tip =
    `${label}: ${fmtMetricVal(m, wageFmt)} vs ${isSquad ? "squad" : "league"} avg ${fmtMetricAvg(m, wageFmt)} ` +
    `(${rankText} · ${inlineRank})${m.kind === "attr_low" ? " · lower is better" : ""}`;

  const markClass =
    m.emphasis === "key" ? " mark-key" : m.emphasis === "preferable" ? " mark-preferable" : "";

  return (
    <div className={`vsl-div-row${markClass}`} title={tip}>
      <span className="vsl-div-label">
        <span className="vsl-div-name">{label}</span>
        {m.kind === "attr_low" && (
          <span className="vsl-low-mark" aria-label="Lower is better">
            ↓
          </span>
        )}
      </span>
      <strong className="vsl-val">{fmtMetricVal(m, wageFmt)}</strong>
      <div className="vsl-div-track" aria-hidden="true">
        <span className="vsl-div-center" />
        <span className={barClass} style={{ width: `${Math.max(widthPct, 2)}%` }} />
      </div>
      <span className={`vsl-delta ${deltaClass(m)}`}>{fmtDelta(m, wageFmt)}</span>
    </div>
  );
}

function DivergingSplitColumns({
  columns,
  scale,
  wageFmt,
  isSquad,
}: {
  columns: MetricColumn[];
  scale: number;
  wageFmt: (p: number) => string;
  isSquad: boolean;
}) {
  return (
    <div className="vsl-div-cols data-updating-target">
      {columns.map((col, idx) => (
        <div key={col.title || idx} className="vsl-div-col">
          {col.title && (
            <div className="vsl-div-col-head">
              <span className="vsl-div-col-title">
                <span
                  className={
                    col.tag === "key"
                      ? "mark-key"
                      : col.tag === "pref"
                        ? "mark-preferable"
                        : undefined
                  }
                >
                  {col.title}
                </span>
                <span className="vsl-div-count">{col.items.length}</span>
              </span>
              <span className="vsl-div-axis" aria-hidden="true">
                − ← avg → +
              </span>
            </div>
          )}
          <div className="vsl-div-list">
            {col.items.map((m) => (
              <DivergingMetricRow key={m.key} m={m} scale={scale} wageFmt={wageFmt} isSquad={isSquad} />
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}

/**
 * "3Y" or "PA" beside a card's title while the Overall card's Forecast or PA row is picked, on the cards that
 * then use projected attributes (not Personality & Hidden, which no projection changes). Nothing for today.
 */
function ModeTag({ mode, what }: { mode: VsMode; what: string }) {
  if (mode === "now") return null;
  const basis = mode === "pa" ? "the attributes projected at PA" : "the attributes forecast in 3 years";
  return (
    <span className="vsl-mode-tag" title={`${what} use ${basis} (picked in the Overall card)`}>
      {mode === "pa" ? "PA" : "3Y"}
    </span>
  );
}

/**
 * The role ranking among the peers: the leader, then this player with one either side (the top four when he is in the
 * top three). A name opens that profile; the star puts them on a shortlist and the scale button adds them to the
 * compare tray. "Show all" opens the whole ranking in Players.
 */
function Ladder({
  entries,
  title,
  total,
  note,
  onShowAll,
  mode,
  refresh,
}: {
  entries: LadderEntry[];
  /** The tab's mode: its ability column (CA, 3-year forecast CA or PA) has the brighter heading. */
  mode: VsMode;
  title: string;
  total: number;
  note: ReactNode;
  onShowAll?: () => void;
  refresh?: RefreshPhase;
}) {
  const nav = useNav();
  const ability = (n: number | null) =>
    n == null ? <span className="vsl-ladder-num">–</span> : <span className={`vsl-ladder-num rated ${abilityBand(n)}`}>{n}</span>;
  const head = (label: string, m: VsMode) => (
    <span className={m === mode ? "vsl-ladder-num on" : "vsl-ladder-num"}>{label}</span>
  );
  return (
    <div className="vsl-ladder data-updating-target" data-refresh={refresh}>
      <h3>
        {title} <span className="muted">· {total} peers</span>
        {note && <span className="muted small"> · {note}</span>}
      </h3>
      <ol>
        <li className="vsl-ladder-head" aria-hidden="true">
          <span />
          <span />
          <span />
          <span />
          {head("CA", "now")}
          {head("3Y CA", "forecast")}
          {head("PA", "pa")}
          <span className="vsl-ladder-num">Age</span>
          <span className="vsl-ladder-num">Value</span>
          <span className="vsl-ladder-num">Contract</span>
          <span className="vsl-ladder-num">Score</span>
        </li>
        {ladderRows(entries).map((row) =>
          row.kind === "gap" ? (
            <li key={row.key} className="vsl-ladder-gap" aria-hidden="true">
              <span className="vsl-ladder-rank">⋯</span>
            </li>
          ) : (
            <li key={row.entry.person_uid} className={row.entry.is_player ? "on" : undefined}>
              <span className="vsl-ladder-rank">{row.entry.rank}</span>
              <span className="vsl-ladder-cmp">
                <CompareButton uid={row.entry.person_uid} name={row.entry.name} kind="player" size={14} />
                <Star uid={row.entry.person_uid} name={row.entry.name} size={14} />
              </span>
              <span className="vsl-ladder-name">
                {!row.entry.is_player && nav.openPlayer ? (
                  <button
                    type="button"
                    className="link-button"
                    title={`Open ${row.entry.name}'s profile`}
                    onClick={() => nav.openPlayer?.(row.entry.person_uid)}
                  >
                    {row.entry.name}
                  </button>
                ) : (
                  row.entry.name
                )}
              </span>
              <span className="vsl-ladder-club muted">
                <Badge kind="club" uid={row.entry.club_uid} name={row.entry.club_name} className="pic-inline" />
                {row.entry.club_name}
              </span>
              {ability(row.entry.ca)}
              {ability(row.entry.forecast_ca)}
              {ability(row.entry.pa)}
              <span className="vsl-ladder-num">{row.entry.age ?? "–"}</span>
              <span className="vsl-ladder-num">{row.entry.value != null ? <PlayerValue value={row.entry.value} estimate={row.entry.value_estimate} ca={row.entry.ca} /> : "–"}</span>
              <span className="vsl-ladder-num">{row.entry.contract_end ? formatMonthYear(row.entry.contract_end) : "–"}</span>
              <strong className="vsl-ladder-score">{row.entry.score.toFixed(1)}</strong>
            </li>
          ),
        )}
      </ol>
      {onShowAll && (
        <p className="vsl-ladder-all">
          <button type="button" className="link-button" onClick={onShowAll}>
            Show all {total} in Players <ArrowRightIcon />
          </button>
        </p>
      )}
    </div>
  );
}

/**
 * Player "Vs. League" tab: benchmarks CA, PA, Best Role, Wage, and key/preferable role attributes
 * against first-team positional peers in the player's division or the manager's club's division.
 */
export function VsLeagueView({
  uid,
  playerName,
  toolsSlot,
}: {
  uid: number;
  playerName: string;
  /** Where the mode, role and league switches go (the profile's tab row); above the cards when not given. */
  toolsSlot?: HTMLElement | null;
}) {
  const { money, dataVersion } = useApp();
  const { openPlayers } = useNav();
  const [target, setTarget] = useState<{ compUid?: number; mySquad: boolean }>({ mySquad: false });
  const [mode, setMode] = useState<VsMode>("now");
  const [pickedRole, setPickedRole] = useState<{ role: string; position: string } | null>(null);
  // the other league's averages on the radar: off until asked for
  const [showMyLeague, setShowMyLeague] = useState(false);
  const [data, setData] = useState<PlayerVsLeague | null>(null);
  const [loading, setLoading] = useState(true);
  const [err, setErr] = useState<string | null>(null);
  const dataRefresh = useRefreshPulse([data], !loading && data !== null);
  const radarRefresh = useRefreshPulse([data, showMyLeague], !loading && data !== null);
  const updating = loading && data !== null;

  // Reset selected target, mode, and role when stepping to another player
  useEffect(() => {
    setTarget({ mySquad: false });
    setMode("now");
    setPickedRole(null);
  }, [uid]);

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setErr(null);
    api
      .playerVsLeague(uid, target.compUid, target.mySquad, pickedRole?.role, pickedRole?.position, mode)
      .then((res) => {
        if (!cancelled) {
          setData(res);
          setLoading(false);
        }
      })
      .catch((e) => {
        if (!cancelled) {
          setErr(e instanceof Error ? e.message : String(e));
          setLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [uid, target, mode, pickedRole, dataVersion]);

  if (loading && !data) {
    return (
      <section className="card vsl-empty">
        <p className="muted">Computing division benchmarks…</p>
      </section>
    );
  }
  if (err) {
    return (
      <section className="card vsl-empty">
        <p className="muted">Could not load league comparison: {err}</p>
      </section>
    );
  }
  if (!data) {
    return (
      <section className="card vsl-empty">
        <h2>{t("screens:profile.versus")}</h2>
        <p className="muted">No division peer data available for this player (free agent with no manager club league).</p>
      </section>
    );
  }

  const wageFmt = (p: number) => formatWage(p, money);
  const strengths = data.attributes.filter((a) => a.top_pct <= 15 && a.delta > 0).slice(0, 5);
  const watchouts = data.attributes
    .filter((a) => a.emphasis === "key" && a.top_pct >= 65 && a.delta < 0)
    .slice(0, 4);

  const otherLeagueOpt = data.is_my_squad
    ? data.leagues.find((l) => !l.is_my_squad && l.is_my_club_league) ?? data.leagues.find((l) => !l.is_my_squad)
    : data.leagues.find((l) => !l.is_my_squad && l.competition_uid !== data.competition_uid);
  const hasOtherLeagueOverlay = otherLeagueOpt != null && data.radar.some((r) => r.other_league_avg != null);
  const otherLeagueShort = otherLeagueOpt?.is_player_league ? "Player's League" : "My League";
  const activeMode = data.mode as VsMode;
  const playerLegend =
    activeMode === "forecast" && data.forecast_ca != null
      ? `${playerName} (3Y ${data.forecast_ca})`
      : activeMode === "pa"
        ? `${playerName} (PA ${data.potential_pa})`
        : playerName;

  const radarSeries: RadarSeries[] = [];
  if (hasOtherLeagueOverlay && showMyLeague) {
    radarSeries.push({
      id: "my-league",
      label: `${otherLeagueOpt.name} avg`,
      values: data.radar.map((r) => r.other_league_avg ?? r.league_avg),
      variant: "my-league",
    });
  }
  radarSeries.push({
    id: "league",
    label: `${data.competition_name} avg`,
    values: data.radar.map((r) => r.league_avg),
    variant: "league",
  });
  radarSeries.push({
    id: "player",
    label: playerLegend,
    values: data.radar.map((r) => r.player),
    variant: "player",
  });

  const radarAxes = data.radar.map((r) => ({
    key: r.key,
    label: r.label,
    value: r.player,
    tip:
      `${r.label}: ${r.player.toFixed(1)} vs ${data.competition_name} avg ${r.league_avg.toFixed(1)}` +
      (r.other_league_avg != null && otherLeagueOpt ? ` · ${otherLeagueOpt.name} avg ${r.other_league_avg.toFixed(1)}` : ""),
  }));

  const cohort = (
    <p className="vsl-cohort">
      <strong>{data.cohort_label}</strong>
      <span className="muted">
        {" "}
        · {data.sample_size} {data.is_my_squad ? "squad" : "first-team"} peers · tick ={" "}
        {data.is_my_squad ? "squad" : "league"} avg
      </span>
    </p>
  );
  const hasRadar = data.radar.length >= 3;

  const controls = (
        <div className="vsl-controls">
          <span className="vsl-pickers">
          {data.available_roles.length >= 2 && (
            // the app's own dropdown (as in the Staff job filter): the role and its score, a tick on the chosen one
            <Dropdown
              label="Benchmark role"
              showLabel={false}
              width="250px"
              value={data.role_name && data.role_position ? `${data.role_name}||${data.role_position}` : ""}
              options={data.available_roles.map((r) => ({
                value: `${r.role}||${r.position}`,
                label: `${r.role} (${r.position}) · ${r.score.toFixed(1)}`,
              }))}
              onChange={(v) => {
                const [role, position] = v.split("||");
                if (role && position) setPickedRole({ role, position });
              }}
            />
          )}
          {data.leagues.length >= 2 && (
            <span className="seg" role="radiogroup" aria-label="Benchmark target" onKeyDown={radioGroupKeyDown}>
              {data.leagues.map((l) => {
                const on = l.is_my_squad
                  ? data.is_my_squad
                  : !data.is_my_squad && l.competition_uid === data.competition_uid;
                const label = l.is_my_squad ? "My Squad" : l.is_player_league ? "Player's League" : "My League";
                const key = l.is_my_squad ? `squad-${l.club_uid}` : `comp-${l.competition_uid}`;
                return (
                  <button
                    key={key}
                    type="button"
                    role="radio"
                    aria-checked={on}
                    tabIndex={on ? 0 : -1}
                    className={on ? "on" : undefined}
                    title={l.name}
                    onClick={() =>
                      setTarget(l.is_my_squad ? { mySquad: true } : { compUid: l.competition_uid, mySquad: false })
                    }
                  >
                    {l.is_my_squad ? (
                      <Badge kind="club" uid={l.club_uid} name={l.name} className="pic-inline" />
                    ) : (
                      <Badge kind="competition" uid={l.competition_uid} name={l.name} className="pic-inline" />
                    )}
                    {label}
                  </button>
                );
              })}
            </span>
          )}
          </span>
        </div>
  );

  return (
    <div className="vsl-view" data-updating={updating ? "true" : undefined}>
      {toolsSlot ? createPortal(controls, toolsSlot) : <div className="vsl-bar">{controls}</div>}

      <div className="vsl-top-grid">
        {hasRadar && (
          <section className="card radar-card" data-card-refresh={radarRefresh}>
            <div className="card-title">
              <h2>
                {data.is_my_squad ? "Shape vs. Squad" : "Shape vs. League"}
                <ModeTag mode={activeMode} what="The player's shape" />
              </h2>
              {hasOtherLeagueOverlay && (
                <button
                  type="button"
                  className="qf"
                  aria-pressed={showMyLeague}
                  onClick={() => setShowMyLeague((v) => !v)}
                  title={`Overlay ${otherLeagueOpt.name} positional averages on the chart`}
                >
                  + {otherLeagueShort}
                </button>
              )}
            </div>
            {cohort}
            <div className="data-updating-target" data-refresh={radarRefresh}>
              <AttributeRadar axes={radarAxes} series={radarSeries} showLegend />
            </div>
          </section>
        )}

        <section className="card vsl-summary-card" data-card-refresh={dataRefresh}>
          <h2>
            Vs. {data.competition_name}
            <ModeTag mode={activeMode} what="The role score and ranking" />
          </h2>
          {!hasRadar && cohort}
          {(strengths.length > 0 || watchouts.length > 0) && (
            <div className="vsl-standouts data-updating-target" data-refresh={dataRefresh}>
              {strengths.map((s) => (
                <span key={s.key} className="vsl-pill good">
                  {titleCase(attributeLabel(s.label))} · Top {s.top_pct}%
                </span>
              ))}
              {watchouts.map((w) => (
                <span key={w.key} className="vsl-pill warn">
                  {titleCase(attributeLabel(w.label))} · {fmtDelta(w, wageFmt)} vs avg
                </span>
              ))}
            </div>
          )}
          <div className="vsl-summary-grid data-updating-target">
            {summaryColumns(data.summary).map((col, i) =>
              i === 0 ? (
                // the ability rows pick what the whole tab shows: today, the 3-year forecast, or PA
                <div key={i} className="vsl-list" role="radiogroup" aria-label="Show the tab at" onKeyDown={radioGroupKeyDown}>
                  {col.map((m) => {
                    const rm = rowMode(m.key, data);
                    return (
                      <MetricRow
                        key={m.key}
                        m={m}
                        wageFmt={wageFmt}
                        isSquad={data.is_my_squad}
                        pick={
                          rm
                            ? {
                                on: activeMode === rm,
                                onPick: () => setMode(rm),
                                title:
                                  rm === "now"
                                    ? "Show the tab with today's attributes"
                                    : rm === "forecast"
                                      ? "Show the tab with the attributes forecast in 3 years"
                                      : "Show the tab with the attributes projected at PA",
                              }
                            : undefined
                        }
                      />
                    );
                  })}
                </div>
              ) : (
                <div key={i} className="vsl-list">
                  {col.map((m) => (
                    <MetricRow key={m.key} m={m} wageFmt={wageFmt} isSquad={data.is_my_squad} />
                  ))}
                </div>
              ),
            )}
          </div>
          {data.ladder.length > 1 && data.role_label && (
            <Ladder
              entries={data.ladder}
              mode={activeMode}
              title={`${data.role_label} ranking`}
              total={data.sample_size}
              note={
                activeMode === "now"
                  ? null
                  : activeMode === "pa"
                    ? "everyone at PA"
                    : "everyone's 3-year forecast"
              }
              onShowAll={(() => {
                const ask = openPlayers ? fullRankingAsk(data, activeMode) : null;
                return ask && openPlayers ? () => openPlayers(ask.filters, ask.columns, ask.sort) : undefined;
              })()}
              refresh={dataRefresh}
            />
          )}
        </section>
      </div>

      {data.attributes.length > 0 && (
        <section className="card" data-card-refresh={dataRefresh}>
          <div className="card-title">
            <h2>
              {data.role_label ? `${data.role_label} Attributes` : "Key Attributes"}
              <ModeTag mode={activeMode} what="These attributes" />
            </h2>
            <span className="muted small">
              Delta vs {data.is_my_squad ? "squad" : "league"} avg · hover any row for rank
            </span>
          </div>
          <DivergingSplitColumns
            columns={attributeColumns(data.attributes)}
            scale={divergingScale(data.attributes)}
            wageFmt={wageFmt}
            isSquad={data.is_my_squad}
          />
        </section>
      )}

      {data.personality_hidden.length > 0 && (
        <section className="card" data-card-refresh={dataRefresh}>
          <div className="card-title">
            <h2>{t("screens:squadViews.personalityHidden")}</h2>
            <span className="muted small">↓ Lower is better · bars flip green when below avg</span>
          </div>
          <DivergingSplitColumns
            columns={personalityColumns(data.personality_hidden)}
            scale={divergingScale(data.personality_hidden)}
            wageFmt={wageFmt}
            isSquad={data.is_my_squad}
          />
        </section>
      )}
    </div>
  );
}
