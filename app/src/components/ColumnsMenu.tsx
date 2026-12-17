import { useMemo, useRef, useState } from "react";
import { useTranslation } from "../i18n";
import { aimAt, changesOrder, dropBefore, PINNED, type Hit, type Spot } from "../lib/columns";
import { sectionTitle } from "../lib/panel";
import { searchFields, shownIn, type MenuField, type MenuGroup } from "../lib/columnMenu";
import { setState, type ColumnSet } from "../lib/columnSets";
import { startPointerDrag } from "../lib/pointerDrag";
import { ColumnsIcon, GripIcon, PinItemIcon } from "./Icons";
import { Popover } from "./Popover";

/** A shown column as the menu lists it. */
export type MenuLabel = { label: string; short?: string };

/**
 * The Columns button of a list table and its menu: search every field, one-click sets of columns, the shown
 * columns in order (drag a row, or focus its grip and use the arrow keys, to move it), every field in groups to
 * add or remove, and a reset. Name is always first and cannot be moved or hidden.
 */
export function ColumnsMenu({
  shown,
  order,
  labelOf,
  fields,
  groups,
  names,
  sets,
  onToggle,
  onClickSet,
  onMove,
  onReset,
  setsTitle,
}: {
  shown: string[];
  /** Every column in table order (shown or not). */
  order: string[];
  labelOf: (key: string) => MenuLabel | undefined;
  fields: MenuField[];
  groups: MenuGroup[];
  /** Field names, so a search also finds a column by the field's own name. */
  names: ReadonlyMap<string, string>;
  sets: ColumnSet[];
  onToggle: (key: string) => void;
  onClickSet: (set: ColumnSet) => void;
  /** Put `key` before `beforeKey` (at the end when null). */
  onMove: (key: string, beforeKey: string | null) => void;
  onReset: () => void;
  /** The heading over the sets (the clubs table's are not attributes). */
  setsTitle?: string;
}) {
  const { t } = useTranslation("screens");
  const resolvedSetsTitle = setsTitle ?? t("columnsMenu.setsDefaultTitle");
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  // the row being dragged and where it would land
  const [rowDrag, setRowDrag] = useState<string | null>(null);
  const [rowDrop, setRowDrop] = useState<{ key: string; side: "before" | "after" } | null>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const found = useMemo(() => searchFields(fields, query, names), [fields, query, names]);

  /** The shown columns, in order, as the menu lists them (the pinned one cannot move or hide). */
  const shownRows = useMemo(() => order.filter((k) => k !== PINNED && shown.includes(k) && labelOf(k)), [order, shown, labelOf]);

  const close = () => {
    setOpen(false);
    setQuery("");
  };

  /** Keyboard move: past the neighbour that is shown (a hidden column between would make the press do nothing). */
  const shiftShown = (key: string, delta: -1 | 1) => {
    const i = shownRows.indexOf(key);
    if (delta === -1) {
      if (i > 0) onMove(key, shownRows[i - 1]);
    } else if (i >= 0 && i < shownRows.length - 1) {
      onMove(key, shownRows[i + 2] ?? null);
    }
  };

  /**
   * Moving a column in the menu: press a row and drag up or down (a click on the name still ticks the box). The
   * row follows the pointer, and a bar shows where it will land.
   */
  const startRowMove = (e: React.PointerEvent<HTMLElement>, key: string) => {
    const row = e.currentTarget;
    let spots: Spot[] = [];
    let target: Hit | null = null;
    startPointerDrag(e, "y", {
      onStart: () => {
        spots = Array.from(listRef.current?.querySelectorAll<HTMLElement>("[data-colrow]") ?? []).map((r) => {
          const box = r.getBoundingClientRect();
          return { key: r.dataset.colrow as string, start: box.top, end: box.bottom };
        });
        setRowDrag(key);
      },
      onMove: (y, dy) => {
        row.style.transform = `translateY(${dy}px)`;
        const hit = aimAt(spots, y);
        target = hit && changesOrder(order, key, hit) ? hit : null;
        const next = target && { key: target.key, side: target.side };
        setRowDrop((d) => (next && d?.key === next.key && d.side === next.side ? d : next));
      },
      onEnd: (dropped) => {
        row.style.transform = "";
        if (dropped && target) onMove(key, dropBefore(order, target.key, target.side));
        setRowDrag(null);
        setRowDrop(null);
      },
    });
  };

  return (
    <span className="anchor">
      <button className="btn quiet" onClick={() => (open ? close() : setOpen(true))} aria-expanded={open}>
        <ColumnsIcon /> {t("columnsMenu.title")}
      </button>
      {open && (
        <Popover align="right" label={t("columnsMenu.title")} onClose={close}>
          <h3>
            {t("columnsMenu.title")} <span className="col-count">{t("columnsMenu.shownCount", { count: shownRows.length + 1 })}</span>
          </h3>
          <input
            className="col-search"
            type="search"
            placeholder={t("columnsMenu.searchPlaceholder")}
            aria-label={t("columnsMenu.searchAria")}
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <div className="col-body">
            {query.trim() ? (
              <div className="col-list">
                {found.map((f) => (
                  <label key={f.key}>
                    <input type="checkbox" checked={shown.includes(f.key)} onChange={() => onToggle(f.key)} />
                    {f.label}
                    {f.short && <span className="col-short">{f.short}</span>}
                    <span className="col-group">{f.group}</span>
                  </label>
                ))}
                {found.length === 0 && <p className="col-none">{t("columnsMenu.noMatch", { query: query.trim() })}</p>}
              </div>
            ) : (
              <>
                {sets.length > 0 && (
                  <>
                    <h4 className="col-section">{resolvedSetsTitle}</h4>
                    <div className="col-sets">
                      {sets.map((s) => {
                        const state = setState(shown, s);
                        const n = s.keys.filter((k) => shown.includes(k)).length;
                        return (
                          <button
                            key={s.id}
                            className={`chip-btn${state === "all" ? " on" : ""}`}
                            aria-pressed={state === "all"}
                            title={
                              state === "all"
                                ? t("columnsMenu.removeSetTitle", { count: s.keys.length, label: sectionTitle(s.label) })
                                : t("columnsMenu.showSetTitle", { count: s.keys.length, label: sectionTitle(s.label) })
                            }
                            onClick={() => onClickSet(s)}
                          >
                            {sectionTitle(s.label)}
                            <span className="col-group">
                              {n}/{s.keys.length}
                            </span>
                          </button>
                        );
                      })}
                    </div>
                  </>
                )}
                <h4 className="col-section">{t("columnsMenu.shownSection")}</h4>
                <div className="col-list" ref={listRef}>
                  {/* Name is always the first column of the table: shown here the same way, but it cannot be moved or hidden */}
                  <div className="col-row pinned" title={t("columnsMenu.pinnedTitle")}>
                    <span className="col-grip" aria-hidden="true">
                      <PinItemIcon />
                    </span>
                    <label>
                      <input type="checkbox" checked disabled />
                      {labelOf(PINNED)?.label ?? t("columnsMenu.nameFallback")}
                    </label>
                  </div>
                  {shownRows.map((k) => {
                    const c = labelOf(k);
                    if (!c) return null;
                    const mark = rowDrop?.key === k && rowDrag !== null ? (rowDrop.side === "before" ? " drop-before" : " drop-after") : "";
                    return (
                      <div className={`col-row${rowDrag === k ? " dragging" : ""}${mark}`} key={k} data-colrow={k} onPointerDown={(e) => startRowMove(e, k)}>
                        {/* drag the row to move it; with the keyboard, focus the grip and use the up and down arrows */}
                        <button
                          className="col-grip"
                          aria-label={t("columnsMenu.moveAria", { label: c.label })}
                          title={t("columnsMenu.dragTitle")}
                          onKeyDown={(e) => {
                            if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
                            e.preventDefault();
                            shiftShown(k, e.key === "ArrowUp" ? -1 : 1);
                          }}
                        >
                          <GripIcon />
                        </button>
                        <label>
                          <input type="checkbox" checked onChange={() => onToggle(k)} />
                          {c.label}
                          {c.short && <span className="col-short">{c.short}</span>}
                        </label>
                      </div>
                    );
                  })}
                </div>
                <h4 className="col-section">{t("columnsMenu.addOrRemove")}</h4>
                {groups.map((g) => (
                  <details className="col-group-box" key={g.group}>
                    <summary>
                      {sectionTitle(g.group)}
                      <span className="col-group">
                        {t("columnsMenu.groupShown", { shown: shownIn(g, shown), total: g.fields.length })}
                      </span>
                    </summary>
                    <div className="col-list">
                      {g.fields.map((f) => (
                        <label key={f.key}>
                          <input type="checkbox" checked={shown.includes(f.key)} onChange={() => onToggle(f.key)} />
                          {f.label}
                          {f.short && <span className="col-short">{f.short}</span>}
                        </label>
                      ))}
                    </div>
                  </details>
                ))}
              </>
            )}
          </div>
          <button className="btn quiet col-reset" onClick={onReset} title={t("headerMenu.resetTitle")}>
            {t("columnsMenu.resetDefault")}
          </button>
        </Popover>
      )}
    </span>
  );
}
