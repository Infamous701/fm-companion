import { LINES, POSITION_SPOTS } from "../lib/pitch";
import { SHIRT_PATH, SHIRT_VIEWBOX } from "../lib/shirt";
import { CloseIcon } from "./Icons";

/**
 * Best position as a football pitch: our goal at the bottom, the attack at the top, each position
 * where it plays. Click a position to include it; click again to remove it. The line buttons pick
 * a whole line (attack, midfield, defence) at once.
 */
export function PositionPitch({ picked, onToggle, onSetMany }: {
  picked: Set<string>;
  onToggle: (position: string) => void;
  /** Replaces the picked set. */
  onSetMany: (positions: string[]) => void;
}) {
  return (
    <div className="pitch-wrap">
      <div className="pitch" role="group" aria-label="Best position">
        <svg className="pitch-lines" viewBox="0 0 100 110" preserveAspectRatio="none" aria-hidden="true">
          <rect x="1.5" y="1.5" width="97" height="107" rx="2" />
          <path d="M1.5 55h97" />
          <circle cx="50" cy="55" r="9.5" />
          <rect x="22" y="1.5" width="56" height="16" />
          <rect x="37" y="1.5" width="26" height="6.5" />
          <rect x="22" y="92.5" width="56" height="16" />
          <rect x="37" y="102" width="26" height="6.5" />
        </svg>
        {Object.entries(POSITION_SPOTS).map(([pos, s]) => (
          <button
            key={pos}
            className="pitch-spot"
            style={{ left: `${s.x}%`, top: `${s.y}%` }}
            aria-pressed={picked.has(pos)}
            title={picked.has(pos) ? `Remove ${pos}` : `Include ${pos}`}
            onClick={() => onToggle(pos)}
          >
            <svg className="shirt" viewBox={SHIRT_VIEWBOX} aria-hidden="true">
              <path d={SHIRT_PATH} />
            </svg>
            <span className="shirt-code">{pos}</span>
          </button>
        ))}
      </div>
      <div className="pitch-lines-bar">
        {LINES.map((l) => {
          const all = l.positions.every((p) => picked.has(p));
          return (
            <button
              key={l.name}
              className="qf"
              aria-pressed={all}
              onClick={() =>
                onSetMany(all ? [...picked].filter((p) => !l.positions.includes(p)) : [...new Set([...picked, ...l.positions])])
              }
            >
              {l.name}
            </button>
          );
        })}
        {picked.size > 0 && (
          <button className="qf qf-clear" aria-label="Clear positions" title="Clear positions" onClick={() => onSetMany([])}>
            <CloseIcon />
          </button>
        )}
      </div>
    </div>
  );
}
