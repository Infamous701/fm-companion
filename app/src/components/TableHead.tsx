import type { ReactNode } from "react";
import type { Sort } from "../bindings";
import { useTranslation } from "../i18n";
import { PINNED, widthOf } from "../lib/columns";
import { sortLevel } from "../lib/sorting";
import type { ColumnDrag } from "../lib/useColumnDrag";
import { useApp } from "../lib/context";
import { CompareIcon, SortDownIcon, SortUpIcon, StarIcon } from "./Icons";

/** What a list table's heading needs to know about a column. */
export interface HeadColumn {
  key: string;
  label: string;
  /** A shorter heading for the table (the full label is the tooltip). */
  short?: string;
  /** Optional description prepended to the column header tooltip. */
  hint?: string;
  numeric?: boolean;
}

/** Where a right-click (or the menu key) on a heading (or the empty space after the last column) asked for the column menu. */
export type HeaderMenuAt = { key: string; x: number; y: number; filler?: boolean };

/**
 * The column widths and the heading row of a list table (players, staff): click to sort (Shift for another
 * level), drag to move, drag or double-click the right edge to resize or fit, right-click for the column menu.
 */
export function TableHead({
  columns,
  widths,
  sorts,
  drag,
  headingOf,
  onSort,
  onSetWidth,
  onMenu,
  pinnedLead,
  nameLead = true,
}: {
  columns: HeadColumn[];
  widths: Record<string, number>;
  sorts: Sort[];
  drag: ColumnDrag;
  /** The heading text when it is not the label (the wage column names its period). */
  headingOf: (c: HeadColumn) => string;
  onSort: (key: string, additive: boolean) => void;
  onSetWidth: (key: string, width: number) => void;
  onMenu: (at: HeaderMenuAt) => void;
  /** Goes before the heading of the pinned (name) column: the Shortlists screen puts its tick-all box there. */
  pinnedLead?: ReactNode;
  /** Room for the star (and photo) before the name heading, so it lines up with people's names; off for clubs. */
  nameLead?: boolean;
}) {
  const { t } = useTranslation("fm");
  const localizedHeading = (c: HeadColumn) => {
    const raw = headingOf(c);
    if (c.key === "wage") {
      // preserve period suffix like "Wage /wk" while translating "Wage"
      const translatedWage = t("fields.wage", { defaultValue: "Wage" });
      return raw.startsWith("Wage") ? translatedWage + raw.slice(4) : raw;
    }
    return t(`fields.${c.key}`, { defaultValue: raw });
  };
  return (
    <>
      <colgroup>
        {columns.map((c) => (
          <col key={c.key} style={{ width: widthOf(widths, c.key) }} />
        ))}
        <col />
      </colgroup>
      <thead>
        <tr>
          {columns.map((c) => {
            const pinned = c.key === PINNED;
            // this column's place in the sort, if it is one of them (1 to 3)
            const level = sortLevel(sorts, c.key);
            const mine = level > 0 ? sorts[level - 1] : null;
            return (
              <th
                key={c.key}
                className={`${c.numeric ? "num" : ""}${pinned ? " pin" : ""}${drag.dragKey === c.key ? " dragging" : ""}`.trim() || undefined}
                aria-sort={level === 1 && mine ? (mine.desc ? "descending" : "ascending") : "none"}
                data-col={c.key}
                onPointerDown={(e) => drag.startMove(e, c.key)}
                onContextMenu={(e) => {
                  e.preventDefault();
                  // from the keyboard (the menu key) there is no pointer: open it under the heading
                  const r = e.currentTarget.getBoundingClientRect();
                  const fromKeyboard = e.clientX === 0 && e.clientY === 0;
                  onMenu({ key: c.key, x: fromKeyboard ? r.left : e.clientX, y: fromKeyboard ? r.bottom : e.clientY });
                }}
                onClick={(e) => {
                  if (!drag.justMoved.current) onSort(c.key, e.shiftKey);
                }}
                title={`${c.hint ? `${c.hint} — ` : ""}${c.short ? `${c.label}: click` : "Click"} to sort, Shift+click to add as another sort${pinned ? "" : ", drag to move"}, right-click for column options`}
              >
                {pinned && pinnedLead}
                {pinned && nameLead && <NameLead />}
                {/* the whole header sorts; the button is there for the keyboard (its click reaches the header) */}
                <button type="button" className="th-button" aria-label={c.short ? c.label : undefined}>
                  <span className="th-text">{c.short ?? localizedHeading(c)}</span>
                  <span className="sort-mark" aria-hidden="true">
                    {mine ? mine.desc ? <SortDownIcon /> : <SortUpIcon /> : null}
                    {mine && sorts.length > 1 && <span className="sort-level">{level}</span>}
                  </span>
                </button>
                <span
                  className="col-resize"
                  role="separator"
                  aria-orientation="vertical"
                  aria-valuemin={50}
                  aria-valuemax={600}
                  aria-valuenow={Math.round(widthOf(widths, c.key))}
                  aria-label={`Resize ${localizedHeading(c)}`}
                  title="Drag to resize, double-click to fit"
                  tabIndex={0}
                  onPointerDown={(e) => drag.startResize(e, c.key)}
                  onDoubleClick={() => drag.fitColumn(c.key)}
                  onClick={(e) => e.stopPropagation()}
                  onKeyDown={(e) => {
                    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
                    e.preventDefault();
                    const step = (e.shiftKey ? 40 : 10) * (e.key === "ArrowRight" ? 1 : -1);
                    onSetWidth(c.key, widthOf(widths, c.key) + step);
                  }}
                />
              </th>
            );
          })}
          <th
            className="filler"
            aria-hidden="true"
            title="Right-click for column options"
            onContextMenu={(e) => {
              const last = columns[columns.length - 1];
              if (!last) return;
              e.preventDefault();
              onMenu({ key: last.key, x: e.clientX, y: e.clientY, filler: true });
            }}
          />
        </tr>
      </thead>
    </>
  );
}

/**
 * Empty room the size of what comes before a name in the rows (the star, and the photo when "Photos in lists" is on),
 * so the heading's text starts where the names do. Invisible, and the same classes as the real ones, so the sizes agree.
 * A club's squad tables also have the compare button and the nation's flag (when "Badges in lists" is on) before a name.
 */
export function NameLead({ compare = false, flag = false }: { compare?: boolean; flag?: boolean } = {}) {
  const { listPhotos, listBadges } = useApp();
  return (
    <>
      <span className="star head-spacer" aria-hidden="true">
        <StarIcon />
      </span>
      {compare && (
        <span className="star cmp-add head-spacer" aria-hidden="true">
          <CompareIcon />
        </span>
      )}
      {listPhotos && <span className="row-photo head-spacer" aria-hidden="true" />}
      {flag && listBadges && <span className="pic pic-nation pic-cell head-spacer" aria-hidden="true" />}
    </>
  );
}

/** The glowing line that shows where a dragged column would land. */
export function DropLine({ drag }: { drag: ColumnDrag }) {
  if (drag.dragKey === null || !drag.drop) return null;
  return <div className="drop-line" style={{ left: drag.drop.x, top: drag.drop.top, height: drag.drop.height }} aria-hidden="true" />;
}
