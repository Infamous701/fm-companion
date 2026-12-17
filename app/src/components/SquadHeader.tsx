import type { KeyboardEvent } from "react";
import type { ClubRow, LeagueBenchmark, SquadView, StaffSquadView } from "../bindings";
import { useTranslation } from "../i18n";
import { Badge } from "./Badge";
import { CompareTrayBar } from "./CompareTray";
import { LEVEL_KIND, levelWord, reputationLevelWord } from "../lib/clubLevels";
import { useApp } from "../lib/context";
import { formatWage } from "../lib/money";
import { leagueRankText } from "../lib/overview";
import { SQUAD_VIEWS, type SquadViewChoice } from "../lib/squad";
import { roleCoverageCounts } from "../lib/staffSquad";
import { tabForKey } from "../lib/tabs";

export type SquadTab = "overview" | "players" | "analysis" | "staff";

const TABS: { value: SquadTab; label: string }[] = [
  { value: "overview", label: "Overview" },
  { value: "players", label: "Players" },
  { value: "analysis", label: "Analysis" },
  { value: "staff", label: "Staff" },
];

type Person = { label: string; name: string | null; uid: number | null; kind: "player" | "staff" };

/**
 * The Squad screen's one header card: crest, name and facts; head coach and captains (links that open the profile);
 * facility levels; the metrics (the staff's on the Staff tab); and under them the tabs (Left/Right move between
 * them) with the "Judge by" switch. On the Players tab the stale-tactic note sits under the card.
 */
export function SquadHeader({
  view,
  club,
  tab,
  onTab,
  mode,
  onMode,
  league,
  staffView,
  staffCaps,
  onOpenPerson,
}: {
  view: SquadView;
  club: ClubRow | null;
  tab: SquadTab;
  onTab: (t: SquadTab) => void;
  mode: SquadViewChoice;
  onMode: (m: SquadViewChoice) => void;
  league: LeagueBenchmark | null;
  staffView: StaffSquadView | null;
  staffCaps: Record<string, number>;
  onOpenPerson: (kind: "player" | "staff", uid: number) => void;
}) {
  const { t } = useTranslation("screens");
  const { money } = useApp();
  const level = reputationLevelWord(club?.reputation_level);
  // the tactic shown is an older one: the latest read of the save failed (visible, not only in a tooltip)
  const stale = view.tactic ? view.tactic_note : null;
  const avgCa = club?.first_team_avg_ca != null ? Math.round(club.first_team_avg_ca) : null;
  const avgPa = club?.first_team_avg_pa != null ? Math.round(club.first_team_avg_pa) : null;
  const staffAvgCa = staffView?.avg_ca != null ? Math.round(staffView.avg_ca) : null;
  const staffAvgPa = staffView?.avg_pa != null ? Math.round(staffView.avg_pa) : null;
  const staffCov = staffView ? roleCoverageCounts(staffView, staffCaps) : null;
  const rank = leagueRankText(league);

  const people: Person[] = club
    ? [
        { label: t("clubProfile.headCoach"), name: club.head_coach, uid: club.head_coach_uid, kind: "staff" },
        { label: t("clubProfile.captain"), name: club.captain, uid: club.captain_uid, kind: "player" },
        { label: t("clubProfile.viceCaptain"), name: club.vice_captain, uid: club.vice_captain_uid, kind: "player" },
      ].filter((p) => p.name) as Person[]
    : [];
  const facilities: [string, string][] = club
    ? ([
        [t("clubProfile.training"), levelWord(LEVEL_KIND.training_facilities, club.training_facilities)],
        [t("squadViews.youthShort"), levelWord(LEVEL_KIND.youth_facilities, club.youth_facilities)],
        [t("squadViews.academyShort"), levelWord(LEVEL_KIND.academy_coaching, club.academy_coaching)],
        [t("squadViews.recruitmentShort"), levelWord(LEVEL_KIND.youth_recruitment, club.youth_recruitment)],
      ] as [string, string][]).filter(([, v]) => v !== "")
    : [];

  const onTabKey = (e: KeyboardEvent<HTMLButtonElement>, current: SquadTab) => {
    const next = tabForKey(
      TABS.map((t) => t.value),
      current,
      e.key,
    );
    if (!next) return;
    e.preventDefault();
    onTab(next);
    requestAnimationFrame(() => document.getElementById(`squad-tab-${next}`)?.focus());
  };

  return (
    <>
      <header className="card squad-head">
        <div className="squad-head-top">
          <div className="squad-head-id">
            <Badge kind="club" uid={view.club_uid} className="squad-crest" />
            <div className="squad-head-text">
              <h2 className="squad-title">{view.club_name}</h2>
              <div className="squad-head-facts">
                {club?.nation && (
                  <span>
                    <Badge kind="nation" uid={club.nation_uid} className="squad-head-pic" /> {club.nation}
                  </span>
                )}
                {club?.division && (
                  <span>
                    <Badge kind="competition" uid={club.competition_uid} className="squad-head-pic" /> {club.division}
                  </span>
                )}
                {level && <span>{level} reputation</span>}
              </div>
            </div>
          </div>
          {(people.length > 0 || facilities.length > 0) && (
            <div className="squad-head-zone">
              {people.length > 0 && (
                <dl className="squad-head-people">
                  {people.map((p) => (
                    <div key={p.label}>
                      <dt>{p.label}</dt>
                      <dd>
                        {p.uid != null ? (
                          <button type="button" className="link-button" onClick={() => onOpenPerson(p.kind, p.uid as number)}>
                            {p.name}
                          </button>
                        ) : (
                          p.name
                        )}
                      </dd>
                    </div>
                  ))}
                </dl>
              )}
              {facilities.length > 0 && (
                <p className="squad-head-facilities">
                  {facilities.map(([k, v], i) => (
                    <span key={k}>
                      {i > 0 && <span className="squad-head-dot" aria-hidden="true">·</span>}
                      {k} <strong>{v}</strong>
                    </span>
                  ))}
                </p>
              )}
            </div>
          )}
          {tab === "staff" && staffView ? (
            <div className="squad-head-metrics">
              <Metric label={t("squadViews.backroomStaff")} value={String(staffView.total_staff)} />
              {staffCov && <Metric label={t("squadViews.roleCoverage")} value={`${staffCov.covered} / ${staffCov.total}`} />}
              <Metric label={t("squadViews.avgStaffCaPa")} value={`${staffAvgCa ?? "—"} / ${staffAvgPa ?? "—"}`} />
              <Metric label={t("squadViews.staffWage")} value={formatWage(staffView.total_wage, money)} />
            </div>
          ) : club ? (
            <div className="squad-head-metrics">
              <Metric label={t("clubProfile.firstTeam")} value={String(club.first_team_players)} />
              <Metric label={t("squadViews.avgCaPa")} value={`${avgCa ?? "—"} / ${avgPa ?? "—"}`} />
              <Metric label={t("clubProfile.avgAge")} value={club.first_team_avg_age != null ? club.first_team_avg_age.toFixed(1) : "—"} />
              {rank && <Metric label={t("squadViews.leagueRank")} value={rank} />}
            </div>
          ) : null}
        </div>
        <div className="squad-head-bottom">
          <div className="squad-tabs" role="tablist" aria-label="Squad view">
            {TABS.map((item) => (
              <button
                key={item.value}
                id={`squad-tab-${item.value}`}
                type="button"
                role="tab"
                aria-selected={tab === item.value}
                aria-controls={`squad-panel-${item.value}`}
                tabIndex={tab === item.value ? 0 : -1}
                onClick={() => onTab(item.value)}
                onKeyDown={(e) => onTabKey(e, item.value)}
              >
                {t(`squad.${item.value}`, { defaultValue: item.label })}
              </button>
            ))}
          </div>
          <span className="list-spacer">
            <CompareTrayBar />
          </span>
          <div className="squad-judge">
            <span>{t("squad.judgeBy")}</span>
            <div
              className="squad-switch"
              role="group"
              aria-label={tab === "staff" ? "Judge staff" : "Judge the squad"}
              title={
                tab === "staff"
                  ? "CA: current attributes. PA: projected attributes if they reach their potential."
                  : "CA: current attributes. Forecast: expected attributes in 3 years. PA: projected attributes if they reach their potential (not a forecast; can lower an older player's score)."
              }
            >
              {SQUAD_VIEWS.filter((o) => tab !== "staff" || o.value !== "forecast").map((o) => {
                const pressed = tab === "staff" && mode === "forecast" ? o.value === "now" : mode === o.value;
                const modeKey = o.value === "now" ? "ca" : o.value;
                return (
                  <button key={o.value} type="button" aria-pressed={pressed} onClick={() => onMode(o.value)}>
                    {t(`squad.${modeKey}`, { defaultValue: o.label })}
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </header>
      {tab === "players" && stale && (
        <p className="squad-note" role="note">
          The last read of your save failed, so this is the tactic as of the read before: {stale}
        </p>
      )}
    </>
  );
}

function Metric({ label, value }: { label: string; value: string }) {
  return (
    <div>
      <span className="squad-metric-label">{label}</span>
      <strong className="squad-metric-value">{value}</strong>
    </div>
  );
}
