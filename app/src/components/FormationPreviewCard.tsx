import type { ReactNode } from "react";
import type { FormationFit, SquadMode } from "../bindings";
import type { RefreshPhase } from "../lib/useRefreshPulse";
import { InjuryMark } from "./InjuryTag";
import { PitchLines } from "./PitchLines";
import { TokenPhoto } from "./SquadPitch";
import { injuryText } from "../lib/injury";
import { ratingBand } from "../lib/ratings";
import { formatScore } from "../lib/roles";
import { shortRoleName, slotSpots } from "../lib/squad";

/**
 * A formation's XI on a pitch (role and score per player); a click on a player opens his profile. Injured players carry
 * the red cross and players back in training the amber one. With `newUids`, players not in the user's picked XI get a
 * distinct ring. With a `footer`, the footer replaces the "XI Avg · Best 11 Used" line.
 */
export function FormationPreviewCard({
  formation,
  heading,
  mode,
  onOpen,
  newUids,
  titleRight,
  controls,
  caption,
  footer,
  refresh,
  updating,
}: {
  formation: FormationFit;
  heading: string;
  mode: SquadMode;
  onOpen: (uid: number) => void;
  /** Slots whose player is not in the user's picked XI get the "new" ring. */
  newUids?: Set<number>;
  /** Action placed at the right end of the title row (e.g. "Analysis →"). */
  titleRight?: ReactNode;
  /** Extra controls in the second header row (the injury switch), opposite the formation name. */
  controls?: ReactNode;
  /** Replaces the formation's name beside the controls (e.g. "Your tactic · 4-2-3-1"). */
  caption?: string;
  /** Shown under the pitch. */
  footer?: ReactNode;
  /** Alternating refresh phase to pulse the card border on toggle changes. */
  refresh?: RefreshPhase;
  /** Dims the pitch while an updated XI is still loading. */
  updating?: boolean;
}) {
  const spots = slotSpots(formation.positions);
  const modeLabel = mode === "forecast" ? "Forecast" : mode === "pa" ? "PA" : "CA";
  const modeTitle =
    mode === "forecast" ? "Judged by the 3-year forecast" : mode === "pa" ? "Judged at potential ability" : "Judged by current ability";
  const modePill = (
    <span className="mode-pill" title={modeTitle}>
      {modeLabel}
    </span>
  );
  return (
    <section
      className="card sa-preview-card"
      aria-label={`${heading}: ${formation.name}`}
      data-card-refresh={refresh}
    >
      <div className="sa-card-head">
        {controls || titleRight ? (
          <>
            <h3>
              {heading} {modePill}
            </h3>
            {titleRight && <div className="ov-head-right">{titleRight}</div>}
            <div className="sa-card-head-tools">
              <span className="muted">{caption ?? formation.name}</span>
              {controls}
            </div>
          </>
        ) : (
          <>
            <h3>
              {heading} <span className="muted">· {formation.name}</span>
            </h3>
            {modePill}
          </>
        )}
      </div>
      {!footer && (
        <div className="sa-preview-meta data-updating-target" data-refresh={refresh} data-updating={updating ? "true" : undefined}>
          <span>
            XI Avg: <strong className={`rated ${ratingBand(formation.xi_avg)}`}>{formatScore(formation.xi_avg)}</strong>
          </span>
          <span>Best 11 Used: {formation.top11_fit}/11</span>
        </div>
      )}
      <div className="squad-pitch-wrap data-updating-target" data-updating={updating ? "true" : undefined}>
        <div className="pitch squad-pitch" role="group" aria-label={`${formation.name} optimal XI`}>
          <PitchLines />
          {formation.slots.map((slot, i) => {
            const empty = slot.uid === null;
            const roleShort = slot.role ? shortRoleName(slot.role) : null;
            const isNew = newUids !== undefined && slot.uid !== null && newUids.has(slot.uid);
            const hurt = slot.uid !== null ? injuryText(slot) : null;
            const label =
              slot.uid !== null && slot.name
                ? `${slot.position}: ${slot.name}${slot.role ? ` (${slot.role})` : ""}${slot.score !== null ? ` ${formatScore(slot.score)}` : ""}${isNew ? ". Not in your XI" : ""}${hurt ? `. ${hurt}` : ""}`
                : `${slot.position}: no eligible player`;
            return (
              <button
                key={slot.index}
                type="button"
                className="squad-token"
                data-empty={empty}
                data-new={isNew || undefined}
                style={{ left: `${spots[i].x}%`, top: `${spots[i].y}%` }}
                onClick={() => slot.uid !== null && onOpen(slot.uid)}
                title={label}
                aria-label={label}
              >
                <span className="token-ring">
                  {slot.uid !== null ? (
                    <TokenPhoto uid={slot.uid} name={slot.name} />
                  ) : (
                    <span className="token-photo token-none">{slot.position}</span>
                  )}
                  {slot.score !== null && <span className="token-score">{formatScore(slot.score)}</span>}
                  {hurt && (
                    <span className="token-injury" data-stage={slot.injury}>
                      <InjuryMark facts={slot} />
                    </span>
                  )}
                </span>
                <span className="token-name">{slot.short_name ?? slot.position}</span>
                {roleShort && <span className="token-role">{roleShort}</span>}
              </button>
            );
          })}
        </div>
      </div>
      {footer}
    </section>
  );
}
