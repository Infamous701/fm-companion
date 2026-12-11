import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import type { FieldDef, Filter, Page, PlayerProfile, PlayerRow, Sort } from "../bindings";
import { CheckIcon, DensityIcon, SlidersIcon } from "../components/Icons";
import { ViewsButton } from "../components/ViewsMenu";
import { ColumnsMenu } from "../components/ColumnsMenu";
import { HeaderMenu } from "../components/HeaderMenu";
import { DropLine, TableHead, type HeaderMenuAt } from "../components/TableHead";
import { TableScroll } from "../components/TableScroll";
import { Drawer } from "../components/Drawer";
import { FilterChips } from "../components/FilterChips";
import { FilterPanel } from "../components/FilterPanel";
import { PanelResizer } from "../components/PanelResizer";
import { InjuryMark } from "../components/InjuryTag";
import { OpenPlace, WithPlaceProfile } from "../components/ClubProfileView";
import { PlaceLink, RowLink, rowArrowKeys } from "../components/RowLink";
import { RowNavProvider, type Place } from "../lib/rowNav";
import { PlayerProfileView } from "../components/PlayerProfileView";
import { Pager } from "../components/Pager";
import { Rating } from "../components/Rating";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { isFilterList, isInternalField, type MyClub } from "../lib/filters";
import { mergeFilters } from "../lib/command";
import type { PlayersRequest } from "../lib/search";
import { formatDate, formatNumber } from "../lib/format";
import { withGender } from "../lib/gender";
import { WAGE_PERIODS, formatMoney, formatWage } from "../lib/money";
import { insertAfter, PINNED, totalWidth } from "../lib/columns";
import { isWidthOrNull, OVERLAY_BELOW, panelWidth } from "../lib/panelWidth";
import { clampPage, PAGE_SIZE, pageCount, pageForKey, stepProfile } from "../lib/paging";
import { hasOpenModalLayer } from "../lib/useFocusTrap";
import { loadJson, saveJson, subscribeJson } from "../lib/persist";
import { positionGroup } from "../lib/ratings";
import { highPositions, POSITION_KEYS, positionsTitle } from "../lib/positions";
import { useColumnLayout } from "../lib/useColumnLayout";
import { defaultWidthOf, extraKeys, FIELD_HINTS, headingOf as fieldHeading, showValue } from "../lib/fieldColumns";
import { autoTraitColumns } from "../lib/traits";
import { columnFields, selectableFields } from "../lib/sheet";
import { shortHeading } from "../lib/shortNames";
import { SKELETON_ROWS, skeletonWidth } from "../lib/skeleton";
import { clickSort, parseSavedSorts, querySorts, sortsOf, usableSorts } from "../lib/sorting";
import { applyColumns, DEFAULT_SORT, viewDef } from "../lib/views";
import { columnKeysForField, columnOffer, groupFields, menuFields } from "../lib/columnMenu";
import { useColumnDrag } from "../lib/useColumnDrag";
import { useSavedViews } from "../lib/useSavedViews";
import { useRefreshPulse } from "../lib/useRefreshPulse";
import { playerSets, toggleSet, type ColumnSet } from "../lib/columnSets";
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
import { valueKind, valueText, valueTitle } from "../lib/valueEstimate";

const NO_FILTERS: Filter[] = [];

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

interface Column {
  key: string;
  label: string;
  /** A shorter heading for the table (the full `label` is the tooltip and is used everywhere else). */
  short?: string;
  /** Optional description prepended to the column header tooltip. */
  hint?: string;
  numeric?: boolean;
  /** Cells centred (a trait's tick). */
  center?: boolean;
  cell: (p: PlayerRow, fmt: (pounds: number) => string, fmtWage: (weeklyPounds: number) => string) => React.ReactNode;
}

const text = (v: string | null | undefined) => v ?? "";

const COLUMNS: Column[] = [
  {
    key: "name",
    label: "Name",
    cell: (p) => (
      <>
        <CompareButton uid={p.uid} name={p.name} kind="player" />
        <Star uid={p.uid} name={p.name} />
        <ListPhoto uid={p.uid} name={p.name} />
        <RowLink uid={p.uid} className="cell-name">
          {p.name}
        </RowLink>
        <InjuryMark facts={p} />
      </>
    ),
  },
  { key: "age", label: "Age", numeric: true, cell: (p) => (p.age == null ? "" : p.age) },
  // the game's gender flag (the stored field is "is female"; the top-bar Gender setting filters by it)
  { key: "female", label: "Gender", cell: (p) => (p.is_female ? "Female" : "Male") },
  {
    key: "nation",
    label: "Nation",
    cell: (p) => (
      <>
        <ListBadge kind="nation" uid={p.nation_uid} name={p.nation} />
        <PlaceLink kind="nation" uid={p.nation_uid}>
          {text(p.nation ?? p.nation_code)}
        </PlaceLink>
      </>
    ),
  },
  {
    key: "club",
    label: "Club",
    cell: (p) => (
      <>
        <ListBadge kind="club" uid={p.club_uid} name={p.club} />
        <PlaceLink kind="club" uid={p.club_uid}>
          {text(p.club)}
        </PlaceLink>
      </>
    ),
  },
  {
    key: "division",
    label: "Division",
    cell: (p) => (
      <span className="sub">
        <ListBadge kind="competition" uid={p.division ? p.competition_uid : null} name={p.division} />
        {text(p.division)}
      </span>
    ),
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
    cell: (p, fmt) => {
      if (!p.not_for_sale) return p.value == null ? "" : fmt(p.value);
      if (p.value == null) return <span className="nfs">Not for sale</span>;
      // the game gives no value: the last one it gave him, or the app's estimate ("~€210M"; its range in the tooltip)
      const kind = valueKind(p);
      const range = kind === "estimate" ? valueText(kind, p.value, p.ca, fmt) : undefined;
      return (
        <span title={valueTitle(kind, p.value_as_of, fmt(p.value), range)}>
          <span className="nfs">NFS</span> {valueText(kind, p.value, p.ca, fmt, true)}
        </span>
      );
    },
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
export function Players({ request, active = true, scope }: { request: PlayersRequest | null; active?: boolean; scope?: ListScope }) {
  const { money, gender, setGender, dataVersion, listPhotos, listBadges } = useApp();
  // on the Shortlists screen: own saved layout, a list that always applies, and the note column on by default
  const store = scope?.store ?? "players";
  const locked = scope?.locked ?? NO_FILTERS;
  const lockedKey = JSON.stringify(locked);
  const defaultShown = useMemo(() => [...ALL_KEYS, ...(scope?.extraColumns ?? [])], [scope?.extraColumns]);
  const shortlists = useShortlists();
  // the field list names each shortlist (list.<id>): read again when a list is made, renamed or deleted
  const listNames = shortlists.lists.map((l) => `${l.id}:${l.name}`).join("\n");
  const [defs, setDefs] = useState<FieldDef[] | null>(null);
  const [today, setToday] = useState<string>("");
  // the club the save’s manager works for (the "My team" quick filter), from the latest scan
  const [myClub, setMyClub] = useState<MyClub | null>(null);
  const [filters, setFiltersState] = useState<Filter[]>(() => loadJson(`${store}.filters`, [], isFilterList));
  // up to three sorts, the first the main one (what is saved may be the single sort an older version kept)
  const [sorts, setSortsState] = useState<Sort[]>(
    () => parseSavedSorts(loadJson<unknown>(`${store}.sort`, null, (_v): _v is unknown => true)) ?? [DEFAULT_SORT],
  );
  // Gender became a standard column (2026-11-15): a layout saved before then gets it once, after Age
  const [genderNew] = useState(() => !loadJson(`${store}.genderColumn`, false, (v): v is boolean => typeof v === "boolean"));
  const [shown, setShown] = useState<string[]>(() => {
    const saved = loadJson(`${store}.columns`, defaultShown, isKeys);
    const base = genderNew && !saved.includes("female") ? insertAfter(saved, "female", "age") : saved;
    return scope ? withNewExtras(base, scope.extraColumns, loadJson(`${store}.offered`, [], isKeys)) : base;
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
  // tick boxes: on Shortlists and Players tables for bulk shortlist actions
  const selectable = scope ? !!scope.selectable : true;
  const [density, setDensity] = useState<"comfortable" | "compact">(() => loadJson(`${store}.density`, "comfortable", isDensity));
  const [pageNo, setPageNo] = useState(0);
  // after the profile arrow crosses to another page: which row of that page to open once it has loaded
  const [pendingOpen, setPendingOpen] = useState<"first" | "last" | null>(null);
  const [load, setLoad] = useState<Load>({ state: "loading" });
  const [fetching, setFetching] = useState(false);
  const [openUid, setOpenUid] = useState<number | null>(null);
  // a club or nation opened from a row: over the open profile (with a back arrow to it), or in a drawer of its own
  const [place, setPlace] = useState<Place | null>(null);
  useEffect(() => setPlace(null), [openUid]);
  // the menu a right-click on a column heading opens: for which column, and where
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
  const [panelShown, setPanelShown] = useState(() => loadJson(`${store}.panel`, !scope && window.innerWidth >= 1100, (v): v is boolean => typeof v === "boolean"));
  // the field a chip click asked the panel to show (a fresh object each time, so the same field again refocuses)
  const [focus, setFocus] = useState<{ field: string } | null>(null);

  const fmt = useCallback((pounds: number) => formatMoney(pounds, money), [money]);
  const fmtWage = useCallback((weekly: number) => formatWage(weekly, money), [money]);
  /** Column heading: the wage column says which period it shows. */
  const headingOf = (c: Column) => (c.key === "wage" ? `Wage ${WAGE_PERIODS[money.period].suffix}` : c.label);
  // column order and widths (saved), the header being dragged and where it would land, the one being resized
  // a traits filter matching any of several traits shows a yes/no column for each (not saved; see autoTraitColumns)
  const autoCols = useMemo(() => autoTraitColumns(filters, shown), [filters, shown]);
  const withAuto = useMemo(() => (autoCols.length > 0 ? [...shown, ...autoCols] : shown), [shown, autoCols]);
  const allKeys = useMemo(() => [...ALL_KEYS, ...extraKeys(withAuto, BUILT_IN)], [withAuto]);
  const layout = useColumnLayout(allKeys, store);
  // the one-time Gender upgrade: place it after Age in a saved order too, and remember it was done
  useEffect(() => {
    if (!genderNew) return;
    layout.addAfter("female", "age");
    saveJson(`${store}.columns`, shown);
    saveJson(`${store}.genderColumn`, true);
    // once, on the first render after the upgrade
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  const tableRef = useRef<HTMLTableElement>(null);
  // every other field becomes a column made from its definition: the value comes back in the row's `extra`
  const fieldDefs = useMemo(() => new Map(columnFields(defs ?? []).filter((d) => !BUILT_IN.has(d.key)).map((d) => [d.key, d])), [defs]);
  const byKey = useMemo(() => {
    const m = new Map<string, Column>(COLUMNS.map((c) => [c.key, c]));
    for (const d of fieldDefs.values()) {
      m.set(d.key, {
        key: d.key,
        label: fieldHeading(d),
        short: shortHeading(d.key) ?? undefined,
        hint: FIELD_HINTS[d.key],
        numeric: d.kind === "number",
        center: d.key.startsWith("trait."),
        cell: (p) => {
          const v = showValue(d, p.extra[d.key]);
          // a trait column: the app's check icon in the yes pill
          if (v.flag === "yes" && d.key.startsWith("trait.")) {
            return (
              <span className="yn yes yn-icon" role="img" aria-label="Has this trait">
                <CheckIcon />
              </span>
            );
          }
          if (v.flag) return <span className={`yn ${v.flag}`}>{v.text}</span>;
          // a long text (a player's traits) can be read whole by pointing at it
          if (d.kind === "text" && !v.band) return <span title={v.text}>{v.text}</span>;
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
    const keys = extraKeys(withAuto, BUILT_IN);
    if (shown.includes("best_position")) for (const k of POSITION_KEYS) if (!keys.includes(k)) keys.push(k);
    return keys.filter((k) => fieldDefs.has(k)).join(",");
  }, [shown, withAuto, fieldDefs]);
  // Auto-hide the Gender column while the global Gender filter is fixed to Male or Female, unless the user explicitly toggles it on
  const [forceGenderCol, setForceGenderCol] = useState(false);
  useEffect(() => {
    if (gender === "both") setForceGenderCol(false);
  }, [gender]);
  const visibleShown = useMemo(
    () => (gender === "both" || forceGenderCol ? withAuto : withAuto.filter((k) => k !== "female")),
    [withAuto, gender, forceGenderCol],
  );
  const columns = useMemo(
    () =>
      // the automatic trait columns are not in the saved order: they go at the end
      [...layout.order, ...autoCols.filter((k) => !layout.order.includes(k))]
        .filter((k) => k === PINNED || visibleShown.includes(k))
        .flatMap((k) => byKey.get(k) ?? []),
    [layout.order, autoCols, visibleShown, byKey],
  );
  const tableMin = totalWidth(columns.map((c) => c.key), widths);

  const drag = useColumnDrag(
    tableRef,
    layout,
    widths,
    columns.map((c) => c.key),
  );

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
    // a new list from elsewhere (a profile's "Show all", the Squad screen) is what the user wants to see: close the
    // profile drawer in front of it
    if (request.replace) setOpenUid(null);
    // (a line of only `col ...` has no filters: leave the filters, and the page, alone)
    if (request.filters.length > 0) updateFilters((list) => (request.replace ? request.filters : mergeFilters(list, request.filters)));
    // columns to show: queued until the field list is here (the table may have just opened, with nothing loaded)
    if (request.columns && request.columns.length > 0) setPendingColumns((p) => [...p, ...(request.columns ?? [])]);
    // a sort the request asked for (a full ranking: best first by its score)
    if (request.sort) {
      setSortsState([request.sort]);
      saveJson(`${store}.sort`, [request.sort]);
    }
  }, [request, updateFilters, store]);
  useEffect(() => {
    if (!defs || pendingColumns.length === 0) return;
    const wanted = pendingColumns.filter((k) => byKey.has(k));
    setPendingColumns([]);
    if (wanted.length === 0) return;
    const next = [...shown, ...wanted.filter((k) => !shown.includes(k))];
    setShown(next);
    saveJson(`${store}.columns`, next);
    wanted.forEach((k) => layout.add(k));
  }, [defs, pendingColumns, byKey, shown, layout]);
  useEffect(() => saveJson(`${store}.filters`, filters), [filters]);
  // the panel's width: what the user dragged it to, else a width that suits this window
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
  const setSorts = (list: Sort[]) => {
    setSortsState(list);
    saveJson(`${store}.sort`, list);
    setPageNo(0);
    setPendingOpen(null);
  };

  const [retrySeq, setRetrySeq] = useState(0);
  useEffect(() => {
    api.fieldCatalogue("player").then(setDefs).catch((e) => setLoad({ state: "error", message: message(e) }));
  }, [dataVersion, listNames, retrySeq]);
  useEffect(() => {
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
  // a saved sort on a field this build does not have (an older build, or another branch) would only make the list fail
  const sortable = useMemo(
    () => (defs ? usableSorts(sorts, (k) => known.has(k) || BUILT_IN.has(k), DEFAULT_SORT) : sorts),
    [defs, sorts, known],
  );
  // and it is put right where it is kept, so the headings and the saved sort agree
  useEffect(() => {
    if (defs && JSON.stringify(sortable) !== JSON.stringify(sorts)) setSorts(sortable);
  }, [defs, sortable]); // eslint-disable-line react-hooks/exhaustive-deps
  const usable = useMemo(
    () => (defs ? filters.filter((f) => (known.has(f.field) || isInternalField(f.field)) && f.field !== "female") : []),
    [defs, filters, known],
  );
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
      .listPlayers({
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

  const goToPage = (n: number) => setPageNo(clampPage(n, pages));

  /** A click on a heading; with Shift, as another level of the sort (up to three). */
  const sortBy = (key: string, additive: boolean) =>
    setSorts(clickSort(sorts, key, additive, DESC_FIRST.has(key) || fieldDefs.get(key)?.kind === "number"));

  const toggleColumn = (key: string) => {
    if (key === "female" && gender !== "both") {
      if (!visibleShown.includes("female")) {
        setForceGenderCol(true);
        if (!shown.includes("female")) {
          const next = [...shown, "female"];
          setShown(next);
          saveJson(`${store}.columns`, next);
          layout.add("female");
        }
        return;
      }
      setForceGenderCol(false);
      return;
    }
    const next = shown.includes(key) ? shown.filter((k) => k !== key) : [...shown, key];
    setShown(next);
    saveJson(`${store}.columns`, next);
    if (next.includes(key)) layout.add(key);
  };

  // saved views: the filters, sort and columns kept together under a name
  const current = useMemo(() => viewDef(filters, sorts, shown, layout.order), [filters, sorts, shown, layout.order]);
  const views = useSavedViews("player", current, DEFAULT_SORT, (def) => {
    setFilters(def.filters);
    setSorts(sortsOf(def).length > 0 ? sortsOf(def) : [DEFAULT_SORT]);
    const cols = applyColumns(def.columns, layout.order, new Set(byKey.keys()));
    if (cols) {
      setShown(cols.shown);
      saveJson(`${store}.columns`, cols.shown);
      layout.replaceOrder(cols.order);
    }
  });

  // the Columns menu: every field that can be a column (the heading is the column's own where it has one), in
  // groups, or the ones a search finds
  const menu = useMemo(() => {
    const all = columnFields(defs ?? []);
    // the "Condition" group is only morale, which the profile no longer shows: not offered as a column
    const fields = menuFields(all.filter((d) => d.group !== "Condition"), PINNED, (d) => byKey.get(d.key)?.label ?? fieldHeading(d), (d) => shortHeading(d.key));
    return {
      fields,
      groups: groupFields(fields),
      names: new Map(all.map((d) => [d.key, d.label] as const)),
    };
  }, [defs, byKey]);
  const sets = useMemo(() => playerSets(selectableFields(defs ?? [])), [defs]);
  /** A column set was clicked: add all of it, or take all of it away. */
  const clickSet = (set: ColumnSet) => {
    const next = toggleSet(shown, set);
    setShown(next);
    saveJson(`${store}.columns`, next);
    for (const k of next) if (!shown.includes(k)) layout.add(k);
  };
  /** The fields the picker offers: those that are not columns yet. */
  const notShown = useMemo(() => menu.fields.filter((f) => !visibleShown.includes(f.key)), [menu, visibleShown]);
  /** A field picked from a heading's menu: shown, straight after that heading's column. */
  const addAfterHeader = (key: string, afterKey: string) => {
    if (key === "female" && gender !== "both") setForceGenderCol(true);
    const next = shown.includes(key) ? shown : [...shown, key];
    setShown(next);
    saveJson(`${store}.columns`, next);
    layout.addAfter(key, afterKey);
  };
  /** Back to the default columns, order and widths. */
  const resetColumns = () => {
    setForceGenderCol(false);
    setShown(defaultShown);
    saveJson(`${store}.columns`, defaultShown);
    layout.reset(defaultShown);
  };
  const labelOf = useCallback((k: string) => byKey.get(k), [byKey]);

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

  // the page we crossed to has loaded: open its first or last player
  useEffect(() => {
    if (pendingOpen === null || !settled) return;
    const row = pendingOpen === "first" ? rows[0] : rows[rows.length - 1];
    if (row) setOpenUid(row.uid);
    setPendingOpen(null);
  }, [pendingOpen, settled, rows]);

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

        <div className={sel.selected.size > 0 ? "list-main selecting" : "list-main"}>
          {defs && (
            <>
              <FilterChips
                defs={defs}
                filters={usable}
                onChange={setFilters}
                offerColumn={(field) => columnOffer(field, withAuto, menu.fields)}
                myClub={myClub}
                onAddColumn={(field) => {
                  const keys = columnKeysForField(field, menu.fields);
                  if (keys.length <= 1) toggleColumn(keys[0] ?? field);
                  else {
                    const add = keys.filter((k) => !shown.includes(k));
                    if (add.length === 0) return;
                    const next = [...shown, ...add];
                    setShown(next);
                    saveJson(`${store}.columns`, next);
                    add.forEach((k) => layout.add(k));
                  }
                }}
                onAddColumns={(fields) => {
                  const expanded = [...new Set(fields.flatMap((f) => columnKeysForField(f, menu.fields)))];
                  const add = expanded.filter((k) => !shown.includes(k));
                  if (add.length === 0) return;
                  const next = [...shown, ...add];
                  setShown(next);
                  saveJson(`${store}.columns`, next);
                  add.forEach((k) => layout.add(k));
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
              {fetching || !page ? "Searching…" : formatNumber(total)}
            </span>
            <span className="muted">
              {!fetching && page ? `player${total === 1 ? "" : "s"}${usable.length > 0 ? (total === 1 ? " matches" : " match") : ""}` : ""}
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
                  (await api.listPlayers({ filters: withGender([...usable, ...locked], gender), sort: null, then_by: [], offset, limit, columns: [] })).rows.map((r) => r.uid),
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
            <DensityIcon /> {density === "comfortable" ? "Comfortable" : "Compact"}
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
              headingOf={(c) => headingOf(c as Column)}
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
              {/* before the first page has arrived: grey rows where the players will be */}
              {load.state === "loading" &&
                Array.from({ length: SKELETON_ROWS }, (_, r) => (
                  <tr key={`skeleton-${r}`} className="skeleton-row" aria-hidden="true">
                    {columns.map((c, ci) => (
                      <td key={c.key} className={`${c.numeric ? "num" : ""}${c.center ? " ctr" : ""}${c.key === PINNED ? " pin" : ""}`.trim() || undefined}>
                        <span className="skeleton" style={{ width: `${skeletonWidth(r, ci)}%` }} />
                      </td>
                    ))}
                    <td className="filler" />
                  </tr>
                ))}
              {rows.map((p) => (
                <tr key={p.uid} className={p.uid === openUid ? "selected" : undefined}>
                  {columns.map((c) => (
                    <td
                      key={c.key}
                      className={`${c.numeric ? "num" : ""}${c.center ? " ctr" : ""}${c.key === PINNED ? " pin" : ""}${drag.dragKey === c.key ? " dim" : ""}`.trim() || undefined}
                    >
                      {c.key === PINNED ? (
                        // the tick box, star, photo, name and injury cross in one row: only the name shrinks, cut with "…",
                        // so the cross after it still shows
                        <span className="pin-cell">
                          {selectable && (
                            <input
                              type="checkbox"
                              className="row-check"
                              checked={sel.selected.has(p.uid)}
                              onChange={() => sel.toggle(p.uid)}
                              onClick={(e) => e.stopPropagation()}
                              aria-label={`Select ${p.name}`}
                            />
                          )}
                          {c.cell(p, fmt, fmtWage)}
                        </span>
                      ) : (
                        c.cell(p, fmt, fmtWage)
                      )}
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
                noun="players"
                gender={gender}
                queryKey={JSON.stringify(usable) + lockedKey}
                countAll={() => api.listPlayers({ filters: withGender([...usable, ...locked], "both"), sort: null, then_by: [], offset: 0, limit: 1, columns: [] }).then((p) => p.total)}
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
          title="Player profile"
          onClose={() => setOpenUid(null)}
          onPrev={stepFor(-1) ? () => flip(-1) : undefined}
          onNext={stepFor(1) ? () => flip(1) : undefined}
        >
          <OpenPlayer uid={openUid} place={place} onPlace={setPlace} />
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

function OpenPlayer({ uid, place, onPlace }: { uid: number; place: Place | null; onPlace: (p: Place | null) => void }) {
  const { dataVersion } = useApp();
  const [profile, setProfile] = useState<PlayerProfile | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [retrySeq, setRetrySeq] = useState(0);
  useEffect(() => {
    let cancelled = false;
    setError(null);
    setProfile((prev) => (prev && prev.person.uid === uid ? prev : undefined));
    api
      .playerProfile(uid)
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
      {profile === null && <p className="muted">This player is no longer in the database.</p>}
      {profile && profile.person.uid === uid && (
        <WithPlaceProfile key={uid} name={profile.person.name} place={place} onPlace={onPlace}>
          <PlayerProfileView profile={profile} />
        </WithPlaceProfile>
      )}
    </>
  );
}
