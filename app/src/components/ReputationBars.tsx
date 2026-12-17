import { useTranslation } from "../i18n";
import { formatNumber } from "../lib/format";
import { REPUTATION_MAX, reputationBand, reputationFill } from "../lib/reputation";

type Rep = number | null | undefined;

/**
 * Home, current and world reputation as three bars on the game's 0-10,000 scale, coloured by band, with the number
 * at the end. The bars use a square-root scale (most people are far below the top), which the tooltip says.
 */
export function ReputationBars({ home, current, world }: { home: Rep; current: Rep; world: Rep }) {
  const { t } = useTranslation("screens");
  const rows: [string, string, Rep][] = [
    ["home", t("profile.repHome"), home],
    ["current", t("profile.repCurrent"), current],
    ["world", t("profile.repWorld"), world],
  ];
  return (
    <div className="rep-bars">
      {rows.map(([key, label, value]) => {
        const known = value != null;
        const band = known ? reputationBand(value) : null;
        return (
          <div
            key={key}
            className="rep-row"
            title={known ? `${label}: ${formatNumber(value)} / ${formatNumber(REPUTATION_MAX)}` : `${label}: ?`}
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
