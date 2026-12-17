import { useState } from "react";
import type { SeasonLine } from "../bindings";
import { useTranslation } from "../i18n";
import { appsText } from "../lib/overview";
import { loadJson, saveJson } from "../lib/persist";
import { matchRating, matchRatingBand } from "../lib/ratings";
import {
  STAT_MODE_KEY,
  averageRating,
  canPer90,
  agesIn,
  agoLabel,
  defaultAgo,
  groupsFor,
  isStatMode,
  kindLabel,
  minutesText,
  statValue,
  totalOf,
  type StatMode,
} from "../lib/seasonStats";
import { radioGroupKeyDown } from "../lib/tabs";
import { ListBadge } from "./Badge";
import { PlaceLink } from "./RowLink";

/** An expected-goals value kept in hundredths, two decimals; a dash when not read. */
const xgText = (v: number | undefined): string => (v == null ? "–" : (v / 100).toFixed(2));

/**
 * The player profile's Stats tab: his competitive lines for a season (a row per club and kind of competition, with a
 * total when there are several), then his detailed statistics for the whole season, as totals or per 90 minutes. The
 * season and the Per 90 | Total switches are radio groups (arrow keys move between their buttons); the mode is
 * remembered.
 */
export function SeasonStatsView({ lines, bestPosition }: { lines: SeasonLine[]; bestPosition: string | null }) {
  const { t } = useTranslation("screens");
  // seasons by how many ago (0 this season, 1 last), each line by its own league's season
  const seasons = agesIn(lines);
  const [picked, setPicked] = useState<number | null>(null);
  const season = picked != null && seasons.includes(picked) ? picked : defaultAgo(lines);
  const [mode, setMode] = useState<StatMode>(() => loadJson(STAT_MODE_KEY, "per90", isStatMode));
  const pickMode = (m: StatMode) => {
    setMode(m);
    saveJson(STAT_MODE_KEY, m);
  };

  if (season == null) {
    return (
      <section className="card ss-card">
        <div className="card-title">
          <h2>{t("sections.Season stats")}</h2>
        </div>
        <p className="muted">No league or cup matches in the last or the current season.</p>
      </section>
    );
  }

  const shown = lines.filter((l) => l.ago === season);
  const total = totalOf(shown);
  const per90Ok = canPer90(total.record);
  const shownMode: StatMode = per90Ok ? mode : "total";
  const groups = groupsFor(total.record, bestPosition);
  const clubs = new Set(shown.map((l) => l.club_uid)).size;

  return (
    <section className="card ss-card">
      <div className="card-title">
        <h2>{t("sections.Season stats")}</h2>
        <span className="title-right">
          {seasons.length > 1 && (
            <span className="seg" role="radiogroup" aria-label="Season" onKeyDown={radioGroupKeyDown}>
              {seasons.map((s) => (
                <button
                  key={s}
                  type="button"
                  role="radio"
                  aria-checked={s === season}
                  tabIndex={s === season ? 0 : -1}
                  className={s === season ? "on" : undefined}
                  title={s === 0 ? "This season" : "Last season"}
                  onClick={() => setPicked(s)}
                >
                  {agoLabel(lines, s)}
                </button>
              ))}
            </span>
          )}
        </span>
      </div>

      <div className="ss-scroll">
        <table className="ss-table" aria-label={`Competitive matches in ${agoLabel(lines, season)}`}>
          <thead>
            <tr>
              <th>Club</th>
              <th>Competition</th>
              <th className="num" title="Starts (appearances as a substitute)">Apps</th>
              <th className="num">Minutes</th>
              <th className="num" title="Goals">Gls</th>
              <th className="num" title="Assists">Ast</th>
              <th className="num" title="Expected goals">xG</th>
              <th className="num" title="Expected assists">xA</th>
              <th className="num" title="Player of the match">PoM</th>
              <th className="num" title="Yellow cards">Yel</th>
              <th className="num" title="Red cards">Red</th>
              <th className="num" title="Average match rating">Rating</th>
            </tr>
          </thead>
          <tbody>
            {shown.map((l) => (
              <LineRow key={`${l.kind}-${l.club_uid}-${l.club}`} line={l} />
            ))}
          </tbody>
          {shown.length > 1 && (
            <tfoot>
              <TotalRow lines={shown} clubs={clubs} />
            </tfoot>
          )}
        </table>
      </div>

      {total.hasDetail ? (
        <>
          <div className="ss-groups-head">
            <span className="muted small">
              {clubs > 1 ? "Every club, league and cups" : "League and cups"} · {minutesText(total.record.minutes)}
            </span>
            <span className="seg" role="radiogroup" aria-label="Show statistics as" onKeyDown={radioGroupKeyDown}>
              <button
                type="button"
                role="radio"
                aria-checked={shownMode === "per90"}
                tabIndex={shownMode === "per90" ? 0 : -1}
                className={shownMode === "per90" ? "on" : undefined}
                disabled={!per90Ok}
                title={per90Ok ? "Per 90 minutes played" : "Too few minutes for per 90 values"}
                onClick={() => pickMode("per90")}
              >
                {t("squadViews.per90")}
              </button>
              <button
                type="button"
                role="radio"
                aria-checked={shownMode === "total"}
                tabIndex={shownMode === "total" ? 0 : -1}
                className={shownMode === "total" ? "on" : undefined}
                title="Totals for the season"
                onClick={() => pickMode("total")}
              >
                {t("squadViews.total")}
              </button>
            </span>
          </div>
          <div className="ss-groups">
            {groups.map((g) => (
              <div key={g.title} className="ss-group">
                <h3>{g.title}</h3>
                <dl>
                  {g.stats.map((s) => {
                    const v = statValue(s, total.record, shownMode);
                    return (
                      <div key={s.label} className="ss-stat" title={s.title}>
                        <dt>{s.label}</dt>
                        <dd className={v.value === 0 ? "muted" : undefined}>{v.text}</dd>
                      </div>
                    );
                  })}
                </dl>
              </div>
            ))}
          </div>
        </>
      ) : (
        <p className="muted small ss-note">Scan again to see minutes, xG, passing, defending and goalkeeping statistics.</p>
      )}
    </section>
  );
}

function RatingCell({ rating }: { rating: number | null }) {
  return <td className={rating == null ? "num" : `num rated ${matchRatingBand(rating)}`}>{matchRating(rating)}</td>;
}

function LineRow({ line: l }: { line: SeasonLine }) {
  const d = l.detail ?? undefined;
  return (
    <tr>
      <td className="ss-club">
        <ListBadge kind="club" uid={l.club_uid} name={l.club} />
        <PlaceLink kind="club" uid={l.club_uid}>
          {l.club ?? "Unknown club"}
        </PlaceLink>
      </td>
      <td>{kindLabel(l.kind)}</td>
      <td className="num">{appsText(l.starts, l.subs)}</td>
      <td className="num">{d?.minutes?.toLocaleString("en-GB") ?? "–"}</td>
      <td className="num">{l.goals}</td>
      <td className="num">{l.assists}</td>
      <td className="num">{xgText(d?.xg)}</td>
      <td className="num">{xgText(d?.xa)}</td>
      <td className="num">{l.player_of_match}</td>
      <td className="num">{l.yellows}</td>
      <td className="num">{l.reds}</td>
      <RatingCell rating={averageRating(l)} />
    </tr>
  );
}

function TotalRow({ lines, clubs }: { lines: SeasonLine[]; clubs: number }) {
  const { record: r, hasDetail } = totalOf(lines);
  return (
    <tr className="ss-total">
      <td>Total</td>
      <td className="muted">{clubs > 1 ? `${clubs} clubs` : ""}</td>
      <td className="num">{appsText(r.starts, r.subs)}</td>
      <td className="num">{hasDetail ? r.minutes.toLocaleString("en-GB") : "–"}</td>
      <td className="num">{r.goals}</td>
      <td className="num">{r.assists}</td>
      <td className="num">{hasDetail ? xgText(r.xg) : "–"}</td>
      <td className="num">{hasDetail ? xgText(r.xa) : "–"}</td>
      <td className="num">{r.player_of_match}</td>
      <td className="num">{r.yellows}</td>
      <td className="num">{r.reds}</td>
      <RatingCell rating={averageRating({ rated_apps: r.rated_apps, rating_sum: r.rating_sum })} />
    </tr>
  );
}
