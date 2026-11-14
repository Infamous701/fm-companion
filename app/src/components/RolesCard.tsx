import type { ReactNode } from "react";
import { positionName } from "../lib/positionNames";
import { InfoTip } from "./parts";
import {
  barPercent,
  formatScore,
  scoreBand,
  scoreChange,
  scoreNow,
  type TopRole,
} from "../lib/roles";
import type { PlayerRoles } from "../bindings";

/**
 * His best roles over all positions (fm-store `roles`, `roles/fm27.json`), as role-and-position pairs; the same role can
 * appear at two positions. Clicking a row highlights the role's attributes in the Attributes card. In the At PA view
 * (`now` given) each score shows its change from today.
 */
export function RolesCard({
  tag,
  top,
  now,
  selected,
  onSelect,
}: {
  /** The PA pill at the right of the heading, in the PA view only. */
  tag?: ReactNode;
  /** The pairs to list, best first. */
  top: TopRole[];
  /** Today's roles, in the At PA view (for the change); `null` in the Now view. */
  now: PlayerRoles | null;
  selected: string | undefined;
  onSelect: (id: string | null) => void;
}) {
  return (
    <section className="card roles-card">
      <div className="card-title roles-title">
        <h2>Best roles</h2>
        <span className="badge role-phase">In possession</span>
        <InfoTip text="Click a role to highlight its attributes." />
        {tag}
      </div>
      <ol className="role-list">
        {top.map((t, i) => {
          const change = now ? scoreChange(scoreNow(now, t.position, t.role.name), t.role.score) : "";
          const on = t.id === selected;
          return (
            <li key={t.id}>
              <button
                className="role-row"
                aria-pressed={on}
                onClick={() => onSelect(on ? null : t.id)}
                title={`${t.role.name} as ${positionName(t.position)}: ${t.role.key.length} key and ${t.role.preferable.length} preferable attributes. Click to highlight them.`}
              >
                <span className="role-rank">{i + 1}</span>
                <span className="role-name">
                  {t.role.name}
                </span>
                <span className="role-pos" title={`${positionName(t.position)}, rated ${t.rating}`}>
                  {t.position} <span className="role-rating">{t.rating}</span>
                </span>
                <span className="role-bar" aria-hidden="true">
                  <span className={scoreBand(t.role.score)} style={{ width: `${barPercent(t.role.score)}%` }} />
                </span>
                <span className="role-score">{formatScore(t.role.score)}</span>
                <span className={`role-change${change.startsWith("+") ? " up" : change ? " down" : ""}`} aria-hidden={!change}>
                  {change}
                </span>
              </button>
            </li>
          );
        })}
      </ol>
    </section>
  );
}
