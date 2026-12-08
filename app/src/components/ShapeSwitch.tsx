import type { BestXiShape } from "../lib/overview";

/**
 * The `Best XI | Your XI` switch on the Overview's formation card: the app's best XI for the squad, or the XI picked
 * in FM. The card shows the switch only when FM has an XI picked.
 */
export function ShapeSwitch({ value, onChange }: { value: BestXiShape; onChange: (v: BestXiShape) => void }) {
  const options: [BestXiShape, string, string][] = [
    ["best", "Best XI", "The best formation and eleven for your squad"],
    ["yours", "Your XI", "Your XI as picked in FM, in your tactic"],
  ];
  return (
    <div className="squad-switch" role="group" aria-label="Best XI or your XI">
      {options.map(([v, label, title]) => (
        <button key={v} type="button" aria-pressed={value === v} title={title} onClick={() => onChange(v)}>
          {label}
        </button>
      ))}
    </div>
  );
}
