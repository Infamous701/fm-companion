import type { BestXiShape } from "../lib/overview";

/**
 * The `Best | Yours` switch on the Overview's Best XI card: the best shape for the squad, or the best eleven in the
 * user's own tactic. The tooltips name each shape; the card shows the switch only when the two differ.
 */
export function ShapeSwitch({
  value,
  onChange,
  bestName,
  yoursName,
}: {
  value: BestXiShape;
  onChange: (v: BestXiShape) => void;
  bestName: string;
  yoursName: string;
}) {
  const options: [BestXiShape, string, string][] = [
    ["best", "Best", `The best shape for your squad: ${bestName}`],
    ["yours", "Yours", `The best eleven in your tactic's shape: ${yoursName}`],
  ];
  return (
    <div className="squad-switch" role="group" aria-label="Formation of the best XI">
      {options.map(([v, label, title]) => (
        <button key={v} type="button" aria-pressed={value === v} title={title} onClick={() => onChange(v)}>
          {label}
        </button>
      ))}
    </div>
  );
}
