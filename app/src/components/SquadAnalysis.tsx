import { useState } from "react";
import type { BackLineFilter, FormationFit, PinnedPlayer, SquadAnalysisView, SquadMode, SquadProfile } from "../bindings";
import { ListBadge, ListPhoto } from "./Badge";
import { CompareButton } from "./CompareButton";
import { Dropdown } from "./Dropdown";
import { PitchLines } from "./PitchLines";
import { TokenPhoto } from "./SquadPitch";
import { useApp } from "../lib/context";
import { formatMoney, formatWage } from "../lib/money";
import { abilityBand, ratingBand } from "../lib/ratings";
import { formatScore } from "../lib/roles";
import { NO_XI_ANALYSIS_TEXT, shortRoleName, slotSpots } from "../lib/squad";
import {
  CONCERN_CATEGORY_LABELS,
  concernCounts,
  filterConcerns,
  filterPlayerConcerns,
  formatFormationDelta,
  formatTop11Fit,
  formatWeakestDiff,
  formationLineAverages,
  SEVERITY_LABELS,
  type ConcernFilter,
  type PlayerConcernFilter,
} from "../lib/squadAnalysis";

const MAX_PINS = 3;
const MAX_CONCERN_CHIPS = 4;

/** Shortens verbose chip notes like "11m left (2031-06-30)" -> "11m" while preserving full note in tooltip. */
function compactChipNote(note: string): string {
  const m = /^(\d+m)\s+left\b/.exec(note);
  return m ? m[1] : note;
}

/**
 * Squad Analysis sub-tab: shows decoded tactic instructions, dynamically discovers the best
 * tactically valid formations for the squad (pure XI Avg, with Back-4/Back-3-5 filter, asymmetric
 * toggle, Top-11 fit, and "Build around" pinned players), and highlights squad-level and per-player
 * areas of concern.
 */
export function SquadAnalysis({
  view,
  backLine,
  onBackLine,
  allowAsymmetric,
  onAllowAsymmetric,
  pinned,
  onPinned,
  onOpen,
  noXi = false,
}: {
  /** FM has no XI picked: "Your Formation" shows the best XI in the tactic's shape, and says so. */
  noXi?: boolean;
  view: SquadAnalysisView;
  backLine: BackLineFilter;
  onBackLine: (next: BackLineFilter) => void;
  allowAsymmetric: boolean;
  onAllowAsymmetric: (next: boolean) => void;
  pinned: PinnedPlayer[];
  onPinned: (next: PinnedPlayer[]) => void;
  onOpen: (uid: number) => void;
}) {
  const [selectedName, setSelectedName] = useState<string | null>(null);
  const [concernFilter, setConcernFilter] = useState<ConcernFilter>("all");
  const [playerFilter, setPlayerFilter] = useState<PlayerConcernFilter>("all");
  const [expandedConcerns, setExpandedConcerns] = useState<Record<string, boolean>>({});

  const toggleConcern = (id: string) =>
    setExpandedConcerns((prev) => ({ ...prev, [id]: !prev[id] }));

  const selectedFormation: FormationFit | null =
    view.formations.find((f) => f.name === selectedName) ?? view.formations[0] ?? null;

  const counts = concernCounts(view.concerns);
  const visibleConcerns = filterConcerns(view.concerns, concernFilter);
  const visiblePlayers = filterPlayerConcerns(view.player_concerns, playerFilter);
  const abilityLabel = view.mode === "forecast" ? "3Y" : view.mode === "pa" ? "PA" : "CA";

  const pinnedUids = new Set(pinned.map((p) => p.uid));
  const pinCandidates = view.squad_players.filter((p) => !pinnedUids.has(p.uid));

  const addPin = (uidStr: string) => {
    const uid = Number(uidStr);
    if (!Number.isFinite(uid) || pinnedUids.has(uid) || pinned.length >= MAX_PINS) return;
    onPinned([...pinned, { uid, position: null }]);
  };

  const updatePinPosition = (uid: number, pos: string) => {
    onPinned(pinned.map((p) => (p.uid === uid ? { ...p, position: pos === "" ? null : pos } : p)));
  };

  const removePin = (uid: number) => {
    onPinned(pinned.filter((p) => p.uid !== uid));
  };

  return (
    <div className="sa-view">
      <div className="sa-top-grid" data-cols={view.current_formation ? "3" : "2"}>
        {view.current_formation && (
          <FormationPreviewCard
            formation={view.current_formation}
            heading="Your Formation"
            rank={view.current_formation_rank}
            mode={view.mode}
            note={noXi ? NO_XI_ANALYSIS_TEXT : null}
            onOpen={onOpen}
          />
        )}

        <section className="card sa-formations-card" aria-label="Best formations for your squad">
          <div className="sa-formations-inner">
          <div className="sa-card-head">
            <h3>Best Formations</h3>
            <div className="sa-controls">
              <div className="squad-toggles" role="group" aria-label="Filter by back line">
                {(
                  [
                    ["all", "All"],
                    ["back4", "Back 4"],
                    ["back3_or5", "Back 3 / 5"],
                  ] as [BackLineFilter, string][]
                ).map(([key, label]) => (
                  <button
                    key={key}
                    type="button"
                    className="squad-toggle"
                    aria-pressed={backLine === key}
                    onClick={() => onBackLine(key)}
                  >
                    {label}
                  </button>
                ))}
              </div>
              <button
                type="button"
                className="squad-toggle"
                aria-pressed={allowAsymmetric}
                title="Include asymmetric shapes (e.g. DL + WBR or AML + MR)"
                onClick={() => onAllowAsymmetric(!allowAsymmetric)}
              >
                Allow asymmetric
              </button>
            </div>
          </div>

          {view.squad_players.length > 0 && (
            <div className="sa-pin-bar" aria-label="Build around key players">
              <span className="sa-pin-label">Build around</span>
              {pinned.map((pin) => {
                const pl = view.squad_players.find((p) => p.uid === pin.uid);
                if (!pl) return null;
                return (
                  <span key={pin.uid} className="sa-pin-chip">
                    <span className="sa-pin-name">{pl.short_name}</span>
                    <Dropdown
                      label={`Position for ${pl.name}`}
                      value={pin.position ?? ""}
                      options={[
                        { value: "", label: `Any (${pl.positions.slice(0, 3).join("/")})` },
                        ...pl.positions.map((pos) => ({ value: pos, label: pos })),
                      ]}
                      onChange={(pos) => updatePinPosition(pin.uid, pos)}
                      width="132px"
                      showLabel={false}
                    />
                    <button
                      type="button"
                      className="sa-pin-remove"
                      aria-label={`Unpin ${pl.name}`}
                      onClick={() => removePin(pin.uid)}
                    >
                      ×
                    </button>
                  </span>
                );
              })}
              {pinned.length < MAX_PINS && pinCandidates.length > 0 && (
                <Dropdown
                  label="Pin a key player"
                  value=""
                  options={[
                    { value: "", label: pinned.length === 0 ? "+ Pin a player…" : "+ Add player…" },
                    ...pinCandidates.map((p) => ({
                      value: String(p.uid),
                      label: `${p.name} (${p.best_position} · ${formatScore(p.best_score)})`,
                    })),
                  ]}
                  onChange={addPin}
                  width="225px"
                  showLabel={false}
                />
              )}
              {pinned.length > 0 && (
                <button
                  type="button"
                  className="link-button sa-pin-clear"
                  onClick={() => onPinned([])}
                >
                  Clear
                </button>
              )}
            </div>
          )}

          {view.formations.length === 0 ? (
            <p className="muted">
              No valid formations match these filters and pinned players. Try unlocking a position or clearing a pin.
            </p>
          ) : (
            <div className="sa-formations-scroll">
              <table className="sa-formations-table">
                <thead>
                  <tr>
                    <th>Formation</th>
                    <th className="num">XI Avg</th>
                    {view.current_formation && <th className="num">vs Current</th>}
                    <th
                      className="sa-col-lines"
                      title="Average starter rating by outfield line (excludes GK): DEF (DL/DC/DR/WB) / MID (DM/ML/MC/MR) / ATT (AM/ST)"
                    >
                      DEF / MID / ATT
                    </th>
                    <th
                      className="sa-col-top11"
                      title="How many of your squad's 11 highest-rated players make this formation's starting XI"
                    >
                      Best 11 Used
                    </th>
                    <th
                      className="num"
                      title="Lowest-rated starter in this XI and how far it sits below the XI average"
                    >
                      Weakest
                    </th>
                  </tr>
                </thead>
                <tbody>
                  {view.formations.map((f, idx) => {
                    const isSel = selectedFormation?.name === f.name;
                    const delta = formatFormationDelta(f);
                    const sign =
                      f.is_current || f.delta_vs_current === null || Math.abs(f.delta_vs_current) < 0.005
                        ? "flat"
                        : f.delta_vs_current > 0
                          ? "pos"
                          : "neg";
                    const topFit = formatTop11Fit(f);
                    const weakDiff =
                      f.weakest_score !== null ? formatWeakestDiff(f.weakest_score, f.xi_avg) : null;
                    const lines = formationLineAverages(f.slots);
                    return (
                      <tr
                        key={f.name}
                        data-selected={isSel}
                        onClick={() => setSelectedName(f.name)}
                      >
                        <td>
                          <div className="sa-form-name">
                            <span className="sa-rank">#{idx + 1}</span>
                            <span>{f.name}</span>
                            {f.is_current && <span className="sa-current-badge">Current</span>}
                          </div>
                        </td>
                        <td className={`num rated ${ratingBand(f.xi_avg)}`}>{formatScore(f.xi_avg)}</td>
                        {view.current_formation && (
                          <td className="num">
                            <span className="sa-delta" data-sign={sign}>
                              {delta}
                            </span>
                          </td>
                        )}
                        <td
                          className="sa-col-lines"
                          title={`DEF ${lines.def !== null ? formatScore(lines.def) : "—"} · MID ${lines.mid !== null ? formatScore(lines.mid) : "—"} · ATT ${lines.att !== null ? formatScore(lines.att) : "—"} (excludes GK)`}
                        >
                          <span className="sa-lines">
                            <span className={lines.def !== null ? `rated ${ratingBand(lines.def)}` : "muted"}>
                              {lines.def !== null ? lines.def.toFixed(1) : "—"}
                            </span>
                            <span className="sa-line-sep">/</span>
                            <span className={lines.mid !== null ? `rated ${ratingBand(lines.mid)}` : "muted"}>
                              {lines.mid !== null ? lines.mid.toFixed(1) : "—"}
                            </span>
                            <span className="sa-line-sep">/</span>
                            <span className={lines.att !== null ? `rated ${ratingBand(lines.att)}` : "muted"}>
                              {lines.att !== null ? lines.att.toFixed(1) : "—"}
                            </span>
                          </span>
                        </td>
                        <td className="sa-col-top11" title={topFit.tooltip}>
                          <span className="sa-top11-badge" data-full={f.top11_fit === 11}>
                            {topFit.badge}
                          </span>
                          {topFit.dropped && (
                            <span className="sa-dropped-note"> · {topFit.dropped}</span>
                          )}
                        </td>
                        <td
                          className="num"
                          title={
                            f.weakest_position && f.weakest_score !== null && weakDiff
                              ? `Weakest starter: ${f.weakest_position} (${formatScore(f.weakest_score)}), ${weakDiff} vs XI avg (${formatScore(f.xi_avg)})`
                              : undefined
                          }
                        >
                          {f.weakest_position && f.weakest_score !== null ? (
                            <span className="sa-weakest">
                              <span className="muted">{f.weakest_position}</span>{" "}
                              <strong className={`rated ${ratingBand(f.weakest_score)}`}>
                                {formatScore(f.weakest_score)}
                              </strong>
                              {weakDiff && <span className="sa-weakest-diff">({weakDiff})</span>}
                            </span>
                          ) : (
                            "—"
                          )}
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
                {view.current_formation && (() => {
                  const cur = view.current_formation;
                  const curTopFit = formatTop11Fit(cur);
                  const curWeakDiff =
                    cur.weakest_score !== null ? formatWeakestDiff(cur.weakest_score, cur.xi_avg) : null;
                  const curLines = formationLineAverages(cur.slots);
                  return (
                    <tfoot className="sa-current-tfoot" aria-label="Your current formation">
                      <tr className="sa-current-label-row">
                        <td colSpan={6}>Your Formation</td>
                      </tr>
                      <tr className="sa-current-row">
                        <td>
                          <div className="sa-form-name">
                            {view.current_formation_rank !== null && (
                              <span className="sa-rank">#{view.current_formation_rank}</span>
                            )}
                            <span>{cur.name}</span>
                            <span className="sa-current-badge">Current</span>
                          </div>
                        </td>
                        <td className={`num rated ${ratingBand(cur.xi_avg)}`}>{formatScore(cur.xi_avg)}</td>
                        <td className="num">
                          <span className="sa-delta" data-sign="flat">Current</span>
                        </td>
                        <td
                          className="sa-col-lines"
                          title={`DEF ${curLines.def !== null ? formatScore(curLines.def) : "—"} · MID ${curLines.mid !== null ? formatScore(curLines.mid) : "—"} · ATT ${curLines.att !== null ? formatScore(curLines.att) : "—"} (excludes GK)`}
                        >
                          <span className="sa-lines">
                            <span className={curLines.def !== null ? `rated ${ratingBand(curLines.def)}` : "muted"}>
                              {curLines.def !== null ? curLines.def.toFixed(1) : "—"}
                            </span>
                            <span className="sa-line-sep">/</span>
                            <span className={curLines.mid !== null ? `rated ${ratingBand(curLines.mid)}` : "muted"}>
                              {curLines.mid !== null ? curLines.mid.toFixed(1) : "—"}
                            </span>
                            <span className="sa-line-sep">/</span>
                            <span className={curLines.att !== null ? `rated ${ratingBand(curLines.att)}` : "muted"}>
                              {curLines.att !== null ? curLines.att.toFixed(1) : "—"}
                            </span>
                          </span>
                        </td>
                        <td className="sa-col-top11" title={curTopFit.tooltip}>
                          <span className="sa-top11-badge" data-full={cur.top11_fit === 11}>
                            {curTopFit.badge}
                          </span>
                          {curTopFit.dropped && (
                            <span className="sa-dropped-note"> · {curTopFit.dropped}</span>
                          )}
                        </td>
                        <td
                          className="num"
                          title={
                            cur.weakest_position && cur.weakest_score !== null && curWeakDiff
                              ? `Weakest starter: ${cur.weakest_position} (${formatScore(cur.weakest_score)}), ${curWeakDiff} vs XI avg (${formatScore(cur.xi_avg)})`
                              : undefined
                          }
                        >
                          {cur.weakest_position && cur.weakest_score !== null ? (
                            <span className="sa-weakest">
                              <span className="muted">{cur.weakest_position}</span>{" "}
                              <strong className={`rated ${ratingBand(cur.weakest_score)}`}>
                                {formatScore(cur.weakest_score)}
                              </strong>
                              {curWeakDiff && <span className="sa-weakest-diff">({curWeakDiff})</span>}
                            </span>
                          ) : (
                            "—"
                          )}
                        </td>
                      </tr>
                    </tfoot>
                  );
                })()}
              </table>
            </div>
          )}
          </div>
        </section>

        {selectedFormation && (
          <FormationPreviewCard
            formation={selectedFormation}
            heading="Selected Formation"
            mode={view.mode}
            onOpen={onOpen}
          />
        )}
      </div>

      <div className="sa-bottom-grid">
      <section className="card sa-concerns-card" aria-label="Areas of concern">
        <div className="sa-bottom-inner">
        <div className="sa-card-head">
          <h3>
            Areas of Concern <span className="muted">({view.concerns.length})</span>
          </h3>
          <div className="squad-toggles" role="group" aria-label="Filter concerns by category">
            {(
              [
                ["all", "All"],
                ["tactic_fit", "Formation"],
                ["depth", "Depth & Roles"],
                ["lifecycle", "Lifecycle"],
              ] as [ConcernFilter, string][]
            ).map(([key, label]) => (
              <button
                key={key}
                type="button"
                className="squad-toggle"
                aria-pressed={concernFilter === key}
                onClick={() => setConcernFilter(key)}
              >
                {label} ({counts[key]})
              </button>
            ))}
          </div>
        </div>
        <div className="sa-bottom-scroll">
        {visibleConcerns.length === 0 ? (
          <p className="muted">
            {view.concerns.length === 0
              ? "No major squad concerns detected for this view."
              : "No concerns in this category."}
          </p>
        ) : (
          <div className="sa-concerns-list">
            {visibleConcerns.map((c) => (
              <article key={c.id} className="sa-concern-item" data-severity={c.severity}>
                <div className="sa-concern-top">
                  <span className="sa-sev-pill" data-severity={c.severity}>
                    {SEVERITY_LABELS[c.severity]}
                  </span>
                  <span className="sa-cat-pill">{CONCERN_CATEGORY_LABELS[c.category]}</span>
                  <span className="sa-concern-title">{c.title}</span>
                </div>
                <p className="sa-concern-detail">{c.detail}</p>
                {c.players.length > 0 && (() => {
                  const expanded = Boolean(expandedConcerns[c.id]);
                  const overflow = c.players.length - MAX_CONCERN_CHIPS;
                  const shown = expanded || overflow <= 0 ? c.players : c.players.slice(0, MAX_CONCERN_CHIPS);
                  return (
                    <div className="sa-concern-players">
                      {shown.map((p) => (
                        <button
                          key={p.uid}
                          type="button"
                          className="sa-player-chip"
                          title={p.note}
                          onClick={() => onOpen(p.uid)}
                        >
                          <span>{p.name}</span>
                          <span className="sa-player-chip-note">{compactChipNote(p.note)}</span>
                        </button>
                      ))}
                      {overflow > 0 && (
                        <button
                          type="button"
                          className="sa-player-chip sa-chip-more"
                          onClick={() => toggleConcern(c.id)}
                        >
                          {expanded ? "Show less" : `+${overflow} more`}
                        </button>
                      )}
                    </div>
                  );
                })()}
              </article>
            ))}
          </div>
        )}
        </div>
        </div>
      </section>

      <section className="card sa-player-concerns-card" aria-label="Concerns per player">
        <div className="sa-bottom-inner">
        <div className="sa-card-head">
          <h3>
            Player Concerns <span className="muted">({view.player_concerns.length} flagged)</span>
          </h3>
          <div className="squad-toggles" role="group" aria-label="Filter flagged players">
            {(
              [
                ["all", `All (${view.player_concerns.length})`],
                [
                  "starters",
                  `Starting XI (${view.player_concerns.filter((p) => p.starter_slot !== null).length})`,
                ],
                [
                  "high",
                  `High risk (${view.player_concerns.filter((p) => p.items.some((i) => i.severity === "high")).length})`,
                ],
              ] as [PlayerConcernFilter, string][]
            ).map(([key, label]) => (
              <button
                key={key}
                type="button"
                className="squad-toggle"
                aria-pressed={playerFilter === key}
                onClick={() => setPlayerFilter(key)}
              >
                {label}
              </button>
            ))}
          </div>
        </div>
        <div className="sa-bottom-scroll">
        {visiblePlayers.length === 0 ? (
          <p className="muted">No players match this filter.</p>
        ) : (
          <table className="squad-table sa-players-table">
            <thead>
              <tr>
                <th>Player</th>
                <th>Pos</th>
                <th className="num">Age</th>
                <th className="num">{abilityLabel}</th>
                <th>Concerns</th>
              </tr>
            </thead>
            <tbody>
              {visiblePlayers.map((p) => (
                <tr key={p.uid} data-dim={!p.first_team && p.starter_slot === null}>
                  <td className="squad-who">
                    <div className="squad-who-in">
                      <CompareButton uid={p.uid} name={p.name} kind="player" />
                      <ListPhoto uid={p.uid} name={p.name} />
                      <ListBadge kind="nation" uid={p.nation_uid} />
                      <button type="button" className="link-button" onClick={() => onOpen(p.uid)}>
                        {p.name}
                      </button>
                      {p.starter_position && (
                        <span
                          className="squad-tag starts"
                          title={p.starter_role ? `${p.starter_position} · ${p.starter_role}` : p.starter_position}
                        >
                          XI
                        </span>
                      )}
                    </div>
                  </td>
                  <td className="muted">{p.starter_position ?? p.position}</td>
                  <td className="num squad-age">{p.age ?? ""}</td>
                  <td className={`num rated ${abilityBand(p.ability)}`}>{p.ability}</td>
                  <td>
                    <div className="sa-player-tags">
                      {p.items.map((item, idx) => (
                        <span
                          key={`${p.uid}-${idx}`}
                          className="sa-flag-tag"
                          data-severity={item.severity}
                          title={item.detail}
                        >
                          {item.label}
                        </span>
                      ))}
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
        </div>
        </div>
      </section>

      {view.profile && <SquadProfileCard profile={view.profile} />}
      </div>
    </div>
  );
}

function SquadProfileCard({ profile }: { profile: SquadProfile }) {
  const { money } = useApp();
  const maxAge = Math.max(1, ...profile.age_buckets.map((b) => b.count));
  const maxContract = Math.max(1, ...profile.contract_buckets.map((b) => b.count));
  const { league } = profile;

  const fmtDelta = (d: number) => `${d > 0 ? "+" : ""}${d.toFixed(1)}`;

  return (
    <section className="card sa-profile-card" aria-label="Squad profile">
      <div className="sa-card-head">
        <h3>Squad Profile</h3>
        <span className="muted">First Team ({profile.first_team_count})</span>
      </div>

      <div className="sa-prof-pair">
        <div className="sa-prof-block">
          <div className="sa-prof-title">
            <span>Age Curve</span>
            {profile.xi_avg_age !== null && <span>XI {profile.xi_avg_age.toFixed(1)}</span>}
          </div>
          {profile.age_buckets.map((b) => (
            <div key={b.label} className="sa-bar-row">
              <span className="muted">{b.label}</span>
              <div className="sa-bar-track">
                <div
                  className="sa-bar-fill"
                  data-tone={b.tone}
                  style={{ width: `${Math.round((b.count / maxAge) * 100)}%` }}
                />
              </div>
              <span className="num">{b.count}</span>
            </div>
          ))}
        </div>

        <div className="sa-prof-block">
          <div className="sa-prof-title">
            <span>Contracts</span>
            <span>Expiring</span>
          </div>
          {profile.contract_buckets.map((b) => (
            <div key={b.label} className="sa-bar-row">
              <span className="muted">{b.label}</span>
              <div className="sa-bar-track">
                <div
                  className="sa-bar-fill"
                  data-tone={b.tone}
                  style={{ width: `${Math.round((b.count / maxContract) * 100)}%` }}
                />
              </div>
              <span className="num">{b.count}</span>
            </div>
          ))}
        </div>
      </div>

      {league && (
        <div className="sa-prof-block">
          <div className="sa-prof-title">
            <span>vs {league.league_name}</span>
            <span>{league.club_count} clubs</span>
          </div>
          <table className="sa-league-table">
            <thead>
              <tr>
                <th>Metric</th>
                <th className="num">You</th>
                <th className="num">League</th>
                <th className="num">Rank</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <td className="muted">Avg CA</td>
                <td className="num"><strong>{league.avg_ca.toFixed(1)}</strong></td>
                <td className="num muted">{league.league_avg_ca.toFixed(1)}</td>
                <td className="num"><span className="sa-rank-pill">#{league.ca_rank}</span></td>
              </tr>
              <tr>
                <td className="muted">Avg PA</td>
                <td className="num"><strong>{league.avg_pa.toFixed(1)}</strong></td>
                <td className="num muted">{league.league_avg_pa.toFixed(1)}</td>
                <td className="num"><span className="sa-rank-pill">#{league.pa_rank}</span></td>
              </tr>
              <tr>
                <td className="muted">Avg Age</td>
                <td className="num"><strong>{league.avg_age.toFixed(1)}</strong></td>
                <td className="num muted">{league.league_avg_age.toFixed(1)}</td>
                <td className="num"><span className="sa-rank-pill">#{league.age_rank}</span></td>
              </tr>
              <tr>
                <td className="muted">Wage Bill</td>
                <td className="num"><strong>{formatWage(league.weekly_wage, money)}</strong></td>
                <td className="num muted">{formatWage(league.league_avg_wage, money)}</td>
                <td className="num"><span className="sa-rank-pill">#{league.wage_rank}</span></td>
              </tr>
              <tr>
                <td className="muted">Squad Value</td>
                <td className="num"><strong>{formatMoney(league.total_value, money)}</strong></td>
                <td className="num muted">{formatMoney(league.league_avg_value, money)}</td>
                <td className="num"><span className="sa-rank-pill">#{league.value_rank}</span></td>
              </tr>
            </tbody>
          </table>
        </div>
      )}

      {(profile.xi_strengths.length > 0 || profile.xi_weaknesses.length > 0) && (
        <div className="sa-prof-block">
          <div className="sa-prof-title">
            <span>XI Strengths &amp; Gaps</span>
            <span>{league ? `XI Avg (vs ${league.league_name})` : "XI Avg / 20"}</span>
          </div>
          <div className="sa-sw-grid">
            <div className="sa-sw-col" data-kind="str">
              <h4>Strongest</h4>
              {profile.xi_strengths.map((a) => (
                <div key={a.label} className="sa-sw-item">
                  <span>{a.label}</span>
                  <span className="sa-sw-val">
                    {formatScore(a.avg)}
                    {a.league_avg !== null && (
                      <span className="sa-sw-lg"> ({fmtDelta(a.avg - a.league_avg)})</span>
                    )}
                  </span>
                </div>
              ))}
            </div>
            <div className="sa-sw-col" data-kind="wk">
              <h4>Weakest</h4>
              {profile.xi_weaknesses.map((a) => (
                <div key={a.label} className="sa-sw-item">
                  <span>{a.label}</span>
                  <span className="sa-sw-val">
                    {formatScore(a.avg)}
                    {a.league_avg !== null && (
                      <span className="sa-sw-lg"> ({fmtDelta(a.avg - a.league_avg)})</span>
                    )}
                  </span>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}
      <div className="sa-prof-pair">
        <div className="sa-prof-block">
          <div className="sa-prof-title">
            <span>3Y Outlook</span>
            <span>PA +{profile.growth.pa_headroom.toFixed(1)}</span>
          </div>
          <div className="sa-sw-item">
            <span className="muted">Developing / Peaked / Declining</span>
            <span className="sa-sw-val">
              {profile.growth.developing} / {profile.growth.peaked} / {profile.growth.declining}
            </span>
          </div>
        </div>
        <div className="sa-prof-block">
          <div className="sa-prof-title">
            <span>Composition</span>
            <span>{profile.composition.domestic_count} dom · {profile.composition.foreign_count} fgn</span>
          </div>
          <div className="sa-sw-item">
            <span className="muted">Footedness (L / R / E)</span>
            <span className="sa-sw-val">
              {profile.composition.left_footed} / {profile.composition.right_footed} / {profile.composition.either_footed}
            </span>
          </div>
        </div>
      </div>
    </section>
  );
}

function FormationPreviewCard({
  formation,
  heading,
  rank,
  mode,
  note,
  onOpen,
}: {
  formation: FormationFit;
  heading: string;
  rank?: number | null;
  mode: SquadMode;
  /** A line under the heading (why the XI shown is not the user's own). */
  note?: string | null;
  onOpen: (uid: number) => void;
}) {
  const spots = slotSpots(formation.positions);
  const modeLabel = mode === "forecast" ? "3Y Forecast" : mode === "pa" ? "At PA" : "CA";
  return (
    <section className="card sa-preview-card" aria-label={`${heading}: ${formation.name}`}>
      <div className="sa-card-head">
        <h3>
          {heading} <span className="muted">· {formation.name}</span>
          {rank != null && <span className="sa-rank"> #{rank}</span>}
        </h3>
        <span className="muted">{modeLabel}</span>
      </div>
      {note && <p className="muted sa-preview-note">{note}</p>}
      <div className="sa-preview-meta">
        <span>
          XI Avg: <strong className={`rated ${ratingBand(formation.xi_avg)}`}>{formatScore(formation.xi_avg)}</strong>
        </span>
        <span>Best 11 Used: {formation.top11_fit}/11</span>
      </div>
      <div className="squad-pitch-wrap">
        <div className="pitch squad-pitch" role="group" aria-label={`${formation.name} optimal XI`}>
          <PitchLines />
          {formation.slots.map((slot, i) => {
            const empty = slot.uid === null;
            const roleShort = slot.role ? shortRoleName(slot.role) : null;
            const label =
              slot.uid !== null && slot.name
                ? `${slot.position}: ${slot.name}${slot.role ? ` (${slot.role})` : ""}${slot.score !== null ? ` ${formatScore(slot.score)}` : ""}`
                : `${slot.position}: no eligible player`;
            return (
              <button
                key={`${formation.name}-${slot.index}`}
                type="button"
                className="squad-token"
                data-empty={empty}
                style={{ left: `${spots[i].x}%`, top: `${spots[i].y}%` }}
                onClick={() => slot.uid !== null && onOpen(slot.uid)}
                title={label}
                aria-label={label}
              >
                <span className="token-ring">
                  {slot.uid !== null ? (
                    <TokenPhoto uid={slot.uid} />
                  ) : (
                    <span className="token-photo token-none">{slot.position}</span>
                  )}
                  {slot.score !== null && <span className="token-score">{formatScore(slot.score)}</span>}
                </span>
                <span className="token-name">{slot.short_name ?? slot.position}</span>
                {roleShort && <span className="token-role">{roleShort}</span>}
              </button>
            );
          })}
        </div>
      </div>
    </section>
  );
}
