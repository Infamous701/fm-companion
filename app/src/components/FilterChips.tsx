import { useMemo } from "react";
import type { FieldDef, Filter } from "../bindings";
import { useTranslation } from "../i18n";
import { useApp } from "../lib/context";
import { offeredFields } from "../lib/columnMenu";
import { chipsFor, type MyClub } from "../lib/filters";
import { ClearIcon, CloseIcon, PlusIcon } from "./Icons";

const NON_PANEL_FIELDS = new Set(["club_uid", "realistic_for", "value_max_or_null", "wage_max_or_null"]);

/**
 * What is filtering the list, one chip per condition (a field's min and max share a chip). The ×
 * removes it; clicking the chip asks for that field to be shown in Filters.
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
  const { t } = useTranslation("screens");
  const { money } = useApp();
  const byKey = useMemo(() => new Map(defs.map((d) => [d.key, d])), [defs]);
  const chips = chipsFor(filters, byKey, money, myClub);
  if (chips.length === 0) return null;
  // with two or more fields to offer, one button adds them all (with one, the chip's own "+" is enough)
  // (a ruled-out trait's column would be empty in every row, so it is not offered)
  const offered = offerColumn ? offeredFields(chips.filter((c) => !c.out).map((c) => c.field), offerColumn) : [];
  return (
    <div className="fchips" aria-label={t("filterChips.activeAria")}>
      {chips.map((c) => {
        const offer = onAddColumn && !c.out ? offerColumn?.(c.field) ?? null : null;
        const editable = !NON_PANEL_FIELDS.has(c.field);
        return (
        <span className={c.out ? "fchip out" : "fchip"} key={c.key}>
          {editable ? (
            <button className="fchip-label" title={t("filterChips.editTitle")} onClick={() => onEdit(c.field)}>
              {c.text}
            </button>
          ) : (
            <span className="fchip-label">{c.text}</span>
          )}
          {offer && (
            <button
              className="fchip-add"
              title={t("filterChips.showColumnTitle", { label: offer })}
              aria-label={t("filterChips.showColumnTitle", { label: offer })}
              onClick={() => onAddColumn?.(c.field)}
            >
              <PlusIcon />
            </button>
          )}
          <button
            className="fchip-x"
            aria-label={t("filterChips.removeAria", { text: c.text })}
            onClick={() =>
              onChange(
                c.without === undefined
                  ? filters.filter((_, i) => !c.indexes.includes(i))
                  : filters.flatMap((f, i) => (i === c.indexes[0] ? (c.without ? [c.without] : []) : [f])),
              )
            }
          >
            <CloseIcon />
          </button>
        </span>
        );
      })}
      {onAddColumns && offered.length >= 2 && (
        <button
          className="btn quiet add-cols-btn"
          title={t("filterChips.showAllColumnsTitle", { count: offered.length })}
          onClick={() => onAddColumns(offered)}
        >
          <PlusIcon />
          {t("filterChips.columnsCount", { count: offered.length })}
        </button>
      )}
      {/* with one chip, its own × does the same */}
      {chips.length > 1 && (
        <button className="btn quiet clear-btn" onClick={() => onChange([])}>
          <ClearIcon />
          {t("filterChips.clearAll")}
        </button>
      )}
    </div>
  );
}
