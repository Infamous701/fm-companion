import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import type { FieldDef, Filter, Page, PlayerProfile, PlayerRow, Sort } from "../bindings";
import { ColumnsIcon, DensityIcon, GripIcon, SlidersIcon, SortDownIcon, SortUpIcon } from "../components/Icons";
import { Drawer } from "../components/Drawer";
import { FilterChips } from "../components/FilterChips";
import { FilterPanel } from "../components/FilterPanel";
import { PanelResizer } from "../components/PanelResizer";
import { PlayerProfileView } from "../components/PlayerProfileView";
import { Pager } from "../components/Pager";
import { Popover } from "../components/Popover";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { isFilterList } from "../lib/filters";
import { mergeFilters } from "../lib/command";
import type { PlayersRequest } from "../lib/search";
import { formatDate, formatNumber } from "../lib/format";
import { withGender } from "../lib/gender";
import { WAGE_PERIODS, formatMoney, formatPounds, formatWage } from "../lib/money";
import { dropBefore, PINNED, totalWidth, widthOf } from "../lib/columns";
import { isWidthOrNull, OVERLAY_BELOW, panelWidth } from "../lib/panelWidth";
import { clampPage, PAGE_SIZE, pageCount, pageForKey, stepProfile } from "../lib/paging";
import { loadJson, saveJson } from "../lib/persist";
import { abilityBand, positionGroup } from "../lib/ratings";
import { useColumnLayout } from "../lib/useColumnLayout";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

function Rating({ n }: { n: number }) {
  return (
    <span className={`rating ${abilityBand(n)}`}>
      <b>{n}</b>
      <i style={{ width: `${Math.min(100, (n / 200) * 100)}%` }} />
    </span>
  );
}

interface Column {
  key: string;
  label: string;
  numeric?: boolean;
  /** Clicking the cell adds a filter on this value. */
  pick?: (p: PlayerRow) => Filter | null;
  cell: (p: PlayerRow, fmt: (pounds: number) => string, fmtWage: (weeklyPounds: number) => string) => React.ReactNode;
}

const text = (v: string | null | undefined) => v ?? "";

const COLUMNS: Column[] = [
  {
    key: "name",
    label: "Name",
    cell: (p) => (
      <>
        <span className="cell-name">{p.name}</span>
        {p.is_female && <span className="sub"> · W</span>}
      </>
    ),
  },
  { key: "age", label: "Age", numeric: true, cell: (p) => (p.age == null ? "" : p.age) },
  {
    key: "nation",
    label: "Nation",
    pick: (p) => (p.nation ? { field: "nation", op: "eq", value: p.nation } : null),
    cell: (p) => text(p.nation_code ?? p.nation),
  },
  {
    key: "club",
    label: "Club",
    pick: (p) => (p.club ? { field: "club", op: "eq", value: p.club } : null),
    cell: (p) => text(p.club),
  },
  {
    key: "division",
    label: "Division",
    pick: (p) => (p.division ? { field: "division", op: "eq", value: p.division } : null),
    cell: (p) => <span className="sub">{text(p.division)}</span>,
  },
  {
    key: "best_position",
    label: "Pos",
    pick: (p) => (p.best_position ? { field: "best_position", op: "eq", value: p.best_position } : null),
    cell: (p) => (p.best_position ? <span className={`pos ${positionGroup(p.best_position)}`}>{p.best_position}</span> : ""),
  },
  { key: "ca", label: "CA", numeric: true, cell: (p) => <Rating n={p.ca} /> },
  { key: "pa", label: "PA", numeric: true, cell: (p) => <Rating n={p.pa} /> },
  {
    key: "value",
    label: "Value",
    numeric: true,
    cell: (p, fmt) => (p.not_for_sale ? <span className="nfs">Not for sale</span> : p.value == null ? "" : fmt(p.value)),
  },
  { key: "wage", label: "Wage", numeric: true, cell: (p, _fmt, fmtWage) => (p.wage == null ? "" : fmtWage(p.wage)) },
  { key: "expires", label: "Expires", cell: (p) => (p.expires ? formatDate(p.expires) : "") },
];

/** Columns where the biggest first is the useful first click. */
const DESC_FIRST = new Set(["ca", "pa", "value", "wage"]);

const ALL_KEYS = COLUMNS.map((c) => c.key);
const isKeys = (v: unknown): v is string[] => Array.isArray(v) && v.every((k) => typeof k === "string");
const isSort = (v: unknown): v is Sort =>
  typeof v === "object" && v !== null && typeof (v as Sort).field === "string" && typeof (v as Sort).desc === "boolean";
const isDensity = (v: unknown): v is "comfortable" | "compact" => v === "comfortable" || v === "compact";

/** `pageNo` is the page these rows belong to (the screen may already have moved on to another). */
type Load = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; page: Page<PlayerRow>; pageNo: number };

/** Players of the save: quick filters, filter chips, a sortable table, and a profile in a side panel. */
export function Players({ request }: { request: PlayersRequest | null }) {
  const { money, gender, dataVersion } = useApp();
  const [defs, setDefs] = useState<FieldDef[] | null>(null);
  const [today, setToday] = useState<string>("");
  const [filters, setFiltersState] = useState<Filter[]>(() => loadJson("players.filters", [], isFilterList));
  const [sort, setSortState] = useState<Sort>(() => loadJson("players.sort", { field: "ca", desc: true }, isSort));
  const [shown, setShown] = useState<string[]>(() => loadJson("players.columns", ALL_KEYS, isKeys));
  const [density, setDensity] = useState<"comfortable" | "compact">(() => loadJson("players.density", "comfortable", isDensity));
  const [pageNo, setPageNo] = useState(0);
  // after the profile arrow crosses to another page: which row of that page to open once it has loaded
  const [pendingOpen, setPendingOpen] = useState<"first" | "last" | null>(null);
  const [load, setLoad] = useState<Load>({ state: "loading" });
  const [fetching, setFetching] = useState(false);
  const [openUid, setOpenUid] = useState<number | null>(null);
  const [columnsOpen, setColumnsOpen] = useState(false);
  const [panelShown, setPanelShown] = useState(() => loadJson("players.panel", window.innerWidth >= 1100, (v): v is boolean => typeof v === "boolean"));
  // the field a chip click asked the panel to show (a fresh object each time, so the same field again refocuses)
  const [focus, setFocus] = useState<{ field: string } | null>(null);

  const fmt = useCallback((pounds: number) => formatMoney(pounds, money), [money]);
  const fmtWage = useCallback((weekly: number) => formatWage(weekly, money), [money]);
  /** Column heading: the wage column says which period it shows. */
  const headingOf = (c: Column) => (c.key === "wage" ? `Wage ${WAGE_PERIODS[money.period].suffix}` : c.label);
  // column order and widths (saved), the header being dragged and where it would land, the one being resized
  const layout = useColumnLayout(ALL_KEYS);
  const [dragKey, setDragKey] = useState<string | null>(null);
  const [drop, setDrop] = useState<{ key: string; side: "before" | "after" } | null>(null);
  const [resizing, setResizing] = useState<string | null>(null);
  // the Columns menu: the row being dragged and where it would land
  const [rowDrag, setRowDrag] = useState<string | null>(null);
  const [rowDrop, setRowDrop] = useState<{ key: string; side: "before" | "after" } | null>(null);
  const colListRef = useRef<HTMLDivElement>(null);
  const tableRef = useRef<HTMLTableElement>(null);
  // the click that ends a column move must not also sort
  const justMoved = useRef(false);
  const byKey = useMemo(() => new Map(COLUMNS.map((c) => [c.key, c])), []);
  const columns = useMemo(
    () => layout.order.filter((k) => k === PINNED || shown.includes(k)).flatMap((k) => byKey.get(k) ?? []),
    [layout.order, shown, byKey],
  );
  /** The bar on the side of a column where the dragged one will land (the header and every cell below it). */
  const dropMark = (k: string) => (drop?.key === k && dragKey !== null ? (drop.side === "before" ? " drop-before" : " drop-after") : "");
  const tableMin = totalWidth(columns.map((c) => c.key), layout.widths);

  const endDrag = () => {
    setDragKey(null);
    setDrop(null);
  };

  /**
   * Moving a column: press a header and drag sideways (after a few pixels, so a plain click still sorts).
   * A bar shows which side of the header under the pointer the column will land on. This uses pointer events
   * rather than the browser's drag and drop, which the app's window does not pass through.
   */
  const startMove = (e: React.PointerEvent<HTMLElement>, key: string) => {
    if (e.button !== 0 || key === PINNED || resizing !== null) return;
    const header = e.currentTarget;
    const pointerId = e.pointerId;
    const startX = e.clientX;
    let active = false;
    let target: { key: string; side: "before" | "after" } | null = null;

    // where each header sat when the drag began (the dragged one then moves with the pointer, so it is not measured live)
    let spots: { key: string; left: number; right: number }[] = [];
    const aim = (x: number) => {
      if (spots.length === 0) return null;
      const s = spots.find((p) => x >= p.left && x < p.right) ?? (x < spots[0].left ? spots[0] : spots[spots.length - 1]);
      // nothing goes in front of the pinned column
      const side = s.key === PINNED || x >= (s.left + s.right) / 2 ? "after" : "before";
      return { key: s.key, side } as const;
    };
    const move = (ev: PointerEvent) => {
      if (!active) {
        if (Math.abs(ev.clientX - startX) < 5) return;
        active = true;
        spots = Array.from(tableRef.current?.querySelectorAll<HTMLElement>("thead th[data-col]") ?? []).map((h) => {
          const r = h.getBoundingClientRect();
          return { key: h.dataset.col as string, left: r.left, right: r.right };
        });
        setDragKey(key);
        header.setPointerCapture(pointerId);
      }
      // the header itself follows the pointer sideways
      header.style.transform = `translateX(${ev.clientX - startX}px)`;
      const next = aim(ev.clientX);
      target = next;
      setDrop((d) => (next && d?.key === next.key && d.side === next.side ? d : next));
    };
    const finish = (ev: PointerEvent) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", finish);
      window.removeEventListener("pointercancel", finish);
      if (active) {
        header.style.transform = "";
        if (header.hasPointerCapture(pointerId)) header.releasePointerCapture(pointerId);
        if (ev.type === "pointerup" && target) layout.move(key, dropBefore(layout.order, target.key, target.side));
        endDrag();
        justMoved.current = true;
        window.setTimeout(() => {
          justMoved.current = false;
        }, 0);
      }
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", finish);
    window.addEventListener("pointercancel", finish);
  };

  /**
   * Moving a column in the Columns menu: press a row and drag up or down (after a few pixels, so a click on
   * the name still ticks the box). A bar shows where it will land.
   */
  const startRowMove = (e: React.PointerEvent<HTMLElement>, key: string) => {
    if (e.button !== 0) return;
    const row = e.currentTarget;
    const pointerId = e.pointerId;
    const startY = e.clientY;
    let active = false;
    let target: { key: string; side: "before" | "after" } | null = null;

    // where each row sat when the drag began (the dragged one then moves with the pointer)
    let spots: { key: string; top: number; bottom: number }[] = [];
    const aim = (y: number) => {
      if (spots.length === 0) return null;
      const s = spots.find((p) => y >= p.top && y < p.bottom) ?? (y < spots[0].top ? spots[0] : spots[spots.length - 1]);
      return { key: s.key, side: y >= (s.top + s.bottom) / 2 ? "after" : "before" } as const;
    };
    const move = (ev: PointerEvent) => {
      if (!active) {
        if (Math.abs(ev.clientY - startY) < 5) return;
        active = true;
        spots = Array.from(colListRef.current?.querySelectorAll<HTMLElement>("[data-colrow]") ?? []).map((r) => {
          const box = r.getBoundingClientRect();
          return { key: r.dataset.colrow as string, top: box.top, bottom: box.bottom };
        });
        setRowDrag(key);
        row.setPointerCapture(pointerId);
      }
      // the row itself follows the pointer up and down
      row.style.transform = `translateY(${ev.clientY - startY}px)`;
      const next = aim(ev.clientY);
      target = next;
      setRowDrop((d) => (next && d?.key === next.key && d.side === next.side ? d : next));
    };
    const finish = (ev: PointerEvent) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", finish);
      window.removeEventListener("pointercancel", finish);
      if (active) {
        row.style.transform = "";
        if (row.hasPointerCapture(pointerId)) row.releasePointerCapture(pointerId);
        if (ev.type === "pointerup" && target) layout.move(key, dropBefore(layout.order, target.key, target.side));
        setRowDrag(null);
        setRowDrop(null);
      }
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", finish);
    window.addEventListener("pointercancel", finish);
  };

  /** Dragging a column's right edge: its width follows the pointer. */
  const startResize = (e: React.PointerEvent<HTMLElement>, key: string) => {
    e.preventDefault();
    e.stopPropagation();
    const handle = e.currentTarget;
    const startX = e.clientX;
    const startW = handle.closest("th")?.getBoundingClientRect().width ?? widthOf(layout.widths, key);
    handle.setPointerCapture(e.pointerId);
    setResizing(key);
    const move = (ev: PointerEvent) => layout.setWidth(key, startW + (ev.clientX - startX));
    const up = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", up);
      handle.removeEventListener("pointercancel", up);
      setResizing(null);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", up);
    handle.addEventListener("pointercancel", up);
  };

  /**
   * Double click on the edge: as wide as the widest value in the column. Each cell's content is measured with a
   * range, which reports the real width of the text even where the cell clips it (a cell's own scroll width
   * leaves out content that an inner box clips, which made columns shrink), plus the cell's side padding.
   */
  const fitColumn = (key: string) => {
    const table = tableRef.current;
    const at = columns.findIndex((c) => c.key === key);
    if (!table || at < 0) return;
    const range = document.createRange();
    let widest = 0;
    table.querySelectorAll<HTMLElement>(`tr > :nth-child(${at + 1})`).forEach((cell) => {
      // in the header, measure the label and sort mark, not the resize handle that sits over the edge
      const content = cell.matches("th") ? cell.querySelector<HTMLElement>(".th-button") ?? cell : cell;
      range.selectNodeContents(content);
      const style = getComputedStyle(cell);
      const padding = parseFloat(style.paddingLeft) + parseFloat(style.paddingRight);
      widest = Math.max(widest, range.getBoundingClientRect().width + padding);
    });
    if (widest > 0) layout.setWidth(key, Math.ceil(widest) + 2);
  };

  /** Changes the filters from the latest list (the sheet applies several boxes in quick succession). */
  const updateFilters = useCallback((fn: (f: Filter[]) => Filter[]) => {
    setFiltersState((prev) => fn(prev));
    setPageNo(0);
    setPendingOpen(null);
  }, []);
  const setFilters = (f: Filter[]) => updateFilters(() => f);
  // the search box in the top bar: open a player, or add the filters it read
  useEffect(() => {
    if (!request) return;
    if (request.kind === "open") setOpenUid(request.uid);
    else updateFilters((list) => mergeFilters(list, request.filters));
  }, [request, updateFilters]);
  useEffect(() => saveJson("players.filters", filters), [filters]);
  // the panel's width: what the user dragged it to, else a width that suits this window
  const [remembered, setRemembered] = useState<number | null>(() => loadJson("panel.width", null, isWidthOrNull));
  const [viewport, setViewport] = useState(window.innerWidth);
  useEffect(() => {
    const onResize = () => setViewport(window.innerWidth);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);
  const widthPx = panelWidth(remembered, viewport);
  const sideBySide = viewport >= OVERLAY_BELOW;
  const showPanel = (shown: boolean) => {
    setPanelShown(shown);
    saveJson("players.panel", shown);
  };
  const setSort = (s: Sort) => {
    setSortState(s);
    saveJson("players.sort", s);
    setPageNo(0);
    setPendingOpen(null);
  };

  useEffect(() => {
    api.fieldCatalogue("player").then(setDefs).catch((e) => setLoad({ state: "error", message: message(e) }));
    // the in-game date, for "contract ends within a year"
    api.summary().then((s) => setToday(s.summary.reference_date)).catch(() => {});
  }, [dataVersion]);

  // a stored filter on a field that no longer exists would only make the list fail
  const known = useMemo(() => new Set((defs ?? []).map((d) => d.key)), [defs]);
  const usable = useMemo(() => (defs ? filters.filter((f) => known.has(f.field) && f.field !== "female") : []), [defs, filters, known]);

  useEffect(() => {
    if (!defs) return;
    let cancelled = false;
    setLoad((l) => (l.state === "ready" ? l : { state: "loading" }));
    setFetching(true);
    api
      .listPlayers({ filters: withGender(usable, gender), sort, offset: pageNo * PAGE_SIZE, limit: PAGE_SIZE })
      .then((page) => !cancelled && setLoad({ state: "ready", page, pageNo }))
      .catch((e) => !cancelled && setLoad({ state: "error", message: message(e) }))
      .finally(() => !cancelled && setFetching(false));
    return () => {
      cancelled = true;
    };
  }, [defs, usable, gender, sort, pageNo, dataVersion]);

  const page = load.state === "ready" ? load.page : null;
  const rows = page?.rows ?? [];
  const total = page?.total ?? 0;
  const pages = pageCount(total, PAGE_SIZE);
  // rows that really belong to the page shown (while another loads, the old rows stay on screen)
  const settled = load.state === "ready" && load.pageNo === pageNo && !fetching;

  // fewer rows than before (a rescan, a changed filter): stay inside the list
  useEffect(() => {
    if (settled && pageNo > pages - 1) setPageNo(clampPage(pageNo, pages));
  }, [settled, pageNo, pages]);

  const goToPage = (n: number) => setPageNo(clampPage(n, pages));

  const sortBy = (key: string) =>
    setSort(sort.field === key ? { field: key, desc: !sort.desc } : { field: key, desc: DESC_FIRST.has(key) });

  const addFilter = (f: Filter) => {
    // one condition per field and operator: picking another club replaces the club filter
    updateFilters((list) => [...list.filter((x) => !(x.field === f.field && x.op === f.op)), f]);
  };

  const toggleColumn = (key: string) => {
    const next = shown.includes(key) ? shown.filter((k) => k !== key) : [...shown, key];
    setShown(next);
    saveJson("players.columns", next);
  };

  const openIndex = rows.findIndex((r) => r.uid === openUid);
  /** The profile arrows: the next row, or the first / last row of the next / previous page. */
  const stepFor = (delta: -1 | 1) => (settled && pendingOpen === null ? stepProfile(delta, openIndex, rows.length, pageNo, pages) : null);
  const flip = (delta: -1 | 1) => {
    const s = stepFor(delta);
    if (!s) return;
    if (s.kind === "row") setOpenUid(rows[s.index].uid);
    else {
      setPendingOpen(s.open);
      setPageNo(s.page);
    }
  };

  // the page we crossed to has loaded: open its first or last player
  useEffect(() => {
    if (pendingOpen === null || !settled) return;
    const row = pendingOpen === "first" ? rows[0] : rows[rows.length - 1];
    if (row) setOpenUid(row.uid);
    setPendingOpen(null);
  }, [pendingOpen, settled, rows]);

  // [ and ] turn the page, Ctrl+Home / Ctrl+End go to the first / last (not while typing, not behind the profile)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable)) return;
      if (openUid !== null) return;
      const to = pageForKey(e, pageNo, pages);
      if (to === null) return;
      e.preventDefault();
      setPageNo(to);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pageNo, pages, openUid]);

  return (
    <>
      <div className={panelShown ? "list-layout" : "list-layout no-panel"} style={{ "--panel-w": `${widthPx}px` } as CSSProperties}>
        {!panelShown && (
          <button className="panel-rail" onClick={() => showPanel(true)} aria-label="Show the filters" title="Show the filters">
            <SlidersIcon />
            <span className="rail-text">Filters</span>
            {usable.length > 0 && (
              <span className="fp-badge" aria-label={`${usable.length} active`}>
                {usable.length}
              </span>
            )}
          </button>
        )}
        {defs && panelShown && (
          <FilterPanel
            subject="player"
            defs={defs}
            filters={usable}
            update={updateFilters}
            today={today}
            focus={focus}
            onHide={() => showPanel(false)}
          />
        )}
        {defs && panelShown && sideBySide && (
          <PanelResizer
            width={widthPx}
            onChange={(w) => setRemembered(panelWidth(w, viewport))}
            onCommit={(w) => {
              const next = panelWidth(w, viewport);
              setRemembered(next);
              saveJson("panel.width", next);
            }}
            onReset={() => {
              setRemembered(null);
              saveJson("panel.width", null);
            }}
          />
        )}

        <div className="list-main">
          {defs && (
            <>
              <FilterChips
                defs={defs}
                filters={usable}
                onChange={setFilters}
                onEdit={(field) => {
                  showPanel(true);
                  setFocus({ field });
                }}
              />
            </>
          )}

          {load.state === "error" && (
            <section className="card problem" role="alert">
              <h2>The list could not be read</h2>
              <p>{load.message}</p>
            </section>
          )}

      <div className="list-meta">
        <span className="count" aria-live="polite">
          {fetching || !page ? "Searching…" : formatNumber(total)}
        </span>
        <span className="muted">{!fetching && page ? `player${total === 1 ? "" : "s"}${usable.length > 0 ? " match" : ""}` : ""}</span>
        <span style={{ flex: 1 }} />
        <button
          className="btn quiet"
          onClick={() => {
            const next = density === "comfortable" ? "compact" : "comfortable";
            setDensity(next);
            saveJson("players.density", next);
          }}
          title="Row height"
        >
          <DensityIcon /> {density === "comfortable" ? "Comfortable" : "Compact"}
        </button>
        <span className="anchor">
          <button className="btn quiet" onClick={() => setColumnsOpen((o) => !o)} aria-expanded={columnsOpen}>
            <ColumnsIcon /> Columns
          </button>
          {columnsOpen && (
            <Popover align="right" label="Columns" onClose={() => setColumnsOpen(false)}>
              <h3>Columns</h3>
              <div className="col-list" ref={colListRef}>
                {layout.order
                  .filter((k) => k !== PINNED)
                  .map((k) => {
                    const c = byKey.get(k);
                    if (!c) return null;
                    const mark = rowDrop?.key === k && rowDrag !== null ? (rowDrop.side === "before" ? " drop-before" : " drop-after") : "";
                    return (
                      <div
                        className={`col-row${rowDrag === k ? " dragging" : ""}${mark}`}
                        key={k}
                        data-colrow={k}
                        onPointerDown={(e) => startRowMove(e, k)}
                      >
                        {/* drag the row to move it; with the keyboard, focus the grip and use the up and down arrows */}
                        <button
                          className="col-grip"
                          aria-label={`Move ${c.label}: use the up and down arrow keys`}
                          title="Drag the row to move it"
                          onKeyDown={(e) => {
                            if (e.key !== "ArrowUp" && e.key !== "ArrowDown") return;
                            e.preventDefault();
                            layout.shift(k, e.key === "ArrowUp" ? -1 : 1);
                          }}
                        >
                          <GripIcon />
                        </button>
                        <label>
                          <input type="checkbox" checked={shown.includes(k)} onChange={() => toggleColumn(k)} />
                          {c.label}
                        </label>
                      </div>
                    );
                  })}
              </div>
              <button className="btn quiet col-reset" onClick={layout.reset} title="Default order and widths">
                Reset layout
              </button>
            </Popover>
          )}
        </span>
      </div>

      <div className={resizing ? "table-card resizing" : dragKey ? "table-card moving" : "table-card"}>
        <div className={fetching ? "table-scroll stale" : "table-scroll"}>
          <table ref={tableRef} className={density === "compact" ? "list fixed dense" : "list fixed"} style={{ minWidth: tableMin }}>
            <colgroup>
              {columns.map((c) => (
                <col key={c.key} style={{ width: widthOf(layout.widths, c.key) }} />
              ))}
              <col />
            </colgroup>
            <thead>
              <tr>
                {columns.map((c) => {
                  const pinned = c.key === PINNED;
                  const mark = drop?.key === c.key && dragKey !== null ? (drop.side === "before" ? " drop-before" : " drop-after") : "";
                  return (
                    <th
                      key={c.key}
                      className={`${c.numeric ? "num" : ""}${pinned ? " pin" : ""}${dragKey === c.key ? " dragging" : ""}${mark}`.trim() || undefined}
                      aria-sort={sort.field === c.key ? (sort.desc ? "descending" : "ascending") : "none"}
                      data-col={c.key}
                      onPointerDown={(e) => startMove(e, c.key)}
                      onClick={() => {
                        if (!justMoved.current) sortBy(c.key);
                      }}
                      title={pinned ? "Click to sort" : "Click to sort, drag to move"}
                    >
                      {/* the whole header sorts; the button is there for the keyboard (its click reaches the header) */}
                      <button className="th-button">
                        {headingOf(c)}
                        <span className="sort-mark" aria-hidden="true">{sort.field === c.key ? sort.desc ? <SortDownIcon /> : <SortUpIcon /> : null}</span>
                      </button>
                      <span
                        className="col-resize"
                        role="separator"
                        aria-orientation="vertical"
                        aria-label={`Resize ${headingOf(c)}`}
                        title="Drag to resize, double-click to fit"
                        tabIndex={0}
                        onPointerDown={(e) => startResize(e, c.key)}
                        onDoubleClick={() => fitColumn(c.key)}
                        onClick={(e) => e.stopPropagation()}
                        onKeyDown={(e) => {
                          if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
                          e.preventDefault();
                          const step = (e.shiftKey ? 40 : 10) * (e.key === "ArrowRight" ? 1 : -1);
                          layout.setWidth(c.key, widthOf(layout.widths, c.key) + step);
                        }}
                      />
                    </th>
                  );
                })}
                <th className="filler" aria-hidden="true" />
              </tr>
            </thead>
            <tbody>
              {rows.map((p, i) => (
                <tr
                  key={p.uid}
                  className={p.uid === openUid ? "selected" : undefined}
                  style={{ animationDelay: `${Math.min(i, 14) * 18}ms` }}
                  onClick={() => setOpenUid(p.uid)}
                >
                  {columns.map((c) => {
                    const f = c.pick?.(p) ?? null;
                    return (
                      <td
                        key={c.key}
                        className={`${c.numeric ? "num" : ""}${c.key === PINNED ? " pin" : ""}${dragKey === c.key ? " dim" : ""}${dropMark(c.key)}`.trim() || undefined}
                        title={c.key === "value" || c.key === "wage" ? storedAs(p, c.key) : undefined}
                      >
                        {f ? (
                          <button
                            className="cell-link"
                            title="Filter by this"
                            onClick={(e) => {
                              e.stopPropagation();
                              addFilter(f);
                            }}
                          >
                            {c.cell(p, fmt, fmtWage)}
                          </button>
                        ) : (
                          c.cell(p, fmt, fmtWage)
                        )}
                      </td>
                    );
                  })}
                  <td className="filler" aria-hidden="true" />
                </tr>
              ))}
            </tbody>
          </table>
          {page && rows.length === 0 && <div className="empty">No players match these filters.</div>}
        </div>
        <Pager page={pageNo} pages={pages} total={total} size={PAGE_SIZE} busy={fetching} onPage={goToPage} />
      </div>

        </div>
      </div>

      {openUid !== null && (
        <Drawer
          title="Player profile"
          onClose={() => setOpenUid(null)}
          onPrev={stepFor(-1) ? () => flip(-1) : undefined}
          onNext={stepFor(1) ? () => flip(1) : undefined}
        >
          <OpenPlayer uid={openUid} />
        </Drawer>
      )}
    </>
  );
}

/** The stored amount in pounds, for the hover text of a money cell. */
function storedAs(p: PlayerRow, key: string): string {
  const v = key === "value" ? p.value : p.wage;
  return v == null ? "" : `Stored by the game as ${formatPounds(v)}`;
}

function OpenPlayer({ uid }: { uid: number }) {
  const { dataVersion } = useApp();
  const [profile, setProfile] = useState<PlayerProfile | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
    setError(null);
    api
      .playerProfile(uid)
      .then((p) => !cancelled && setProfile(p))
      .catch((e) => !cancelled && setError(message(e)));
    return () => {
      cancelled = true;
    };
  }, [uid, dataVersion]);
  return (
    <>
      {error && (
        <section className="card problem" role="alert">
          <p>{error}</p>
        </section>
      )}
      {profile === undefined && !error && <p className="muted">Loading…</p>}
      {profile === null && <p className="muted">This player is no longer in the database.</p>}
      {profile && profile.person.uid === uid && <PlayerProfileView profile={profile} />}
    </>
  );
}
