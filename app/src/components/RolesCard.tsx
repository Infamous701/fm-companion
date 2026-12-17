import type { ReactNode } from "react";
import { useTranslation } from "../i18n";
import { positionName } from "../lib/positionNames";
import { InfoTip } from "./parts";
import { PositionList } from "./PositionList";
import { PositionRatings } from "./PositionRatings";
import {
  barPercent,
  formatScore,
  roleName,
  scoreBand,
  scoreChange,
  scoreNow,
  type TopRole,
} from "../lib/roles";
import type { NamedValue, PlayerRoles } from "../bindings";
import type { RefreshPhase } from "../lib/useRefreshPulse";

/**
 * Positions and roles in one card: the pitch of position ratings on the left, his best roles over all positions
 * (fm-store `roles`, `roles/fm27.json`) on the right, as role-and-position pairs (the same role can appear at two
 * positions). Each role row carries its position's rating, so the plain position list is shown only when there are no
 * roles to list. Clicking a role highlights its attributes in the Attributes card and its position on the pitch. In
 * the At PA view (`now` given) each score shows its change from today.
 */
export function PositionsRolesCard({
  ratings,
  best,
  positions,
  viewSwitch,
  top,
  now,
  selected,
  onSelect,
  refresh,
  updating = false,
}: {
  /** Every position's 1-20 rating, for the pitch. */
  ratings: ReadonlyMap<string, number>;
  best: string | null;
  /** The positions rated 10+, listed only when there are no roles. */
  positions: NamedValue[];
  /** The CA / PA switch, at the right of the heading (players who can be projected only). */
  viewSwitch?: ReactNode;
  /** The pairs to list, best first; empty when there are none. */
  top: TopRole[];
  /** Today's roles, in the At PA view (for the change); `null` in the Now view. */
  now: PlayerRoles | null;
  selected: string | undefined;
  onSelect: (id: string | null) => void;
  refresh?: RefreshPhase;
  updating?: boolean;
}) {
  const { t } = useTranslation("screens");
  const picked = top.find((item) => item.id === selected)?.position;
  return (
    <section className="card roles-card" data-card-refresh={refresh}>
      <div className="card-title roles-title">
        <h2>{top.length > 0 ? t("profile.bestRoles") : t("profile.positions")}</h2>
        {top.length > 0 && (
          <>
            <span className="badge role-phase">{t("profile.inPossession")}</span>
            <InfoTip text="Click a role to highlight its attributes and position on the pitch, or click the active role to clear." />
          </>
        )}
        {viewSwitch && <span className="roles-switch">{viewSwitch}</span>}
      </div>
      <div className="positions-body">
        <PositionRatings ratings={ratings} best={best} picked={picked} />
        {top.length > 0 ? (
          <ol
            className={`role-list data-updating-target${now ? " with-change" : ""}`}
            data-refresh={refresh}
            data-updating={updating ? "true" : undefined}
          >
            {top.map((t) => {
              const change = now ? scoreChange(scoreNow(now, t.position, t.role.name), t.role.score) : "";
              const on = t.id === selected;
              return (
                <li key={t.id}>
                  <button
                    className="role-row"
                    aria-pressed={on}
                    onClick={() => onSelect(on ? null : t.id)}
                    title={`${roleName(t.role.name)} as ${positionName(t.position)}: ${t.role.key.length} key and ${t.role.preferable.length} preferable attributes. ${on ? "Click to clear highlight." : "Click to highlight them."}`}
                  >
                    <span className="role-name">{roleName(t.role.name)}</span>
                    <span className="role-pos" title={`${positionName(t.position)}, rated ${t.rating}`}>
                      {t.position} <span className="role-rating">{t.rating}</span>
                    </span>
                    <span className="role-bar" aria-hidden="true">
                      <span className={scoreBand(t.role.score)} style={{ width: `${barPercent(t.role.score)}%` }} />
                    </span>
                    <span className="role-score">{formatScore(t.role.score)}</span>
                    {now && (
                      <span className={`role-change${change.startsWith("+") ? " up" : change ? " down" : ""}`} aria-hidden={!change}>
                        {change}
                      </span>
                    )}
                  </button>
                </li>
              );
            })}
          </ol>
        ) : (
          <PositionList positions={positions} best={best} />
        )}
      </div>
    </section>
  );
}
