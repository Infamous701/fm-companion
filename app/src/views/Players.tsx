import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import type { FieldDef, Filter, Page, PlayerProfile, PlayerRow, Preset, Sort } from "../bindings";
import { ColumnsIcon, DensityIcon, GripIcon, SlidersIcon, SortDownIcon, SortUpIcon, ViewsIcon, PinItemIcon, AddItemIcon, HideItemIcon, ResetItemIcon } from "../components/Icons";
import { ViewsMenu } from "../components/ViewsMenu";
import { ColumnPicker } from "../components/ColumnPicker";
import { ContextMenu } from "../components/ContextMenu";
import { Drawer } from "../components/Drawer";
import { FilterChips } from "../components/FilterChips";
import { FilterPanel } from "../components/FilterPanel";
import { PanelResizer } from "../components/PanelResizer";
import { PlayerProfileView } from "../components/PlayerProfileView";
import { Pager } from "../components/Pager";
import { Popover } from "../components/Popover";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { isFilterList, type MyClub } from "../lib/filters";
import { mergeFilters } from "../lib/command";
import type { PlayersRequest } from "../lib/search";
import { formatDate, formatNumber } from "../lib/format";
import { withGender } from "../lib/gender";
import { WAGE_PERIODS, formatMoney, formatPounds, formatWage } from "../lib/money";
import { aimAt, changesOrder, dropBefore, PINNED, totalWidth, widthOf, type Hit, type Spot } from "../lib/columns";
import { isWidthOrNull, OVERLAY_BELOW, panelWidth } from "../lib/panelWidth";
import { clampPage, PAGE_SIZE, pageCount, pageForKey, stepProfile } from "../lib/paging";
import { loadJson, saveJson } from "../lib/persist";
import { startPointerDrag } from "../lib/pointerDrag";
import { abilityBand, positionGroup } from "../lib/ratings";
import { highPositions, POSITION_KEYS, positionsTitle } from "../lib/positions";
import { useColumnLayout } from "../lib/useColumnLayout";
import { defaultWidthOf, extraKeys, headingOf as fieldHeading, showValue } from "../lib/fieldColumns";
import { selectableFields } from "../lib/sheet";
import { shortHeading } from "../lib/shortNames";
import { scrollStep } from "../lib/autoScroll";
import { LOADING_BAR_DELAY, SKELETON_ROWS, skeletonWidth } from "../lib/skeleton";
import { clickSort, parseSavedSorts, querySorts, sortLevel, sortsOf } from "../lib/sorting";
import { useDelayedFlag } from "../lib/useDelayedFlag";
import { applyColumns, DEFAULT_SORT, isView, viewDef } from "../lib/views";
import { columnOffer, groupFields, menuFields, searchFields, shownIn } from "../lib/columnMenu";
import { playerSets, setState, toggleSet, type ColumnSet } from "../lib/columnSets";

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
  /** A shorter heading for the table (the full `label` is the tooltip and is used everywhere else). */
  short?: string;
  numeric?: boolean;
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
    cell: (p) => text(p.nation ?? p.nation_code),
  },
  {
    key: "club",
    label: "Club",
    cell: (p) => text(p.club),
  },
  {
    key: "division",
    label: "Division",
    cell: (p) => <span className="sub">{text(p.division)}</span>,
  },
  {
    key: "best_position",
    label: "Pos",
    // every position rated 18 or more (the ratings come with the row: see wantedKey); the best one when none is
    cell: (p) => {
      const high = highPositions(p.extra);
      if (high.length === 0) return p.best_position ? <span className={`pos ${positionGroup(p.best_position)}`}>{p.best_position}</span> : "";
      return (
        <span className="pos-list" title={positionsTitle(high)}>
          {high.map((h) => (
            <span key={h.position} className={`pos ${positionGroup(h.position)}`}>
              {h.position}
            </span>
          ))}
        </span>
      );
    },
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
const BUILT_IN: ReadonlySet<string> = new Set(ALL_KEYS);
const isKeys = (v: unknown): v is string[] => Array.isArray(v) && v.every((k) => typeof k === "string");
const isDensity = (v: unknown): v is "comfortable" | "compact" => v === "comfortable" || v === "compact";

/** `pageNo` is the page these rows belong to (the screen may already have moved on to another). */
type Load = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; page: Page<PlayerRow>; pageNo: number };

/** Players of the save: quick filters, filter chips, a sortable table, and a profile in a side panel. */
export function Players({ request }: { request: PlayersRequest | null }) {
  const { money, gender, dataVersion } = useApp();
  const [defs, setDefs] = useState<FieldDef[] | null>(null);
  const [today, setToday] = useState<string>("");
  // the club the save’s manager works for (the "My team" quick filter), from the latest scan
  const [myClub, setMyClub] = useState<MyClub | null>(null);
  const [filters, setFiltersState] = useState<Filter[]>(() => loadJson("players.filters", [], isFilterList));
  // up to three sorts, the first the main one (what is saved may be the single sort an older version kept)
  const [sorts, setSortsState] = useState<Sort[]>(
    () => parseSavedSorts(loadJson<unknown>("players.sort", null, (_v): _v is unknown => true)) ?? [DEFAULT_SORT],
  );
  const [shown, setShown] = useState<string[]>(() => loadJson("players.columns", ALL_KEYS, isKeys));
  const [density, setDensity] = useState<"comfortable" | "compact">(() => loadJson("players.density", "comfortable", isDensity));
  const [pageNo, setPageNo] = useState(0);
  // after the profile arrow crosses to another page: which row of that page to open once it has loaded
  const [pendingOpen, setPendingOpen] = useState<"first" | "last" | null>(null);
  const [load, setLoad] = useState<Load>({ state: "loading" });
  const [fetching, setFetching] = useState(false);
  // the loading bar only appears once a load has taken a moment
  const slowLoad = useDelayedFlag(fetching, LOADING_BAR_DELAY);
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
  const allKeys = useMemo(() => [...ALL_KEYS, ...extraKeys(shown, BUILT_IN)], [shown]);
  const layout = useColumnLayout(allKeys);
  const [dragKey, setDragKey] = useState<string | null>(null);
  // where the dragged column would land: the column and side, and the spot (screen pixels) for the drop line
  const [drop, setDrop] = useState<{ key: string; side: "before" | "after"; x: number; top: number; height: number } | null>(null);
  const [resizing, setResizing] = useState<string | null>(null);
  // the Columns menu: the row being dragged and where it would land
  const [rowDrag, setRowDrag] = useState<string | null>(null);
  const [rowDrop, setRowDrop] = useState<{ key: string; side: "before" | "after" } | null>(null);
  const colListRef = useRef<HTMLDivElement>(null);
  const tableRef = useRef<HTMLTableElement>(null);
  // the click that ends a column move must not also sort
  const justMoved = useRef(false);
  // every other field becomes a column made from its definition: the value comes back in the row's `extra`
  const fieldDefs = useMemo(() => new Map(selectableFields(defs ?? []).filter((d) => !BUILT_IN.has(d.key)).map((d) => [d.key, d])), [defs]);
  const byKey = useMemo(() => {
    const m = new Map<string, Column>(COLUMNS.map((c) => [c.key, c]));
    for (const d of fieldDefs.values()) {
      m.set(d.key, {
        key: d.key,
        label: fieldHeading(d),
        short: shortHeading(d.key) ?? undefined,
        numeric: d.kind === "number",
        cell: (p) => {
          const v = showValue(d, p.extra[d.key]);
          if (v.flag) return <span className={`yn ${v.flag}`}>{v.text}</span>;
          return v.band ? <span className={`rated ${v.band}${v.top ? " top" : ""}`}>{v.text}</span> : v.text;
        },
      });
    }
    return m;
  }, [fieldDefs]);
  const widths = useMemo(() => {
    const w: Record<string, number> = {};
    for (const d of fieldDefs.values()) w[d.key] = defaultWidthOf(d);
    return { ...w, ...layout.widths };
  }, [fieldDefs, layout.widths]);
  // the columns to ask the backend for (a saved field that no longer exists would only make the list fail)
  // (the Pos column needs every position rating, to show all those of 18 or more)
  const wantedKey = useMemo(() => {
    const keys = extraKeys(shown, BUILT_IN);
    if (shown.includes("best_position")) for (const k of POSITION_KEYS) if (!keys.includes(k)) keys.push(k);
    return keys.filter((k) => fieldDefs.has(k)).join(",");
  }, [shown, fieldDefs]);
  const columns = useMemo(
    () => layout.order.filter((k) => k === PINNED || shown.includes(k)).flatMap((k) => byKey.get(k) ?? []),
    [layout.order, shown, byKey],
  );
  const tableMin = totalWidth(columns.map((c) => c.key), widths);

  const endDrag = () => {
    setDragKey(null);
    setDrop(null);
  };

  /**
   * Moving a column: press a header and drag sideways (a click, with no drag, still sorts). The header itself
   * follows the pointer, and one glowing line shows where the column will land. It is worked out from where
   * each header sat when the drag began, since the dragged one then moves.
   */
  const startMove = (e: React.PointerEvent<HTMLElement>, key: string) => {
    if (key === PINNED || resizing !== null) return;
    const header = e.currentTarget;
    let frame = { top: 0, height: 0 };
    let target: Hit | null = null;
    // the table scrolls sideways while the drag is near its edge: where the pointer is, how far it has moved,
    // and where the table's scrolling began (the header scrolls with the table, so it is moved back to the pointer)
    const scroller = tableRef.current?.closest<HTMLElement>(".table-scroll") ?? null;
    let pointerX = e.clientX;
    let pointerDx = 0;
    let scrollAtStart = 0;
    let frameId = 0;

    /** The headings' places on screen now; the dragged one is measured without the shift it is carrying. */
    const measure = (carried: number): Spot[] =>
      Array.from(tableRef.current?.querySelectorAll<HTMLElement>("thead th[data-col]") ?? []).map((h) => {
        const r = h.getBoundingClientRect();
        const shift = h === header ? carried : 0;
        return { key: h.dataset.col as string, start: r.left - shift, end: r.right - shift };
      });

    /** Follows the pointer and the scroll: the header under the pointer, and the line where it would land. */
    const update = () => {
      const carried = pointerDx + ((scroller?.scrollLeft ?? 0) - scrollAtStart);
      header.style.transform = `translateX(${carried}px)`;
      // the line only shows where a drop would really move the column: over its own place (or the edge it
      // already sits at) it shows nothing, so a line always means "it will land here"
      const hit = aimAt(measure(carried), pointerX, PINNED);
      target = hit && changesOrder(layout.order, key, hit) ? hit : null;
      const next = target && { key: target.key, side: target.side, x: target.edge, ...frame };
      setDrop((d) => (next && d?.key === next.key && d.side === next.side && d.x === next.x ? d : next));
    };

    /** Every frame of the drag: scroll when the pointer is near the table's edge (the scroll event does the rest). */
    const autoScroll = () => {
      if (scroller) {
        const box = scroller.getBoundingClientRect();
        // the Name column does not scroll away, so the part that scrolls begins after it
        const pinned = scroller.querySelector<HTMLElement>("thead th.pin")?.getBoundingClientRect().width ?? 0;
        const step = scrollStep(pointerX, box.left + pinned, box.right);
        if (step !== 0) scroller.scrollLeft += step;
      }
      frameId = requestAnimationFrame(autoScroll);
    };

    startPointerDrag(e, "x", {
      onStart: () => {
        // the line spans the visible part of the table
        const box = scroller?.getBoundingClientRect();
        frame = { top: box?.top ?? 0, height: box?.height ?? 0 };
        scrollAtStart = scroller?.scrollLeft ?? 0;
        setDragKey(key);
        scroller?.addEventListener("scroll", update);
        frameId = requestAnimationFrame(autoScroll);
      },
      onMove: (x, dx) => {
        pointerX = x;
        pointerDx = dx;
        update();
      },
      onEnd: (dropped) => {
        cancelAnimationFrame(frameId);
        scroller?.removeEventListener("scroll", update);
        header.style.transform = "";
        if (dropped && target) layout.move(key, dropBefore(layout.order, target.key, target.side));
        endDrag();
        // the click that ends the drag must not also sort
        justMoved.current = true;
        window.setTimeout(() => {
          justMoved.current = false;
        }, 0);
      },
    });
  };

  /**
   * Moving a column in the Columns menu: press a row and drag up or down (a click on the name still ticks the
   * box). The row follows the pointer, and a bar shows where it will land.
   */
  const startRowMove = (e: React.PointerEvent<HTMLElement>, key: string) => {
    const row = e.currentTarget;
    let spots: Spot[] = [];
    let target: Hit | null = null;
    startPointerDrag(e, "y", {
      onStart: () => {
        spots = Array.from(colListRef.current?.querySelectorAll<HTMLElement>("[data-colrow]") ?? []).map((r) => {
          const box = r.getBoundingClientRect();
          return { key: r.dataset.colrow as string, start: box.top, end: box.bottom };
        });
        setRowDrag(key);
      },
      onMove: (y, dy) => {
        row.style.transform = `translateY(${dy}px)`;
        const hit = aimAt(spots, y);
        target = hit && changesOrder(layout.order, key, hit) ? hit : null;
        const next = target && { key: target.key, side: target.side };
        setRowDrop((d) => (next && d?.key === next.key && d.side === next.side ? d : next));
      },
      onEnd: (dropped) => {
        row.style.transform = "";
        if (dropped && target) layout.move(key, dropBefore(layout.order, target.key, target.side));
        setRowDrag(null);
        setRowDrop(null);
      },
    });
  };

  /** Dragging a column's right edge: its width follows the pointer. */
  const startResize = (e: React.PointerEvent<HTMLElement>, key: string) => {
    e.preventDefault();
    e.stopPropagation();
    const handle = e.currentTarget;
    const startX = e.clientX;
    const startW = handle.closest("th")?.getBoundingClientRect().width ?? widthOf(widths, key);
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
  // columns a search-box request asked to show, waiting for the field list
  const [pendingColumns, setPendingColumns] = useState<string[]>([]);
  // the search box in the top bar: open a player, or add the filters it read
  useEffect(() => {
    if (!request) return;
    if (request.kind === "open") {
      setOpenUid(request.uid);
      return;
    }
    // (a line of only `col ...` has no filters: leave the filters, and the page, alone)
    if (request.filters.length > 0) updateFilters((list) => mergeFilters(list, request.filters));
    // columns to show: queued until the field list is here (the table may have just opened, with nothing loaded)
    if (request.columns && request.columns.length > 0) setPendingColumns((p) => [...p, ...(request.columns ?? [])]);
  }, [request, updateFilters]);
  useEffect(() => {
    if (!defs || pendingColumns.length === 0) return;
    const wanted = pendingColumns.filter((k) => byKey.has(k));
    setPendingColumns([]);
    if (wanted.length === 0) return;
    const next = [...shown, ...wanted.filter((k) => !shown.includes(k))];
    setShown(next);
    saveJson("players.columns", next);
    wanted.forEach((k) => layout.add(k));
  }, [defs, pendingColumns, byKey, shown, layout]);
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
  const setSorts = (list: Sort[]) => {
    setSortsState(list);
    saveJson("players.sort", list);
    setPageNo(0);
    setPendingOpen(null);
  };

  useEffect(() => {
    api.fieldCatalogue("player").then(setDefs).catch((e) => setLoad({ state: "error", message: message(e) }));
    // the in-game date, for "contract ends within a year"
    api
      .summary()
      .then((s) => {
        setToday(s.summary.reference_date);
        const scan = s.summary.latest_scan;
        setMyClub(scan?.my_club_uid != null ? { uid: scan.my_club_uid, name: scan.my_club } : null);
      })
      .catch(() => {});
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
      .listPlayers({
        filters: withGender(usable, gender),
        ...querySorts(sorts),
        offset: pageNo * PAGE_SIZE,
        limit: PAGE_SIZE,
        columns: wantedKey ? wantedKey.split(",") : [],
      })
      .then((page) => !cancelled && setLoad({ state: "ready", page, pageNo }))
      .catch((e) => !cancelled && setLoad({ state: "error", message: message(e) }))
      .finally(() => !cancelled && setFetching(false));
    return () => {
      cancelled = true;
    };
  }, [defs, usable, gender, sorts, pageNo, dataVersion, wantedKey]);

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

  /** A click on a heading; with Shift, as another level of the sort (up to three). */
  const sortBy = (key: string, additive: boolean) =>
    setSorts(clickSort(sorts, key, additive, DESC_FIRST.has(key) || fieldDefs.get(key)?.kind === "number"));

  const toggleColumn = (key: string) => {
    const next = shown.includes(key) ? shown.filter((k) => k !== key) : [...shown, key];
    setShown(next);
    saveJson("players.columns", next);
    if (next.includes(key)) layout.add(key);
  };

  // saved views: the filters, sort and columns kept together under a name
  const [views, setViews] = useState<Preset[]>([]);
  const [viewsOpen, setViewsOpen] = useState(false);
  const [viewError, setViewError] = useState<string | null>(null);
  const loadViews = useCallback(() => {
    api.presets("player").then(setViews).catch((e) => setViewError(message(e)));
  }, []);
  useEffect(loadViews, [loadViews]);
  const current = useMemo(() => viewDef(filters, sorts, shown, layout.order), [filters, sorts, shown, layout.order]);
  const activeView = useMemo(() => views.find((v) => isView(v.def, current)) ?? null, [views, current]);
  const saveView = async (name: string) => {
    setViewError(null);
    try {
      await api.presetSave(name, "player", current);
      loadViews();
    } catch (e) {
      setViewError(message(e));
    }
  };
  const deleteView = (id: number) => {
    setViewError(null);
    api.presetDelete(id).then(loadViews).catch((e) => setViewError(message(e)));
  };
  const applyView = (view: Preset) => {
    setViewError(null);
    setFilters(view.def.filters);
    setSorts(sortsOf(view.def).length > 0 ? sortsOf(view.def) : [DEFAULT_SORT]);
    const cols = applyColumns(view.def.columns, layout.order, new Set(byKey.keys()));
    if (cols) {
      setShown(cols.shown);
      saveJson("players.columns", cols.shown);
      layout.replaceOrder(cols.order);
    }
    setViewsOpen(false);
  };

  // the Columns menu: every field that can be a column (the heading is the column's own where it has one), in
  // groups, or the ones a search finds
  const [colQuery, setColQuery] = useState("");
  const menu = useMemo(() => {
    const all = selectableFields(defs ?? []);
    // the "Condition" group is only morale, which the profile no longer shows: not offered as a column
    const fields = menuFields(all.filter((d) => d.group !== "Condition"), PINNED, (d) => byKey.get(d.key)?.label ?? fieldHeading(d), (d) => shortHeading(d.key));
    return {
      fields,
      groups: groupFields(fields),
      names: new Map(all.map((d) => [d.key, d.label] as const)),
    };
  }, [defs, byKey]);
  const found = useMemo(() => searchFields(menu.fields, colQuery, menu.names), [menu, colQuery]);
  const sets = useMemo(() => playerSets(selectableFields(defs ?? [])), [defs]);
  /** A column set was clicked: add all of it, or take all of it away. */
  const clickSet = (set: ColumnSet) => {
    const next = toggleSet(shown, set);
    setShown(next);
    saveJson("players.columns", next);
    for (const k of next) if (!shown.includes(k)) layout.add(k);
  };
  // the menu a right-click on a column heading opens: for which column, where, and whether it is picking a field to add
  const [headerMenu, setHeaderMenu] = useState<{ key: string; x: number; y: number; step: "menu" | "pick" } | null>(null);
  const closeHeaderMenu = useCallback(() => setHeaderMenu(null), []);
  /** The fields the picker offers: those that are not columns yet. */
  const notShown = useMemo(() => menu.fields.filter((f) => !shown.includes(f.key)), [menu, shown]);
  /** A field picked from a heading's menu: shown, straight after that heading's column. */
  const addAfterHeader = (key: string) => {
    if (!headerMenu) return;
    const next = shown.includes(key) ? shown : [...shown, key];
    setShown(next);
    saveJson("players.columns", next);
    layout.addAfter(key, headerMenu.key);
    setHeaderMenu(null);
  };
  const closeColumns = () => {
    setColumnsOpen(false);
    setColQuery("");
  };
  /** The shown columns, in order, as the menu lists them (the pinned one cannot move or hide). */
  const shownRows = useMemo(
    () => layout.order.filter((k) => k !== PINNED && shown.includes(k) && byKey.has(k)),
    [layout.order, shown, byKey],
  );
  /** Keyboard move: past the neighbour that is shown (a hidden column between would make the press do nothing). */
  const shiftShown = (key: string, delta: -1 | 1) => {
    const i = shownRows.indexOf(key);
    if (delta === -1) {
      if (i > 0) layout.move(key, shownRows[i - 1]);
    } else if (i >= 0 && i < shownRows.length - 1) {
      layout.move(key, shownRows[i + 2] ?? null);
    }
  };
  /** Back to the default columns, order and widths. */
  const resetColumns = () => {
    setShown(ALL_KEYS);
    saveJson("players.columns", ALL_KEYS);
    layout.reset(ALL_KEYS);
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
            myClubUid={myClub?.uid ?? null}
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
                offerColumn={(field) => columnOffer(field, shown, menu.fields)}
                myClub={myClub}
                onAddColumn={toggleColumn}
                onAddColumns={(fields) => {
                  const next = [...shown, ...fields.filter((k) => !shown.includes(k))];
                  setShown(next);
                  saveJson("players.columns", next);
                  fields.forEach((k) => layout.add(k));
                }}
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
          <button className="btn quiet" onClick={() => setViewsOpen((o) => !o)} aria-expanded={viewsOpen}>
            <ViewsIcon /> Views
          </button>
          {viewsOpen && (
            <Popover align="right" label="Views" onClose={() => setViewsOpen(false)}>
              <ViewsMenu
                views={views}
                activeId={activeView?.id ?? null}
                error={viewError}
                onApply={applyView}
                onSave={saveView}
                onDelete={deleteView}
              />
            </Popover>
          )}
        </span>
        <span className="anchor">
          <button className="btn quiet" onClick={() => setColumnsOpen((o) => !o)} aria-expanded={columnsOpen}>
            <ColumnsIcon /> Columns
          </button>
          {columnsOpen && (
            <Popover align="right" label="Columns" onClose={closeColumns}>
              <h3>
                Columns <span className="col-count">{shownRows.length + 1} shown</span>
              </h3>
              <input
                className="col-search"
                type="search"
                placeholder="Search fields…"
                aria-label="Search fields"
                autoFocus
                value={colQuery}
                onChange={(e) => setColQuery(e.target.value)}
              />
              <div className="col-body">
              {colQuery.trim() ? (
                <div className="col-list">
                  {found.map((f) => (
                    <label key={f.key}>
                      <input type="checkbox" checked={shown.includes(f.key)} onChange={() => toggleColumn(f.key)} />
                      {f.label}
                      {f.short && <span className="col-short">{f.short}</span>}
                      <span className="col-group">{f.group}</span>
                    </label>
                  ))}
                  {found.length === 0 && <p className="col-none">No field matches “{colQuery.trim()}”.</p>}
                </div>
              ) : (
                <>
              {sets.length > 0 && (
                <>
                  <h4 className="col-section">Attribute Sets</h4>
                  <div className="col-sets">
                    {sets.map((s) => {
                      const state = setState(shown, s);
                      const n = s.keys.filter((k) => shown.includes(k)).length;
                      return (
                        <button
                          key={s.id}
                          className={`chip-btn${state === "all" ? " on" : ""}`}
                          aria-pressed={state === "all"}
                          title={state === "all" ? `Remove the ${s.keys.length} ${s.label} columns` : `Show all ${s.keys.length} ${s.label} columns`}
                          onClick={() => clickSet(s)}
                        >
                          {s.label}
                          <span className="col-group">
                            {n}/{s.keys.length}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </>
              )}
              <h4 className="col-section">Shown</h4>
              <div className="col-list" ref={colListRef}>
                {/* Name is always the first column of the table: shown here the same way, but it cannot be moved or hidden */}
                <div className="col-row pinned" title="Name always stays first, and cannot be hidden">
                  <span className="col-grip" aria-hidden="true">
                    <PinItemIcon />
                  </span>
                  <label>
                    <input type="checkbox" checked disabled />
                    {byKey.get(PINNED)?.label ?? "Name"}
                  </label>
                </div>
                {shownRows.map((k) => {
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
                            shiftShown(k, e.key === "ArrowUp" ? -1 : 1);
                          }}
                        >
                          <GripIcon />
                        </button>
                        <label>
                          <input type="checkbox" checked onChange={() => toggleColumn(k)} />
                          {c.label}
                          {c.short && <span className="col-short">{c.short}</span>}
                        </label>
                      </div>
                    );
                  })}
              </div>
              <h4 className="col-section">Add or remove</h4>
              {menu.groups.map((g) => (
                <details className="col-group-box" key={g.group}>
                  <summary>
                    {g.group}
                    <span className="col-group">
                      {shownIn(g, shown)} of {g.fields.length}
                    </span>
                  </summary>
                  <div className="col-list">
                    {g.fields.map((f) => (
                      <label key={f.key}>
                        <input type="checkbox" checked={shown.includes(f.key)} onChange={() => toggleColumn(f.key)} />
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
              <button className="btn quiet col-reset" onClick={resetColumns} title="The default columns, in the default order and widths">
                Reset to default
              </button>
            </Popover>
          )}
        </span>
      </div>

      <div className={resizing ? "table-card resizing" : dragKey ? "table-card moving" : "table-card"}>
        {/* a bar along the top while a load takes longer than a blink */}
        {slowLoad && <div className="load-bar" role="progressbar" aria-label="Loading players" />}
        <div className={fetching && page ? "table-scroll stale" : "table-scroll"} aria-busy={fetching}>
          <table ref={tableRef} className={density === "compact" ? "list fixed dense" : "list fixed"} style={{ minWidth: tableMin }}>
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
                      className={`${c.numeric ? "num" : ""}${pinned ? " pin" : ""}${dragKey === c.key ? " dragging" : ""}`.trim() || undefined}
                      aria-sort={mine ? (mine.desc ? "descending" : "ascending") : "none"}
                      data-col={c.key}
                      onPointerDown={(e) => startMove(e, c.key)}
                      onContextMenu={(e) => {
                        e.preventDefault();
                        // from the keyboard (the menu key) there is no pointer: open it under the heading
                        const r = e.currentTarget.getBoundingClientRect();
                        const fromKeyboard = e.clientX === 0 && e.clientY === 0;
                        setHeaderMenu({ key: c.key, x: fromKeyboard ? r.left : e.clientX, y: fromKeyboard ? r.bottom : e.clientY, step: "menu" });
                      }}
                      onClick={(e) => {
                        if (!justMoved.current) sortBy(c.key, e.shiftKey);
                      }}
                      title={`${c.short ? `${c.label}: click` : "Click"} to sort, Shift+click to add as another sort${pinned ? "" : ", drag to move"}`}
                    >
                      {/* the whole header sorts; the button is there for the keyboard (its click reaches the header) */}
                      <button className="th-button" aria-label={c.short ? c.label : undefined}>
                        <span className="th-text">{c.short ?? headingOf(c)}</span>
                        <span className="sort-mark" aria-hidden="true">
                          {mine ? mine.desc ? <SortDownIcon /> : <SortUpIcon /> : null}
                          {mine && sorts.length > 1 && <span className="sort-level">{level}</span>}
                        </span>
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
                          layout.setWidth(c.key, widthOf(widths, c.key) + step);
                        }}
                      />
                    </th>
                  );
                })}
                <th className="filler" aria-hidden="true" />
              </tr>
            </thead>
            <tbody>
              {/* before the first page has arrived: grey rows where the players will be */}
              {load.state === "loading" &&
                Array.from({ length: SKELETON_ROWS }, (_, r) => (
                  <tr key={`skeleton-${r}`} className="skeleton-row" aria-hidden="true">
                    {columns.map((c, ci) => (
                      <td key={c.key} className={`${c.numeric ? "num" : ""}${c.key === PINNED ? " pin" : ""}`.trim() || undefined}>
                        <span className="skeleton" style={{ width: `${skeletonWidth(r, ci)}%` }} />
                      </td>
                    ))}
                    <td className="filler" />
                  </tr>
                ))}
              {rows.map((p, i) => (
                <tr
                  key={p.uid}
                  className={p.uid === openUid ? "selected" : undefined}
                  style={{ animationDelay: `${Math.min(i, 14) * 18}ms` }}
                  onClick={() => setOpenUid(p.uid)}
                >
                  {columns.map((c) => (
                    <td
                      key={c.key}
                      className={`${c.numeric ? "num" : ""}${c.key === PINNED ? " pin" : ""}${dragKey === c.key ? " dim" : ""}`.trim() || undefined}
                      title={c.key === "value" || c.key === "wage" ? storedAs(p, c.key) : undefined}
                    >
                      {c.cell(p, fmt, fmtWage)}
                    </td>
                  ))}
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

      {headerMenu && (
        <ContextMenu x={headerMenu.x} y={headerMenu.y} label="Column" onClose={closeHeaderMenu}>
          {headerMenu.step === "menu" ? (
            <>
              <button
                className="ctx-item"
                role="menuitem"
                autoFocus
                onClick={() => setHeaderMenu({ ...headerMenu, step: "pick" })}
              >
                <span className="ctx-lead">
                  <AddItemIcon />
                </span>
                Add column…
              </button>
              {headerMenu.key !== PINNED && (
                <button
                  className="ctx-item"
                  role="menuitem"
                  onClick={() => {
                    toggleColumn(headerMenu.key);
                    setHeaderMenu(null);
                  }}
                >
                  <span className="ctx-lead">
                    <HideItemIcon />
                  </span>
                  Hide column
                </button>
              )}
              <div className="ctx-sep" role="separator" />
              <button
                className="ctx-item"
                role="menuitem"
                title="The default columns, in the default order and widths"
                onClick={() => {
                  resetColumns();
                  setHeaderMenu(null);
                }}
              >
                <span className="ctx-lead">
                  <ResetItemIcon />
                </span>
                Reset columns
              </button>
            </>
          ) : (
            <ColumnPicker fields={notShown} names={menu.names} after={byKey.get(headerMenu.key)?.label} onPick={addAfterHeader} />
          )}
        </ContextMenu>
      )}

      {dragKey !== null && drop && <div className="drop-line" style={{ left: drop.x, top: drop.top, height: drop.height }} aria-hidden="true" />}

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
