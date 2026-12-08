import type { BestXiInjured } from "../lib/overview";

/**
 * The `All | Fit only` switch for injured players in the best XI, shared by the Overview and the
 * Analysis tab (one setting kept in `Squad.tsx`). With `disabledTitle` the buttons are greyed out with that tooltip,
 * showing All (the Overview's Your XI, which is shown as picked in FM); the saved choice is kept for Best XI.
 */
export function InjurySwitch({
  value,
  onChange,
  disabledTitle,
}: {
  value: BestXiInjured;
  onChange: (v: BestXiInjured) => void;
  disabledTitle?: string;
}) {
  return (
    <div className="squad-switch" role="group" aria-label="Injured players in the best XI" title={disabledTitle}>
      {(
        [
          ["all", "All"],
          ["fit", "Fit only"],
        ] as [BestXiInjured, string][]
      ).map(([v, label]) => (
        <button
          key={v}
          type="button"
          // greyed out, the XI shown counts everyone (injured players marked), so All reads as the state
          aria-pressed={disabledTitle !== undefined ? v === "all" : value === v}
          disabled={disabledTitle !== undefined}
          title={disabledTitle ? undefined : v === "all" ? "Count every player, injured or not" : "Leave out players who are injured now"}
          onClick={() => onChange(v)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}
