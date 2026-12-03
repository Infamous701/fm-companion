import { useEffect, useState } from "react";
import type { LeagueMetric, PlayerVsLeague } from "../bindings";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { attributeLabel } from "../lib/groups";
import { formatWage } from "../lib/money";
import { radioGroupKeyDown } from "../lib/tabs";
import { titleCase } from "../lib/titleCase";
import { AttributeRadar, type RadarSeries } from "./AttributeRadar";
import { Badge } from "./Badge";

function fmtMetricVal(m: LeagueMetric, wageFmt: (p: number) => string): string {
  if (m.kind === "wage") return wageFmt(m.value);
  if (m.kind === "role") return m.value.toFixed(1);
  return String(Math.round(m.value));
}

function fmtMetricAvg(m: LeagueMetric, wageFmt: (p: number) => string): string {
  if (m.kind === "wage") return wageFmt(m.league_avg);
  return m.league_avg.toFixed(1);
}

function fmtDelta(m: LeagueMetric, wageFmt: (p: number) => string): string {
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
  if (m.kind === "wage") return "muted"; // higher wage isn't inherently good or bad
  const effective = m.kind === "attr_low" ? -m.delta : m.delta;
  if (effective >= 0.5) return "prog-up";
  if (effective <= -0.5) return "prog-down";
  return "muted";
}

function MetricRow({ m, wageFmt, isSquad = false }: { m: LeagueMetric; wageFmt: (p: number) => string; isSquad?: boolean }) {
  const isAttr = m.kind === "attr" || m.kind === "attr_low";
  const label = isAttr ? titleCase(attributeLabel(m.label)) : m.label;
  const valPct = Math.max(0, Math.min(100, (m.value / m.max_scale) * 100));
  const avgPct = Math.max(0, Math.min(100, (m.league_avg / m.max_scale) * 100));
  const effective = m.kind === "attr_low" ? -m.delta : m.delta;
  const fillClass =
    m.kind === "wage"
      ? "vsl-fill neutral"
      : effective >= 0.5
        ? "vsl-fill good"
        : effective <= -0.5
          ? "vsl-fill low"
          : "vsl-fill neutral";
  const rankText = `#${m.rank} of ${m.total}`;
  const inlineRank = isSquad || m.total <= 10 ? `#${m.rank}/${m.total}` : `Top ${m.top_pct}%`;

  return (
    <div className="vsl-row">
      <span className="vsl-label">
        {label}
        {m.emphasis === "key" && <span className="vsl-tag">key</span>}
        {m.emphasis === "preferable" && <span className="vsl-tag">pref</span>}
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
    </div>
  );
}

/**
 * Player "Vs. League" tab: benchmarks CA, PA, Best Role, Wage, and key/preferable role attributes
 * against first-team positional peers in the player's division or the manager's club's division.
 */
export function VsLeagueView({ uid, playerName }: { uid: number; playerName: string }) {
  const { money, dataVersion } = useApp();
  const [target, setTarget] = useState<{ compUid?: number; mySquad: boolean }>({ mySquad: false });
  const [mode, setMode] = useState<"now" | "forecast" | "pa">("now");
  const [pickedRole, setPickedRole] = useState<{ role: string; position: string } | null>(null);
  const [showMyLeague, setShowMyLeague] = useState(true);
  const [data, setData] = useState<PlayerVsLeague | null>(null);
  const [loading, setLoading] = useState(true);
  const [err, setErr] = useState<string | null>(null);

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
        <h2>Versus</h2>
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
  const activeMode = data.mode as "now" | "forecast" | "pa";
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

  return (
    <div className="vsl-view">
      <div className="vsl-bar">
        <div className="vsl-cohort">
          <strong>{data.cohort_label}</strong>
          <span className="muted small">
            {" "}
            · {data.sample_size} {data.is_my_squad ? "squad" : "first-team"} peers · amber tick ={" "}
            {data.is_my_squad ? "squad" : "league"} avg
          </span>
        </div>
        <div className="vsl-controls">
          {(data.has_forecast || data.has_pa) && (
            <span className="seg" role="radiogroup" aria-label="Player ability mode" onKeyDown={radioGroupKeyDown}>
              <button
                type="button"
                role="radio"
                aria-checked={activeMode === "now"}
                tabIndex={activeMode === "now" ? 0 : -1}
                className={activeMode === "now" ? "on" : undefined}
                onClick={() => setMode("now")}
              >
                CA {data.current_ca}
              </button>
              {data.has_forecast && data.forecast_ca != null && (
                <button
                  type="button"
                  role="radio"
                  aria-checked={activeMode === "forecast"}
                  tabIndex={activeMode === "forecast" ? 0 : -1}
                  className={activeMode === "forecast" ? "on" : undefined}
                  onClick={() => setMode("forecast")}
                >
                  Forecast {data.forecast_ca}
                </button>
              )}
              {data.has_pa && (
                <button
                  type="button"
                  role="radio"
                  aria-checked={activeMode === "pa"}
                  tabIndex={activeMode === "pa" ? 0 : -1}
                  className={activeMode === "pa" ? "on" : undefined}
                  onClick={() => setMode("pa")}
                >
                  PA {data.potential_pa}
                </button>
              )}
            </span>
          )}
          {data.available_roles.length >= 2 && (
            <select
              className="vsl-role-select"
              aria-label="Benchmark role"
              value={data.role_name && data.role_position ? `${data.role_name}||${data.role_position}` : ""}
              onChange={(e) => {
                const [role, position] = e.target.value.split("||");
                if (role && position) setPickedRole({ role, position });
              }}
            >
              {data.available_roles.map((r) => (
                <option key={`${r.role}||${r.position}`} value={`${r.role}||${r.position}`}>
                  {r.role} ({r.position}) · {r.score.toFixed(1)}
                </option>
              ))}
            </select>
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
        </div>
      </div>

      <div className="vsl-top-grid">
        {data.radar.length >= 3 && (
          <section className="card radar-card">
            <div className="card-title">
              <h2>{data.is_my_squad ? "Shape vs. Squad" : "Shape vs. League"}</h2>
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
            <AttributeRadar axes={radarAxes} series={radarSeries} showLegend />
          </section>
        )}

        <section className="card vsl-summary-card">
          <h2>Overall vs. {data.competition_name}</h2>
          {(strengths.length > 0 || watchouts.length > 0) && (
            <div className="vsl-standouts">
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
          <div className="vsl-list">
            {data.summary.map((m) => (
              <MetricRow key={m.key} m={m} wageFmt={wageFmt} isSquad={data.is_my_squad} />
            ))}
          </div>
        </section>
      </div>

      {data.attributes.length > 0 && (
        <section className="card">
          <div className="card-title">
            <h2>{data.role_label ? `${data.role_label} Attributes` : "Key Attributes"}</h2>
            <span className="muted small">Sorted by key role attributes first, highest delta</span>
          </div>
          <div className="vsl-list vsl-attr-grid">
            {data.attributes.map((m) => (
              <MetricRow key={m.key} m={m} wageFmt={wageFmt} isSquad={data.is_my_squad} />
            ))}
          </div>
        </section>
      )}

      {data.personality_hidden.length > 0 && (
        <section className="card">
          <div className="card-title">
            <h2>Personality &amp; Hidden</h2>
            <span className="muted small">Lower is better for Controversy, Dirtiness &amp; Injury Proneness</span>
          </div>
          <div className="vsl-list vsl-attr-grid">
            {data.personality_hidden.map((m) => (
              <MetricRow key={m.key} m={m} wageFmt={wageFmt} isSquad={data.is_my_squad} />
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
