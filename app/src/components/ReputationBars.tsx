import { REPUTATION_MAX, reputationBand, reputationFill } from "../lib/reputation";

type Rep = number | null | undefined;

/**
 * Home, current and world reputation as three bars on the game's 0-10,000 scale, coloured by band, with the number
 * at the end. The bars use a square-root scale (most people are far below the top), which the tooltip says.
 */
export function ReputationBars({ home, current, world }: { home: Rep; current: Rep; world: Rep }) {
  const rows: [string, Rep][] = [
    ["Home", home],
    ["Current", current],
    ["World", world],
  ];
  return (
    <div className="rep-bars">
      {rows.map(([label, value]) => {
        const known = value != null;
        const band = known ? reputationBand(value) : null;
        return (
          <div
            key={label}
            className="rep-row"
            title={known ? `${label} reputation ${value} of ${REPUTATION_MAX.toLocaleString("en-GB")} (the bar uses a square-root scale)` : `${label} reputation: unknown`}
          >
            <span className="rep-label">{label}</span>
            <span className="rep-track" aria-hidden="true">
              {known && <i className={band ?? undefined} style={{ width: `${reputationFill(value) * 100}%` }} />}
            </span>
            <b className={band ? `rated ${band}` : "muted"}>{known ? value : "?"}</b>
          </div>
        );
      })}
    </div>
  );
}
