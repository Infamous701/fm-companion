import { useMemo } from "react";
import type { FieldDef, Filter } from "../bindings";
import { useApp } from "../lib/context";
import { chipsFor } from "../lib/filters";
import { ClearIcon, CloseIcon } from "./Icons";

/**
 * What is filtering the list, one chip per condition (a field's min and max share a chip). The ×
 * removes it; clicking the chip asks for that field to be shown in the filter sheet.
 */
export function FilterChips({ defs, filters, onChange, onEdit }: {
  defs: FieldDef[];
  filters: Filter[];
  onChange: (filters: Filter[]) => void;
  onEdit: (field: string) => void;
}) {
  const { money } = useApp();
  const byKey = useMemo(() => new Map(defs.map((d) => [d.key, d])), [defs]);
  const chips = chipsFor(filters, byKey, money);
  if (chips.length === 0) return null;
  return (
    <div className="fchips" aria-label="Active filters">
      {chips.map((c) => (
        <span className="fchip" key={c.key}>
          <button className="fchip-label" title="Change this in the filter sheet" onClick={() => onEdit(c.field)}>
            {c.text}
          </button>
          <button
            className="fchip-x"
            aria-label={`Remove: ${c.text}`}
            onClick={() => onChange(filters.filter((_, i) => !c.indexes.includes(i)))}
          >
            <CloseIcon />
          </button>
        </span>
      ))}
      <button className="btn quiet clear-btn" onClick={() => onChange([])}>
        <ClearIcon />
        Clear all
      </button>
    </div>
  );
}
