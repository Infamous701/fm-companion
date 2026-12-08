import { useEffect, useState } from "react";
import type { SimilarPlayer } from "../bindings";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { attributeLabel } from "../lib/groups";
import { formatMoney, formatWage } from "../lib/money";
import { useNav } from "../lib/nav";
import { abilityBand } from "../lib/ratings";
import { titleCase } from "../lib/titleCase";
import { Badge, ListPhoto } from "./Badge";
import { CompareButton } from "./CompareButton";
import { Star } from "./Star";
import { useRefreshPulse } from "../lib/useRefreshPulse";

/**
 * Player "Similar" tab: finds players with matching position and attribute profile
 * (weighted toward the player's best role), with quick Younger / Cheaper / Exclude My Team filters.
 */
export function SimilarPlayersView({ uid, playerName }: { uid: number; playerName: string }) {
  const { money, dataVersion } = useApp();
  const nav = useNav();
  const [younger, setYounger] = useState(false);
  const [cheaper, setCheaper] = useState(false);
  const [excludeMyClub, setExcludeMyClub] = useState(true);
  const [rows, setRows] = useState<SimilarPlayer[] | null>(null);
  const [loading, setLoading] = useState(true);
  const [err, setErr] = useState<string | null>(null);
  const simRefresh = useRefreshPulse([rows, money.currency, money.period], !loading && rows !== null);
  const updating = loading && rows !== null;

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    setErr(null);
    api
      .similarPlayers(uid, {
        younger,
        cheaper,
        exclude_my_club: excludeMyClub,
        limit: 15,
      })
      .then((res) => {
        if (!cancelled) {
          setRows(res);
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
  }, [uid, younger, cheaper, excludeMyClub, dataVersion]);

  return (
    <div className="sim-view">
      <div className="sim-bar">
        <span className="muted small">
          Closest attribute &amp; role profile matches for <strong>{playerName}</strong>
        </span>
        <div className="sim-filters" role="group" aria-label="Similar player filters">
          <button type="button" className="qf" aria-pressed={younger} onClick={() => setYounger((v) => !v)}>
            Younger
          </button>
          <button type="button" className="qf" aria-pressed={cheaper} onClick={() => setCheaper((v) => !v)}>
            Cheaper
          </button>
          <button type="button" className="qf" aria-pressed={excludeMyClub} onClick={() => setExcludeMyClub((v) => !v)}>
            Exclude My Team
          </button>
        </div>
      </div>

      {err ? (
        <section className="card">
          <p className="muted">Could not load similar players: {err}</p>
        </section>
      ) : loading && !rows ? (
        <section className="card">
          <p className="muted">Finding similar players…</p>
        </section>
      ) : !rows || rows.length === 0 ? (
        <section className="card" data-card-refresh={simRefresh}>
          <p className="muted" data-refresh={simRefresh}>No similar players match the current filters. Try turning off Younger or Cheaper.</p>
        </section>
      ) : (
        <section className="card sim-card" data-card-refresh={simRefresh}>
          <div className="sim-table-wrap data-updating-target" data-updating={updating ? "true" : undefined}>
            <table className="sim-table">
              <thead>
                <tr>
                  <th className="sim-act-col" aria-label="Actions" />
                  <th>Player</th>
                  <th>Club</th>
                  <th>Pos</th>
                  <th className="num">Age</th>
                  <th className="num">CA</th>
                  <th className="num">PA</th>
                  <th className="num">Value</th>
                  <th className="num sim-wage-col">Wage</th>
                  <th className="sim-traits-col">Shared strengths</th>
                  <th className="num">Match</th>
                </tr>
              </thead>
              <tbody data-refresh={simRefresh}>
                {rows.map((p) => {
                  const band = p.similarity >= 92 ? "high" : p.similarity >= 86 ? "mid" : "low";
                  return (
                    <tr key={p.uid}>
                      <td className="sim-act-col">
                        <span className="sim-acts">
                          <CompareButton uid={p.uid} name={p.name} kind="player" size={14} />
                          <Star uid={p.uid} name={p.name} size={14} />
                        </span>
                      </td>
                      <td>
                        <div className="sim-name-cell">
                          <ListPhoto uid={p.uid} name={p.name} always />
                          {nav.openPlayer ? (
                            <button
                              type="button"
                              className="link-button sim-player-link"
                              onClick={() => nav.openPlayer?.(p.uid)}
                            >
                              {p.name}
                            </button>
                          ) : (
                            <span>{p.name}</span>
                          )}
                          {p.nation_uid != null && (
                            <Badge kind="nation" uid={p.nation_uid} name={p.nation} className="pic-inline" />
                          )}
                        </div>
                      </td>
                      <td>
                        <div className="sim-club-cell">
                          {p.club_uid != null && <Badge kind="club" uid={p.club_uid} name={p.club} className="pic-inline" />}
                          {nav.openClub && p.club_uid != null && p.club ? (
                            <button type="button" className="link-button" onClick={() => nav.openClub?.(p.club_uid as number)}>
                              {p.club}
                            </button>
                          ) : (
                            <span className={p.club ? undefined : "muted"}>{p.club ?? "Free agent"}</span>
                          )}
                        </div>
                      </td>
                      <td>
                        <span className="pos-chip">{p.position ?? "—"}</span>
                      </td>
                      <td className="num">{p.age ?? "—"}</td>
                      <td className="num">
                        <span className={`v ${abilityBand(p.ca)}`}>{p.ca}</span>
                      </td>
                      <td className="num">
                        <span className={`v ${abilityBand(p.pa)}`}>{p.pa}</span>
                      </td>
                      <td className="num">
                        {p.not_for_sale ? (
                          <span className="badge warn">Not for sale</span>
                        ) : p.value != null ? (
                          formatMoney(p.value, money)
                        ) : (
                          <span className="muted">—</span>
                        )}
                      </td>
                      <td className="num sim-wage-col">
                        {p.weekly_wage != null ? formatWage(p.weekly_wage, money) : <span className="muted">—</span>}
                      </td>
                      <td className="sim-traits-col">
                        <div className="sim-traits">
                          {p.shared_attrs.map((k) => (
                            <span key={k} className="sim-trait-chip">
                              {titleCase(attributeLabel(k))}
                            </span>
                          ))}
                        </div>
                      </td>
                      <td className="num">
                        <span className={`sim-match ${band}`}>{p.similarity}%</span>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </section>
      )}
    </div>
  );
}
