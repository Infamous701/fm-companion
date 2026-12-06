import type { BestXiInjured } from "../lib/overview";

/**
 * The `All | Fit only` switch for injured players in the best XI, shared by the Overview and the
 * Analysis tab (one setting kept in `Squad.tsx`).
 */
export function InjurySwitch({ value, onChange }: { value: BestXiInjured; onChange: (v: BestXiInjured) => void }) {
  return (
    <div className="squad-switch" role="group" aria-label="Injured players in the best XI">
      {(
        [
          ["all", "All"],
          ["fit", "Fit only"],
        ] as [BestXiInjured, string][]
      ).map(([v, label]) => (
        <button
          key={v}
          type="button"
          aria-pressed={value === v}
          title={v === "all" ? "Count every player, injured or not" : "Leave out players who are injured now"}
          onClick={() => onChange(v)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}
