import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import type { FieldDef, Filter, Page, Sort, StaffProfile, StaffRow } from "../bindings";
import { useTranslation } from "../i18n";
import { ColumnsMenu } from "../components/ColumnsMenu";
import { Drawer } from "../components/Drawer";
import { EmptyList } from "../components/EmptyList";
import { ListBadge, ListPhoto } from "../components/Badge";
import { Star } from "../components/Star";
import { useShortlists } from "../lib/shortlists";
import { usesShortlist, withNewExtras, type ListScope } from "../lib/shortlist";
import { useSelection } from "../lib/useSelection";
import { SelectAllBox, SelectionBar } from "../components/SelectionBar";
import { CompareButton } from "../components/CompareButton";
import { CompareTrayBar } from "../components/CompareTray";
import { collectUids, pageState } from "../lib/selection";

const NO_FILTERS: Filter[] = [];
import { FilterChips } from "../components/FilterChips";
import { FilterPanel } from "../components/FilterPanel";
import { HeaderMenu } from "../components/HeaderMenu";
import { DensityIcon, SlidersIcon } from "../components/Icons";
import { Pager } from "../components/Pager";
import { PanelResizer } from "../components/PanelResizer";
import { Rating } from "../components/Rating";
import { OpenPlace, WithPlaceProfile } from "../components/ClubProfileView";
import { PlaceLink, RowLink, rowArrowKeys } from "../components/RowLink";
import { RowNavProvider, type Place } from "../lib/rowNav";
import { StaffProfileView } from "../components/StaffProfileView";
import { DropLine, TableHead, type HeaderMenuAt } from "../components/TableHead";
import { TableScroll } from "../components/TableScroll";
import { ViewsButton } from "../components/ViewsMenu";
import { api } from "../lib/api";
import { columnOffer, groupFields, menuFields } from "../lib/columnMenu";
import { PINNED, totalWidth } from "../lib/columns";
import { staffSets, toggleSet, type ColumnSet } from "../lib/columnSets";
import { mergeFilters } from "../lib/command";
import { useApp } from "../lib/context";
import { defaultWidthOf, extraKeys, FIELD_HINTS, headingOf as fieldHeading, showValue } from "../lib/fieldColumns";
import { isFilterList, type MyClub } from "../lib/filters";
import { formatDate, formatNumber } from "../lib/format";
import { withGender } from "../lib/gender";
import { preferredJobName, staffJobLabel } from "../lib/jobs";
import { WAGE_PERIODS, formatWage } from "../lib/money";
import { isWidthOrNull, OVERLAY_BELOW, panelWidth } from "../lib/panelWidth";
import { PAGE_SIZE, clampPage, pageCount, pageForKey, stepProfile } from "../lib/paging";
import { hasOpenModalLayer } from "../lib/useFocusTrap";
import { loadJson, saveJson, subscribeJson } from "../lib/persist";
import type { OpenRequest } from "../lib/search";
import { columnFields, selectableFields } from "../lib/sheet";
import { shortHeading } from "../lib/shortNames";
import { SKELETON_ROWS, skeletonWidth } from "../lib/skeleton";
import { clickSort, parseSavedSorts, querySorts, sortsOf, usableSorts } from "../lib/sorting";
import { STAFF_COLUMNS, STAFF_DEFAULT_SORT } from "../lib/staffColumns";
import { useColumnDrag } from "../lib/useColumnDrag";
import { useColumnLayout } from "../lib/useColumnLayout";
import { useSavedViews } from "../lib/useSavedViews";
import { useRefreshPulse } from "../lib/useRefreshPulse";
import { applyColumns, viewDef } from "../lib/views";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

interface Column {
  key: string;
  label: string;
  /** A shorter heading for the table (the full `label` is the tooltip). */
  short?: string;
  /** Optional description prepended to the column header tooltip. */
  hint?: string;
  numeric?: boolean;
  cell: (r: StaffRow) => ReactNode;
}

/** The standard columns' cells (the rest come from the field list, with their values in the row's `extra`). */
function builtInCell(key: string, money: Parameters<typeof formatWage>[1]): (r: StaffRow) => ReactNode {
  switch (key) {
    case "name":
      return (r) => (
        <>
          <CompareButton uid={r.uid} name={r.name} kind="staff" />
          <Star uid={r.uid} name={r.name} />
          <ListPhoto uid={r.uid} name={r.name} />
          <RowLink uid={r.uid} className="cell-name">
            {r.name}
          </RowLink>
        </>
      );
    case "age":
      return (r) => r.age ?? "";
    case "female":
      return (r) => (r.is_female ? "Female" : "Male");
    case "nation":
      return (r) => (
        <>
          <ListBadge kind="nation" uid={r.nation_uid} name={r.nation} />
          <PlaceLink kind="nation" uid={r.nation_uid}>
            {r.nation ?? r.nation_code ?? ""}
          </PlaceLink>
        </>
      );
    case "club":
      return (r) => (
        <>
          <ListBadge kind="club" uid={r.club_uid} name={r.club} />
          <PlaceLink kind="club" uid={r.club_uid}>
            {r.club ?? ""}
          </PlaceLink>
        </>
      );
    case "division":
      return (r) => (
        <span className="sub">
          <ListBadge kind="competition" uid={r.division ? r.competition_uid : null} name={r.division} />
          {r.division ?? ""}
        </span>
      );
    case "job_type":
      return (r) => staffJobLabel(r.job_type);
    case "preferred_job":
      return (r) => preferredJobName(r.preferred_job) ?? "";
    case "ca":
      return (r) => <Rating n={r.ca} />;
    case "pa":
      return (r) => <Rating n={r.pa} />;
    case "wage":
      return (r) => (r.wage == null ? "" : formatWage(r.wage, money));
    case "expires":
      return (r) => (r.expires ? formatDate(r.expires) : "");
    default:
      return () => "";
  }
}

const ALL_KEYS = STAFF_COLUMNS.map((c) => c.key);
const BUILT_IN: ReadonlySet<string> = new Set(ALL_KEYS);
/** The standard columns' starting widths (a field added as a column gets one from its kind). */
const STAFF_WIDTHS: Record<string, number> = Object.fromEntries(STAFF_COLUMNS.map((c) => [c.key, c.width]));
const isKeys = (v: unknown): v is string[] => Array.isArray(v) && v.every((k) => typeof k === "string");

/** `pageNo` is the page these rows belong to (the screen may already have moved on to another). */
type Load = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; page: Page<StaffRow>; pageNo: number };

/**
 * The staff of the save: a filter panel, filter chips, a sortable table, and a profile in a side panel. The table
 * works as the players table does: any staff field can be a column (the Columns menu, a heading's right-click menu,
 * the + on a filter chip), columns move and resize, and filters, sort and columns can be saved as a view.
 */
export function Staff({ open, onOpened, scope, active = true }: { open?: OpenRequest | null; onOpened?: () => void; scope?: ListScope; active?: boolean } = {}) {
  const { t } = useTranslation("screens");
  const { gender, setGender, dataVersion, money, listPhotos, listBadges } = useApp();
  // on the Shortlists screen: own saved layout, a list that always applies, and the note column on by default
  const store = scope?.store ?? "staff";
  const locked = scope?.locked ?? NO_FILTERS;
  const lockedKey = JSON.stringify(locked);
  const defaultShown = useMemo(() => [...ALL_KEYS, ...(scope?.extraColumns ?? [])], [scope?.extraColumns]);
  const shortlists = useShortlists();
  // the field list names each shortlist (list.<id>): read again when a list is made, renamed or deleted
  const listNames = shortlists.lists.map((l) => `${l.id}:${l.name}`).join("\n");
  const [defs, setDefs] = useState<FieldDef[] | null>(null);
  const [filters, setFiltersState] = useState<Filter[]>(() => loadJson(`${store}.filters`, [], isFilterList));
  const [sorts, setSortsState] = useState<Sort[]>(
    () => parseSavedSorts(loadJson<unknown>(`${store}.sort`, null, (_v): _v is unknown => true)) ?? [STAFF_DEFAULT_SORT],
  );
  const [shown, setShownState] = useState<string[]>(() => {
    const saved = loadJson(`${store}.columns`, defaultShown, isKeys);
    return scope ? withNewExtras(saved, scope.extraColumns, loadJson(`${store}.offered`, [], isKeys)) : saved;
  });
  // a scoped table remembers which extra columns it has offered, so a hidden one is not brought back
  useEffect(() => {
    if (!scope) return;
    saveJson(`${store}.offered`, scope.extraColumns);
    saveJson(`${store}.columns`, shown);
    // once, when the table opens
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const sel = useSelection(`${lockedKey}:${dataVersion}:${gender}`);
  // tick boxes: on Shortlists and Staff tables for bulk shortlist actions
  const selectable = scope ? !!scope.selectable : true;
  const setShown = (next: string[]) => {
    setShownState(next);
    saveJson(`${store}.columns`, next);
  };
  const [pageNo, setPageNo] = useState(0);
  const [load, setLoad] = useState<Load>({ state: "loading" });
  const [fetching, setFetching] = useState(false);
  const [openUid, setOpenUid] = useState<number | null>(null);
  // a club or nation opened from a row: over the open profile (with a back arrow to it), or in a drawer of its own
  const [place, setPlace] = useState<Place | null>(null);
  useEffect(() => setPlace(null), [openUid]);
  // the menu a right-click on a column heading opens
  const [headerMenu, setHeaderMenu] = useState<HeaderMenuAt | null>(null);
  const closeHeaderMenu = useCallback(() => setHeaderMenu(null), []);
  // the screen stays mounted behind the others: any drawer or menu left open would still trap focus or answer keys there
  useEffect(() => {
    if (!active) {
      setOpenUid(null);
      setPlace(null);
      setHeaderMenu(null);
    }
  }, [active]);
  // after the profile arrow crosses to another page: which row of that page to open once it has loaded
  const [pendingOpen, setPendingOpen] = useState<"first" | "last" | null>(null);
  // columns a search-box request asked to show, waiting for the field list
  const [pendingColumns, setPendingColumns] = useState<string[]>([]);
  // a profile, filters or columns the search box asked for (also when the screen opens because of it)
  useEffect(() => {
    if (!open) return;
    setOpenUid(open.uid);
    if (open.replace) setFilters(open.filters);
    else if (open.filters.length > 0) updateFilters((list) => mergeFilters(list, open.filters));
    if (open.columns && open.columns.length > 0) setPendingColumns((p) => [...p, ...(open.columns ?? [])]);
    if (open.sort) setSorts([open.sort]);
    onOpened?.();
    // onOpened is a new function on every render; the request is told apart by its nonce
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open?.nonce]);
  // row height, as on the players list (kept separately)
  const [density, setDensity] = useState<"comfortable" | "compact">(() =>
    loadJson(`${store}.density`, "comfortable", (v): v is "comfortable" | "compact" => v === "comfortable" || v === "compact"),
  );
  const [panelShown, setPanelShown] = useState(() => loadJson(`${store}.panel`, !scope && window.innerWidth >= 1100, (v): v is boolean => typeof v === "boolean"));
  const [focus, setFocus] = useState<{ field: string } | null>(null);

  // the panel's width is shared with the players list: what the user dragged it to, else one that suits the window
  const [remembered, setRemembered] = useState<number | null>(() => loadJson("panel.width", null, isWidthOrNull));
  useEffect(() => subscribeJson("panel.width", isWidthOrNull, setRemembered), []);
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
    saveJson(`${store}.panel`, shown);
  };

  const updateFilters = useCallback((fn: (list: Filter[]) => Filter[]) => {
    setFiltersState(fn);
    setPageNo(0);
    setPendingOpen(null);
  }, []);
  const setFilters = (f: Filter[]) => updateFilters(() => f);
  useEffect(() => saveJson(`${store}.filters`, filters), [filters]);
  const setSorts = (list: Sort[]) => {
    setSortsState(list);
    saveJson(`${store}.sort`, list);
    setPageNo(0);
    setPendingOpen(null);
  };

  // the club the save’s manager works for and the in-game date (for quick filters), from the latest scan
  const [myClub, setMyClub] = useState<MyClub | null>(null);
  const [today, setToday] = useState("");
  const [retrySeq, setRetrySeq] = useState(0);
  useEffect(() => {
    api.fieldCatalogue("staff").then(setDefs).catch((e) => setLoad({ state: "error", message: message(e) }));
  }, [dataVersion, listNames, retrySeq]);
  useEffect(() => {
    api
      .summary()
      .then((s) => {
        const scan = s.summary.latest_scan;
        setMyClub(scan?.my_club_uid != null ? { uid: scan.my_club_uid, name: scan.my_club } : null);
        setToday(s.summary.reference_date);
      })
      .catch(() => {});
  }, [dataVersion]);

  // the columns: the standard ones, then every other field made from its definition (its value in the row's `extra`)
  const allKeys = useMemo(() => [...ALL_KEYS, ...extraKeys(shown, BUILT_IN)], [shown]);
  const layout = useColumnLayout(allKeys, store);
  const tableRef = useRef<HTMLTableElement>(null);
  const fieldDefs = useMemo(() => new Map(columnFields(defs ?? []).filter((d) => !BUILT_IN.has(d.key)).map((d) => [d.key, d])), [defs]);
  const byKey = useMemo(() => {
    const m = new Map<string, Column>(
      STAFF_COLUMNS.map((c) => [c.key, { key: c.key, label: c.label, numeric: c.numeric, cell: builtInCell(c.key, money) }]),
    );
    for (const d of fieldDefs.values()) {
      m.set(d.key, {
        key: d.key,
        label: fieldHeading(d),
        short: shortHeading(d.key) ?? undefined,
        hint: FIELD_HINTS[d.key],
        numeric: d.kind === "number",
        cell: (r) => {
          const v = showValue(d, r.extra[d.key]);
          if (v.flag) return <span className={`yn ${v.flag}`}>{v.text}</span>;
          return v.band ? <span className={`rated ${v.band}${v.top ? " top" : ""}`}>{v.text}</span> : v.text;
        },
      });
    }
    return m;
  }, [fieldDefs, money]);
  // columns a search-box line asked for (`col ...`), added once the field list is here
  useEffect(() => {
    if (!defs || pendingColumns.length === 0) return;
    const wanted = pendingColumns.filter((k) => byKey.has(k));
    setPendingColumns([]);
    if (wanted.length === 0) return;
    setShown([...shown, ...wanted.filter((k) => !shown.includes(k))]);
    wanted.forEach((k) => layout.add(k));
    // setShown only saves and sets state
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [defs, pendingColumns, byKey]);
  const widths = useMemo(() => {
    const w: Record<string, number> = {};
    for (const d of fieldDefs.values()) w[d.key] = defaultWidthOf(d);
    return { ...w, ...STAFF_WIDTHS, ...layout.widths };
  }, [fieldDefs, layout.widths]);
  // the columns to ask the backend for (a saved field that no longer exists would only make the list fail)
  const wantedKey = useMemo(() => extraKeys(shown, BUILT_IN).filter((k) => fieldDefs.has(k)).join(","), [shown, fieldDefs]);
  // Auto-hide the Gender column while the global Gender filter is fixed to Male or Female, unless the user explicitly toggles it on
  const [forceGenderCol, setForceGenderCol] = useState(false);
  useEffect(() => {
    if (gender === "both") setForceGenderCol(false);
  }, [gender]);
  const visibleShown = useMemo(
    () => (gender === "both" || forceGenderCol ? shown : shown.filter((k) => k !== "female")),
    [shown, gender, forceGenderCol],
  );
  const columns = useMemo(
    () => layout.order.filter((k) => k === PINNED || visibleShown.includes(k)).flatMap((k) => byKey.get(k) ?? []),
    [layout.order, visibleShown, byKey],
  );
  const tableMin = totalWidth(columns.map((c) => c.key), widths);
  const drag = useColumnDrag(
    tableRef,
    layout,
    widths,
    columns.map((c) => c.key),
  );
  const headingOf = (c: { key: string; label: string }) => (c.key === "wage" ? `Wage ${WAGE_PERIODS[money.period].suffix}` : c.label);

  // a stored filter on a field that no longer exists would only make the list fail
  const known = useMemo(() => new Set((defs ?? []).map((d) => d.key)), [defs]);
  // a saved sort on a field this build does not have (an older build, or another branch) would only make the list fail
  const sortable = useMemo(
    () => (defs ? usableSorts(sorts, (k) => known.has(k) || BUILT_IN.has(k), STAFF_DEFAULT_SORT) : sorts),
    [defs, sorts, known],
  );
  // and it is put right where it is kept, so the headings and the saved sort agree
  useEffect(() => {
    if (defs && JSON.stringify(sortable) !== JSON.stringify(sorts)) setSorts(sortable);
  }, [defs, sortable]); // eslint-disable-line react-hooks/exhaustive-deps
  const usable = useMemo(() => (defs ? filters.filter((f) => known.has(f.field) && f.field !== "female") : []), [defs, filters, known]);
  // a list filtered by a shortlist or a note reads again when one changes
  const shortlistTick = usesShortlist(usable) || locked.length > 0 ? shortlists.version : 0;
  // another list was picked on the Shortlists screen: back to the first page, with no profile left open
  useEffect(() => {
    setPageNo(0);
    setPendingOpen(null);
    setOpenUid(null);
  }, [lockedKey]);

  useEffect(() => {
    if (!defs) return;
    let cancelled = false;
    setLoad((l) => (l.state === "ready" ? l : { state: "loading" }));
    setFetching(true);
    api
      .listStaff({
        filters: withGender([...usable, ...locked], gender),
        ...querySorts(sortable),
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
    // (`locked` is told apart by lockedKey)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [defs, usable, lockedKey, gender, sortable, pageNo, dataVersion, wantedKey, shortlistTick, retrySeq]);

  const page = load.state === "ready" ? load.page : null;
  const rows = page?.rows ?? [];
  const total = page?.total ?? 0;
  const pages = pageCount(total, PAGE_SIZE);
  const goToPage = (p: number) => setPageNo(clampPage(p, pages));
  // rows that really belong to the page shown (while another loads, the old rows stay on screen)
  const settled = load.state === "ready" && load.pageNo === pageNo && !fetching;
  const columnsKey = columns.map((c) => c.key).join(",");
  const tableRefresh = useRefreshPulse(
    [page, density, money.currency, money.period, listPhotos, listBadges, columnsKey],
    settled,
  );
  // fewer rows than before (a rescan, a changed filter): stay inside the list
  useEffect(() => {
    if (settled && pageNo > pages - 1) setPageNo(clampPage(pageNo, pages));
  }, [settled, pageNo, pages]);

  // [ and ] turn the page, Ctrl+Home / Ctrl+End go to the first / last (not while hidden, typing, or behind a drawer/modal)
  useEffect(() => {
    if (!active) return;
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable)) return;
      if (openUid !== null || hasOpenModalLayer()) return;
      const to = pageForKey(e, pageNo, pages);
      if (to === null) return;
      e.preventDefault();
      setPageNo(to);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [active, pageNo, pages, openUid]);

  /** A click on a heading; with Shift, as another level of the sort (up to three). */
  const sortBy = (key: string, additive: boolean) =>
    setSorts(clickSort(sorts, key, additive, STAFF_COLUMNS.find((c) => c.key === key)?.firstDesc === true || fieldDefs.get(key)?.kind === "number"));

  const toggleColumn = (key: string) => {
    if (key === "female" && gender !== "both") {
      if (!visibleShown.includes("female")) {
        setForceGenderCol(true);
        if (!shown.includes("female")) {
          setShown([...shown, "female"]);
          layout.add("female");
        }
        return;
      }
      setForceGenderCol(false);
      return;
    }
    const next = shown.includes(key) ? shown.filter((k) => k !== key) : [...shown, key];
    setShown(next);
    if (next.includes(key)) layout.add(key);
  };
  const addColumns = (keys: string[]) => {
    setShown([...shown, ...keys.filter((k) => !shown.includes(k))]);
    keys.forEach((k) => layout.add(k));
  };
  /** Back to the default columns, order and widths. */
  const resetColumns = () => {
    setForceGenderCol(false);
    setShown(defaultShown);
    layout.reset(defaultShown);
  };

  // the Columns menu: every field that can be a column (the heading is the column's own where it has one), in groups
  const menu = useMemo(() => {
    const all = columnFields(defs ?? []);
    const fields = menuFields(all, PINNED, (d) => byKey.get(d.key)?.label ?? fieldHeading(d), (d) => shortHeading(d.key));
    return { fields, groups: groupFields(fields), names: new Map(all.map((d) => [d.key, d.label] as const)) };
  }, [defs, byKey]);
  const sets = useMemo(() => staffSets(selectableFields(defs ?? [])), [defs]);
  const clickSet = (set: ColumnSet) => {
    const next = toggleSet(shown, set);
    setShown(next);
    for (const k of next) if (!shown.includes(k)) layout.add(k);
  };
  const labelOf = useCallback((k: string) => byKey.get(k), [byKey]);

  const notShown = useMemo(() => menu.fields.filter((f) => !visibleShown.includes(f.key)), [menu, visibleShown]);
  const addAfterHeader = (key: string, afterKey: string) => {
    if (key === "female" && gender !== "both") setForceGenderCol(true);
    if (!shown.includes(key)) setShown([...shown, key]);
    layout.addAfter(key, afterKey);
  };

  // saved views: the filters, sort and columns kept together under a name
  const current = useMemo(() => viewDef(filters, sorts, shown, layout.order), [filters, sorts, shown, layout.order]);
  const views = useSavedViews("staff", current, STAFF_DEFAULT_SORT, (def) => {
    setFilters(def.filters);
    setSorts(sortsOf(def).length > 0 ? sortsOf(def) : [STAFF_DEFAULT_SORT]);
    const cols = applyColumns(def.columns, layout.order, new Set(byKey.keys()));
    if (cols) {
      setShown(cols.shown);
      layout.replaceOrder(cols.order);
    }
  });

  const openIndex = rows.findIndex((r) => r.uid === openUid);
  /** The profile arrows: the next row, or the first / last row of the next / previous page. */
  const stepFor = (delta: -1 | 1) => (settled && pendingOpen === null ? stepProfile(delta, openIndex, rows.length, pageNo, pages) : null);
  const rowNav = useMemo(() => ({ openRow: (uid: number) => { setPlace(null); setOpenUid(uid); }, openPlace: setPlace }), []);
  const flip = (delta: -1 | 1) => {
    const s = stepFor(delta);
    if (!s) return;
    if (s.kind === "row") setOpenUid(rows[s.index].uid);
    else {
      setPendingOpen(s.open);
      setPageNo(s.page);
    }
  };
  // the page we crossed to has loaded: open its first or last member of staff
  useEffect(() => {
    if (pendingOpen === null || !settled) return;
    const row = pendingOpen === "first" ? rows[0] : rows[rows.length - 1];
    if (row) setOpenUid(row.uid);
    setPendingOpen(null);
  }, [pendingOpen, settled, rows]);

  return (
    <>
      <div className={panelShown ? "list-layout" : "list-layout no-panel"} style={{ "--panel-w": `${widthPx}px` } as CSSProperties}>
        {!panelShown && (
          <button className="panel-rail" onClick={() => showPanel(true)} aria-label={t("lists.showFilters")} title={t("lists.showFilters")}>
            <SlidersIcon />
            <span className="rail-text">{t("lists.filters")}</span>
            {usable.length > 0 && (
              <span className="fp-badge" aria-label={`${usable.length} active`}>
                {usable.length}
              </span>
            )}
          </button>
        )}
        {defs && panelShown && (
          <FilterPanel subject="staff" defs={defs} filters={usable} update={updateFilters} today={today} myClubUid={myClub?.uid ?? null} focus={focus} onHide={() => showPanel(false)} />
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

        <div className={sel.selected.size > 0 ? "list-main selecting" : "list-main"}>
          {defs && (
            <FilterChips
              defs={defs}
              filters={usable}
              onChange={setFilters}
              myClub={myClub}
              offerColumn={(field) => columnOffer(field, shown, menu.fields)}
              onAddColumn={toggleColumn}
              onAddColumns={addColumns}
              onEdit={(field) => {
                showPanel(true);
                setFocus({ field });
              }}
            />
          )}

          {load.state === "error" && (
            <section className="card problem" role="alert">
              <h2>The list could not be read</h2>
              <p>{load.message}</p>
              <button type="button" className="btn" onClick={() => setRetrySeq((n) => n + 1)}>
                Retry
              </button>
            </section>
          )}
          {shortlists.error && sel.selected.size === 0 && (
            <p className="notice-warn" role="alert">
              {shortlists.error}
            </p>
          )}

          <div className={scope?.lead ? "list-meta scoped" : "list-meta"}>
            {scope?.lead}
            {!scope?.hideCount && (
              <>
                <span className="count" aria-live="polite">
                  {fetching || !page ? t("lists.searching") : formatNumber(total)}
                </span>
                <span className="muted">
                  {!fetching && page ? (usable.length > 0 ? t("lists.staffMatch") : t("lists.staffCount")) : ""}
                </span>
              </>
            )}
            <span className="list-spacer">
              <CompareTrayBar />
            </span>
            {selectable && (
              <SelectionBar
                selected={sel.selected}
                total={total}
                manage={!!scope}
                current={scope?.listId ?? null}
                notice={sel.notice}
                onUndo={sel.onUndo}
                nameOf={(uid) => rows.find((r) => r.uid === uid)?.name}
                onSelectAll={async () =>
                  sel.addAll(
                    await collectUids(total, async (offset, limit) =>
                      (await api.listStaff({ filters: withGender([...usable, ...locked], gender), sort: null, then_by: [], offset, limit, columns: [] })).rows.map((r) => r.uid),
                    ),
                  )
                }
                onClear={sel.clear}
                onDone={(text, undo) => {
                  sel.clear();
                  sel.notify(text, undo);
                }}
                onDismiss={sel.dismiss}
              />
            )}
            <div className={selectable && (sel.selected.size > 0 || sel.notice !== null) ? "list-tools hidden" : "list-tools"}>
              <button
                className="btn quiet"
                aria-pressed={density === "compact"}
                onClick={() => {
                  const next = density === "comfortable" ? "compact" : "comfortable";
                  setDensity(next);
                  saveJson(`${store}.density`, next);
                }}
                title={density === "comfortable" ? "Switch to compact rows" : "Switch to comfortable rows"}
              >
                <DensityIcon /> {density === "comfortable" ? t("lists.comfortable") : t("lists.compact")}
              </button>
              <ViewsButton views={views} />
              <ColumnsMenu
                shown={visibleShown}
                order={layout.order}
                labelOf={labelOf}
                fields={menu.fields}
                groups={menu.groups}
                names={menu.names}
                sets={sets}
                onToggle={toggleColumn}
                onClickSet={clickSet}
                onMove={layout.move}
                onReset={resetColumns}
              />
            </div>
          </div>

          {load.state !== "error" && (
          <div
            className={drag.resizing ? "table-card resizing" : drag.dragKey ? "table-card moving" : "table-card"}
            data-card-refresh={tableRefresh}
          >
            <TableScroll stale={fetching && !!page} busy={fetching}>
              <table ref={tableRef} className={density === "compact" ? "list fixed dense" : "list fixed"} style={{ minWidth: tableMin }}>
                <TableHead
                  columns={columns}
                  widths={widths}
                  sorts={sorts}
                  drag={drag}
                  headingOf={headingOf}
                  onSort={sortBy}
                  onSetWidth={layout.setWidth}
                  onMenu={setHeaderMenu}
                  pinnedLead={
                    selectable ? (
                      <SelectAllBox
                        state={pageState(sel.selected, rows.map((r) => r.uid))}
                        disabled={rows.length === 0}
                        onToggle={() => (pageState(sel.selected, rows.map((r) => r.uid)) === "all" ? sel.removeAll(rows.map((r) => r.uid)) : sel.addAll(rows.map((r) => r.uid)))}
                      />
                    ) : undefined
                  }
                />
                <RowNavProvider value={rowNav}>
                <tbody data-refresh-fade={tableRefresh} onKeyDown={openUid === null ? rowArrowKeys : undefined}>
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
                  {rows.map((r) => (
                    <tr key={r.uid} className={r.uid === openUid ? "selected" : undefined}>
                      {columns.map((c) => (
                        <td
                          key={c.key}
                          className={`${c.numeric ? "num" : ""}${c.key === PINNED ? " pin" : ""}${drag.dragKey === c.key ? " dim" : ""}`.trim() || undefined}                        >
                          {selectable && c.key === PINNED && (
                            <input
                              type="checkbox"
                              className="row-check"
                              checked={sel.selected.has(r.uid)}
                              onChange={() => sel.toggle(r.uid)}
                              onClick={(e) => e.stopPropagation()}
                              aria-label={`Select ${r.name}`}
                            />
                          )}
                          {c.cell(r)}
                        </td>
                      ))}
                      <td className="filler" aria-hidden="true" />
                    </tr>
                  ))}
                </tbody>
                </RowNavProvider>
              </table>
              {page && rows.length === 0 && (
                <EmptyList
                  noun="staff"
                  gender={gender}
                  queryKey={JSON.stringify(usable) + lockedKey}
                  countAll={() => api.listStaff({ filters: withGender([...usable, ...locked], "both"), sort: null, then_by: [], offset: 0, limit: 1, columns: [] }).then((p) => p.total)}
                  onShowBoth={() => setGender("both")}
                />
              )}
            </TableScroll>
            <Pager page={pageNo} pages={pages} total={total} size={PAGE_SIZE} busy={fetching} onPage={goToPage} />
          </div>
          )}
        </div>
      </div>

      {headerMenu && (
        <HeaderMenu
          at={headerMenu}
          notShown={notShown}
          names={menu.names}
          labelOf={(k) => byKey.get(k)?.label}
          onAddAfter={addAfterHeader}
          onHide={toggleColumn}
          onReset={resetColumns}
          onClose={closeHeaderMenu}
        />
      )}

      <DropLine drag={drag} />

      {openUid !== null && (
        <Drawer
          title="Staff profile"
          onClose={() => setOpenUid(null)}
          onPrev={stepFor(-1) ? () => flip(-1) : undefined}
          onNext={stepFor(1) ? () => flip(1) : undefined}
        >
          <OpenStaff uid={openUid} place={place} onPlace={setPlace} />
        </Drawer>
      )}
      {openUid === null && place && (
        <Drawer title={place.kind === "club" ? "Club profile" : "National teams"} onClose={() => setPlace(null)}>
          <OpenPlace place={place} />
        </Drawer>
      )}
    </>
  );
}

function OpenStaff({ uid, place, onPlace }: { uid: number; place: Place | null; onPlace: (p: Place | null) => void }) {
  const { dataVersion } = useApp();
  const [profile, setProfile] = useState<StaffProfile | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [retrySeq, setRetrySeq] = useState(0);
  useEffect(() => {
    let cancelled = false;
    setError(null);
    setProfile((prev) => (prev && prev.person.uid === uid ? prev : undefined));
    api
      .staffProfile(uid)
      .then((p) => !cancelled && setProfile(p))
      .catch((e) => !cancelled && setError(message(e)));
    return () => {
      cancelled = true;
    };
  }, [uid, dataVersion, retrySeq]);
  return (
    <>
      {error && (
        <section className="card problem" role="alert">
          <p>{error}</p>
          <button type="button" className="btn" onClick={() => setRetrySeq((n) => n + 1)}>
            Retry
          </button>
        </section>
      )}
      {profile === undefined && !error && <p className="muted">Loading…</p>}
      {profile === null && <p className="muted">This member of staff is no longer in the database.</p>}
      {profile && profile.person.uid === uid && (
        <WithPlaceProfile key={uid} name={profile.person.name} place={place} onPlace={onPlace}>
          <StaffProfileView profile={profile} />
        </WithPlaceProfile>
      )}
    </>
  );
}
