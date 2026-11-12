import { useMemo } from "react";
import type { FieldDef, Filter } from "../bindings";
import { useApp } from "../lib/context";
import { offeredFields } from "../lib/columnMenu";
import { chipsFor, type MyClub } from "../lib/filters";
import { ClearIcon, CloseIcon, PlusIcon } from "./Icons";

/**
 * What is filtering the list, one chip per condition (a field's min and max share a chip). The ×
 * removes it; clicking the chip asks for that field to be shown in the filter sheet.
 */
export function FilterChips({ defs, filters, onChange, onEdit, offerColumn, onAddColumn, onAddColumns, myClub = null }: {
  defs: FieldDef[];
  filters: Filter[];
  onChange: (filters: Filter[]) => void;
  onEdit: (field: string) => void;
  /** The heading of the column a chip's field could be shown as, or null when it already is one (or cannot be). */
  offerColumn?: (field: string) => string | null;
  /** The manager’s club, so its filter reads "My team: ...". */
  myClub?: MyClub | null;
  /** The "+" on a chip was clicked: show that field as a column. */
  onAddColumn?: (field: string) => void;
  /** The row's "+ Columns" was clicked: show all of these fields as columns. */
  onAddColumns?: (fields: string[]) => void;
}) {
  const { money } = useApp();
  const byKey = useMemo(() => new Map(defs.map((d) => [d.key, d])), [defs]);
  const chips = chipsFor(filters, byKey, money, myClub);
  if (chips.length === 0) return null;
  // with two or more fields to offer, one button adds them all (with one, the chip's own "+" is enough)
  const offered = offerColumn ? offeredFields(chips.map((c) => c.field), offerColumn) : [];
  return (
    <div className="fchips" aria-label="Active filters">
      {chips.map((c) => {
        const offer = onAddColumn ? offerColumn?.(c.field) ?? null : null;
        return (
        <span className="fchip" key={c.key}>
          <button className="fchip-label" title="Change this in the filter sheet" onClick={() => onEdit(c.field)}>
            {c.text}
          </button>
          {offer && (
            <button className="fchip-add" title={`Show ${offer} as a column`} aria-label={`Show ${offer} as a column`} onClick={() => onAddColumn?.(c.field)}>
              <PlusIcon />
            </button>
          )}
          <button
            className="fchip-x"
            aria-label={`Remove: ${c.text}`}
            onClick={() => onChange(filters.filter((_, i) => !c.indexes.includes(i)))}
          >
            <CloseIcon />
          </button>
        </span>
        );
      })}
      {onAddColumns && offered.length >= 2 && (
        <button
          className="btn quiet add-cols-btn"
          title={`Show these ${offered.length} filtered fields as columns`}
          onClick={() => onAddColumns(offered)}
        >
          <PlusIcon />
          {offered.length} columns
        </button>
      )}
      {/* with one chip, its own × does the same */}
      {chips.length > 1 && (
        <button className="btn quiet clear-btn" onClick={() => onChange([])}>
          <ClearIcon />
          Clear all
        </button>
      )}
    </div>
  );
}
