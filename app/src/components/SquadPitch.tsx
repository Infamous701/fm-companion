import { useState } from "react";
import type { OtherPosition, SlotPick } from "../bindings";
import { useApp } from "../lib/context";
import { initials } from "../lib/initials";
import { pictureUrl } from "../lib/pictures";
import { POSITION_SPOTS } from "../lib/pitch";
import { formatScore } from "../lib/roles";
import { bestAtHome, coverLabel, NOT_PICKED_TEXT, notPicked, shortRoleName, slotEmptyText, slotSpots } from "../lib/squad";
import { Badge } from "./Badge";
import { InjuryIcon, TokenSilhouetteIcon } from "./Icons";
import { injuryText, injuryTitle } from "../lib/injury";
import { PitchLines } from "./PitchLines";

/**
 * A player's round photo on the pitch, from the game's graphics folder, when "Player & staff photos" is on in Settings.
 * Their initials hold the place until it loads, and stay when he has no photo, no pack has one, or photos are off
 * (falling back to a silhouette only when no initials can be derived).
 */
export function TokenPhoto({ uid, name }: { uid: number; name?: string | null }) {
  const { listPhotos } = useApp();
  const src = listPhotos ? pictureUrl("person", uid) : null;
  const [loaded, setLoaded] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const letters = name ? initials(name) : "";
  return (
    <span className="token-photo" aria-hidden="true">
      {letters ? (
        <span className="token-initials">{letters}</span>
      ) : (
        <span className="token-silhouette">
          <TokenSilhouetteIcon />
        </span>
      )}
      {src && failed !== src && (
        <img
          className={loaded === src ? "loaded" : undefined}
          src={src}
          alt=""
          decoding="async"
          onLoad={() => setLoaded(src)}
          onError={() => setFailed(src)}
        />
      )}
    </span>
  );
}

/** Where an unused position's spot goes sideways, when it is not where a used slot of that position would be. */
const OTHER_SPOT_X: Record<string, number> = { DL: 11, DR: 89 };

/**
 * The best XI on a drawn pitch: one token per slot of the formation at its place, with the starter's photo, his score,
 * his flag and his name, ringed by how well the slot is covered (a dot when someone is future cover). Clicking a token
 * selects the slot; its depth shows beside the pitch. A slot FM leaves empty (`selection` "mine") says "Not picked", still
 * ringed by how deep the club is there; `note` goes under the caption (when FM has no XI picked).
 */
export function SquadPitch({
  slots,
  others,
  selected,
  selectedOther,
  caption,
  captionTitle,
  note,
  selection = "mine",
  onSelect,
  onSelectOther,
}: {
  slots: SlotPick[];
  /** The positions the tactic does not use: dim spots, each clickable. */
  others: OtherPosition[];
  /** The picked slot, unless a position the tactic does not use is picked. */
  selected: number | null;
  selectedOther: string | null;
  caption?: string | null;
  captionTitle?: string;
  /** A line under the caption. */
  note?: string | null;
  /** Whose XI the slots hold: the game's ("mine"), where an empty slot is one FM leaves empty, or the computed best. */
  selection?: "mine" | "best";
  onSelect: (index: number) => void;
  onSelectOther: (position: string) => void;
}) {
  const { listBadges } = useApp();
  const spots = slotSpots(slots.map((s) => s.position));
  return (
    <div className="squad-pitch-wrap has-caption">
      <div className="pitch squad-pitch" role="group" aria-label="Squad XI">
        <PitchLines />
        {slots.map((slot, i) => {
          const who = slot.starter;
          const emptyText = notPicked(slot, selection) ? NOT_PICKED_TEXT : slotEmptyText();
          const roleName = slot.role ?? who?.role ?? null;
          const label = who
            ? `${slot.position}: ${who.name}, ${roleName ?? who.role} ${formatScore(who.score)}. ${coverLabel(slot.cover, slot.needed)}${slot.future_cover ? ", future cover in the youth or B team" : ""}${who && !who.first_team ? ". He is not in the first team" : ""}${who && injuryText(who) ? `. ${injuryTitle(who)}` : ""}`
            : notPicked(slot, selection)
              ? `${slot.position}${slot.role ? ` (${slot.role})` : ""}: ${emptyText} in FM. ${coverLabel(slot.cover, slot.needed)}`
              : `${slot.position}${slot.role ? ` (${slot.role})` : ""}: ${emptyText}`;
          return (
            <button
              key={slot.index}
              type="button"
              className="squad-token"
              data-cover={slot.cover.toLowerCase()}
              data-selected={slot.index === selected}
              aria-pressed={slot.index === selected}
              data-empty={who === null}
              style={{ left: `${spots[i].x}%`, top: `${spots[i].y}%` }}
              onClick={() => onSelect(slot.index)}
              title={label}
              aria-label={label}
            >
              <span className="token-ring">
                {who ? <TokenPhoto uid={who.uid} name={who.name} /> : <span className="token-photo token-none">{slot.position}</span>}
                {who && <span className="token-score">{formatScore(who.score)}</span>}
                {who && listBadges && <Badge kind="nation" uid={who.nation_uid} className="token-flag" />}
                {slot.future_cover && <span className="token-future" />}
                {who && injuryText(who) && (
                  <span className="token-injury" data-stage={who.injury}>
                    <InjuryIcon size={11} />
                  </span>
                )}
              </span>
              <span className="token-name">{who ? who.short_name : emptyText}</span>
              {roleName && <span className="token-role">{shortRoleName(roleName)}</span>}
            </button>
          );
        })}
        {others.map((o) => {
          const best = bestAtHome(o.depth);
          const home = POSITION_SPOTS[o.position] ?? { x: 50, y: 50 };
          // the full backs sit further out than a used slot would, clear of a back three's spread
          const spot = { ...home, x: OTHER_SPOT_X[o.position] ?? home.x };
          const label = best
            ? `${o.position}, not in your formation. Your best here: ${best.name}, ${best.role} ${formatScore(best.score)}`
            : `${o.position}, not in your formation. ${slotEmptyText()}`;
          const picked = o.position === selectedOther;
          return (
            <button
              key={`other-${o.position}`}
              type="button"
              className="squad-token"
              data-other="true"
              data-selected={picked}
              aria-pressed={picked}
              data-empty="true"
              style={{ left: `${spot.x}%`, top: `${spot.y}%` }}
              onClick={() => onSelectOther(o.position)}
              title={label}
              aria-label={label}
            >
              <span className="token-ring">
                <span className="token-photo token-none">{o.position}</span>
              </span>
            </button>
          );
        })}
      </div>
      <div className="squad-pitch-caption">
        {caption && (
          <div className="squad-pitch-tactic" title={captionTitle}>
            {caption}
          </div>
        )}
        {note && <div className="squad-pitch-note">{note}</div>}
        <div className="squad-pitch-legend" aria-label="Pitch ring legend">
          <span className="legend-item" title="Strong first-team depth">
            <span className="legend-ring covered" aria-hidden="true" />
            Covered
          </span>
          <span className="legend-item" title="Thin first-team depth">
            <span className="legend-ring thin" aria-hidden="true" />
            Thin
          </span>
          <span className="legend-item" title="No first-team backup">
            <span className="legend-ring none" aria-hidden="true" />
            No depth
          </span>
          <span className="legend-item" title="Youth or B-team prospect covers this slot">
            <span className="legend-dot future" aria-hidden="true" />
            Future cover
          </span>
          <span className="legend-item" title="Position not in your formation (click to inspect)">
            <span className="legend-ring other" aria-hidden="true" />
            Unused
          </span>
        </div>
      </div>
    </div>
  );
}
