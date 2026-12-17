import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import type { FieldDef, Filter, Page, Sort, ClubRow } from "../bindings";
import { useTranslation } from "../i18n";
import { OpenClub, OpenPlace, WithPlaceProfile } from "../components/ClubProfileView";
import { PlaceLink, RowLink, rowArrowKeys } from "../components/RowLink";
import { RowNavProvider, type Place } from "../lib/rowNav";
import { ListBadge } from "../components/Badge";
import { ColumnsMenu } from "../components/ColumnsMenu";
import { CompareTrayBar } from "../components/CompareTray";
import { Drawer } from "../components/Drawer";
import { EmptyList } from "../components/EmptyList";
import { FilterChips } from "../components/FilterChips";
import { FilterPanel } from "../components/FilterPanel";
import { HeaderMenu } from "../components/HeaderMenu";
import { DensityIcon, SlidersIcon } from "../components/Icons";
import { Pager } from "../components/Pager";
import { PanelResizer } from "../components/PanelResizer";
import { Rating, ReputationBar } from "../components/Rating";
import { DropLine, TableHead, type HeaderMenuAt } from "../components/TableHead";
import { TableScroll } from "../components/TableScroll";
import { ViewsButton } from "../components/ViewsMenu";
import { api } from "../lib/api";
import { CLUB_COLUMNS, CLUB_DEFAULT_SORT, DEFAULT_CLUB_SHOWN, isShownList } from "../lib/clubColumns";
import { LEVEL_KIND, levelWord, reputationLevelWord, statusWord } from "../lib/clubLevels";
import { columnOffer, groupFields, menuFields } from "../lib/columnMenu";
import { PINNED, totalWidth } from "../lib/columns";
import { clubSets, toggleSet, type ColumnSet } from "../lib/columnSets";
import { mergeFilters } from "../lib/command";
import { useApp } from "../lib/context";
import { defaultWidthOf, extraKeys, headingOf as fieldHeading, showValue } from "../lib/fieldColumns";
import { isFilterList } from "../lib/filters";
import { formatNumber } from "../lib/format";
import { withGender } from "../lib/gender";
import { formatMoney, type MoneySetting } from "../lib/money";
import { isWidthOrNull, OVERLAY_BELOW, panelWidth } from "../lib/panelWidth";
import { PAGE_SIZE, clampPage, pageCount, pageForKey, stepProfile } from "../lib/paging";
import { hasOpenModalLayer } from "../lib/useFocusTrap";
import { loadJson, saveJson, subscribeJson } from "../lib/persist";
import type { OpenRequest } from "../lib/search";
import { columnFields } from "../lib/sheet";
import { SKELETON_ROWS, skeletonWidth } from "../lib/skeleton";
import { clickSort, parseSavedSorts, querySorts, sortsOf, usableSorts } from "../lib/sorting";
import { useColumnDrag } from "../lib/useColumnDrag";
import { useColumnLayout } from "../lib/useColumnLayout";
import { useSavedViews } from "../lib/useSavedViews";
import { useRefreshPulse } from "../lib/useRefreshPulse";
import { applyColumns, viewDef } from "../lib/views";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** Local storage keys start with this (the shown columns, order, widths, filters, sort, panel, row height). */
const STORE = "clubs";

interface Column {
  key: string;
  label: string;
  numeric?: boolean;
  cell: (r: ClubRow) => ReactNode;
}

/** The standard columns' cells (any other club field comes from the field list, with its value in the row's `extra`). */
function builtInCell(key: string, money: MoneySetting): (r: ClubRow) => ReactNode {
  switch (key) {
    case "name":
      return (r) => (
        <>
          <ListBadge kind="club" uid={r.uid} name={r.name} />
          <RowLink uid={r.uid} className="cell-name">
            {r.name}
          </RowLink>
        </>
      );
    case "division":
      return (r) => (
        <span className="sub">
          <ListBadge kind="competition" uid={r.division ? r.competition_uid : null} name={r.division} />
          {r.division ?? ""}
        </span>
      );
    case "reputation":
      return (r) => (r.reputation == null ? "" : <ReputationBar n={r.reputation} />);
    case "first_team_players":
      return (r) => formatNumber(r.first_team_players);
    case "first_team_avg_ca":
      return (r) => (r.first_team_avg_ca == null ? "" : <Rating n={Math.round(r.first_team_avg_ca)} />);
    case "first_team_avg_pa":
      return (r) => (r.first_team_avg_pa == null ? "" : <Rating n={Math.round(r.first_team_avg_pa)} />);
    case "first_team_avg_age":
      return (r) => (r.first_team_avg_age == null ? "" : r.first_team_avg_age.toFixed(1));
    case "head_coach":
      return (r) => r.head_coach ?? "";
    case "captain":
      return (r) => r.captain ?? "";
    case "nation":
      return (r) => (
        <>
          <ListBadge kind="nation" uid={r.nation_uid} name={r.nation} />
          <PlaceLink kind="nation" uid={r.nation_uid}>
            {r.nation ?? r.nation_code ?? ""}
          </PlaceLink>
        </>
      );
    case "reputation_level":
      return (r) => reputationLevelWord(r.reputation_level);
    case "professional_status":
      return (r) => statusWord(r.professional_status);
    case "balance":
      return (r) => (r.balance == null ? "" : formatMoney(r.balance, money));
    case "training_facilities":
    case "youth_facilities":
    case "academy_coaching":
    case "youth_recruitment":
      return (r) => {
        const v = r[key];
        return v == null ? "" : <span title={`${v} of 20`}>{levelWord(LEVEL_KIND[key], v)}</span>;
      };
    default:
      return () => "";
  }
}

const ALL_KEYS = CLUB_COLUMNS.map((c) => c.key);
const BUILT_IN: ReadonlySet<string> = new Set(ALL_KEYS);
/** The standard columns' starting widths (a field added as a column gets one from its kind). */
const CLUB_WIDTHS: Record<string, number> = Object.fromEntries(CLUB_COLUMNS.map((c) => [c.key, c.width]));

/** `pageNo` is the page these rows belong to (the screen may already have moved on to another). */
type Load = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; page: Page<ClubRow>; pageNo: number };

/**
 * The clubs of the save: a filter panel, filter chips, a sortable table and a pager; a row opens the club profile in
 * a side panel. The table works as the players and staff tables do: any club field can be a column (the Columns
 * menu, a heading's right-click menu, the + on a filter chip), columns move and resize, rows can be compact, and
 * filters, sort and columns can be saved as a view.
 */
export function Clubs({ open, onOpened, active = true }: { open?: OpenRequest | null; onOpened?: () => void; active?: boolean } = {}) {
  const { t } = useTranslation("screens");
  const { gender, setGender, dataVersion, money, listBadges } = useApp();
  const [defs, setDefs] = useState<FieldDef[] | null>(null);
  const [filters, setFiltersState] = useState<Filter[]>(() => loadJson(`${STORE}.filters`, [], isFilterList));
  const [sorts, setSortsState] = useState<Sort[]>(
    () => parseSavedSorts(loadJson<unknown>(`${STORE}.sort`, null, (_v): _v is unknown => true)) ?? [CLUB_DEFAULT_SORT],
  );
  const [shown, setShownState] = useState<string[]>(() => loadJson(`${STORE}.columns`, [...DEFAULT_CLUB_SHOWN], isShownList));
  const setShown = (next: string[]) => {
    setShownState(next);
    saveJson(`${STORE}.columns`, next);
  };
  const [pageNo, setPageNo] = useState(0);
  const [load, setLoad] = useState<Load>({ state: "loading" });
  const [fetching, setFetching] = useState(false);
  const [openUid, setOpenUid] = useState<number | null>(null);
  // a nation opened from a row: over the open club (with a back arrow to it), or in a drawer of its own
  const [place, setPlace] = useState<Place | null>(null);
  useEffect(() => setPlace(null), [openUid]);
  // the menu a right-click on a column heading opens
  const [headerMenu, setHeaderMenu] = useState<HeaderMenuAt | null>(null);
  const closeHeaderMenu = useCallback(() => setHeaderMenu(null), []);
  // the screen stays mounted behind the others: close any drawer or menu left open when switching tabs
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
    if (open.filters.length > 0) updateFilters((list) => mergeFilters(list, open.filters));
    if (open.columns && open.columns.length > 0) setPendingColumns((p) => [...p, ...(open.columns ?? [])]);
    onOpened?.();
    // onOpened is a new function on every render; the request is told apart by its nonce
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open?.nonce]);
  // row height, as on the players and staff lists (kept separately)
  const [density, setDensity] = useState<"comfortable" | "compact">(() =>
    loadJson(`${STORE}.density`, "comfortable", (v): v is "comfortable" | "compact" => v === "comfortable" || v === "compact"),
  );
  const [panelShown, setPanelShown] = useState(() => loadJson(`${STORE}.panel`, window.innerWidth >= 1100, (v): v is boolean => typeof v === "boolean"));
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
    saveJson(`${STORE}.panel`, shown);
  };

  const updateFilters = useCallback((fn: (list: Filter[]) => Filter[]) => {
    setFiltersState(fn);
    setPageNo(0);
    setPendingOpen(null);
  }, []);
  const setFilters = (f: Filter[]) => updateFilters(() => f);
  useEffect(() => saveJson(`${STORE}.filters`, filters), [filters]);
  const setSorts = (list: Sort[]) => {
    setSortsState(list);
    saveJson(`${STORE}.sort`, list);
    setPageNo(0);
    setPendingOpen(null);
  };

  const [retrySeq, setRetrySeq] = useState(0);
  useEffect(() => {
    api.fieldCatalogue("club").then(setDefs).catch((e) => setLoad({ state: "error", message: message(e) }));
  }, [dataVersion, retrySeq]);

  // the columns: the standard ones, then every other field made from its definition (its value in the row's `extra`)
  const allKeys = useMemo(() => [...ALL_KEYS, ...extraKeys(shown, BUILT_IN)], [shown]);
  const layout = useColumnLayout(allKeys, STORE);
  const tableRef = useRef<HTMLTableElement>(null);
  const fieldDefs = useMemo(() => new Map(columnFields(defs ?? []).filter((d) => !BUILT_IN.has(d.key)).map((d) => [d.key, d])), [defs]);
  const byKey = useMemo(() => {
    const m = new Map<string, Column>(
      CLUB_COLUMNS.map((c) => [c.key, { key: c.key, label: c.label, numeric: c.numeric, cell: builtInCell(c.key, money) }]),
    );
    for (const d of fieldDefs.values()) {
      m.set(d.key, {
        key: d.key,
        label: fieldHeading(d),
        numeric: d.kind === "number",
        cell: (r) => {
          const v = showValue(d, r.extra[d.key]);
          return v.flag ? <span className={`yn ${v.flag}`}>{v.text}</span> : v.text;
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
    return { ...w, ...CLUB_WIDTHS, ...layout.widths };
  }, [fieldDefs, layout.widths]);
  // the columns to ask the backend for (a saved field that no longer exists would only make the list fail)
  const wantedKey = useMemo(() => extraKeys(shown, BUILT_IN).filter((k) => fieldDefs.has(k)).join(","), [shown, fieldDefs]);
  const columns = useMemo(
    () => layout.order.filter((k) => k === PINNED || shown.includes(k)).flatMap((k) => byKey.get(k) ?? []),
    [layout.order, shown, byKey],
  );
  const tableMin = totalWidth(columns.map((c) => c.key), widths);
  const drag = useColumnDrag(
    tableRef,
    layout,
    widths,
    columns.map((c) => c.key),
  );
  const headingOf = (c: { key: string; label: string }) => c.label;

  // a stored filter on a field that no longer exists would only make the list fail
  const known = useMemo(() => new Set((defs ?? []).map((d) => d.key)), [defs]);
  // a saved sort on a field this build does not have (an older build, or another branch) would only make the list fail
  const sortable = useMemo(
    () => (defs ? usableSorts(sorts, (k) => known.has(k) || BUILT_IN.has(k), CLUB_DEFAULT_SORT) : sorts),
    [defs, sorts, known],
  );
  // and it is put right where it is kept, so the headings and the saved sort agree
  useEffect(() => {
    if (defs && JSON.stringify(sortable) !== JSON.stringify(sorts)) setSorts(sortable);
  }, [defs, sortable]); // eslint-disable-line react-hooks/exhaustive-deps
  const usable = useMemo(() => (defs ? filters.filter((f) => known.has(f.field) && f.field !== "female") : []), [defs, filters, known]);

  useEffect(() => {
    if (!defs) return;
    let cancelled = false;
    setLoad((l) => (l.state === "ready" ? l : { state: "loading" }));
    setFetching(true);
    api
      .listClubs({
        filters: withGender(usable, gender),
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
  }, [defs, usable, gender, sortable, pageNo, dataVersion, wantedKey, retrySeq]);

  const page = load.state === "ready" ? load.page : null;
  const rows = page?.rows ?? [];
  const total = page?.total ?? 0;
  const pages = pageCount(total, PAGE_SIZE);
  const goToPage = (p: number) => setPageNo(clampPage(p, pages));
  // rows that really belong to the page shown (while another loads, the old rows stay on screen)
  const settled = load.state === "ready" && load.pageNo === pageNo && !fetching;
  const columnsKey = columns.map((c) => c.key).join(",");
  const tableRefresh = useRefreshPulse(
    [page, density, money.currency, money.period, listBadges, columnsKey],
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
    setSorts(clickSort(sorts, key, additive, CLUB_COLUMNS.find((c) => c.key === key)?.firstDesc === true || fieldDefs.get(key)?.kind === "number"));

  const toggleColumn = (key: string) => {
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
    setShown([...DEFAULT_CLUB_SHOWN]);
    layout.reset(ALL_KEYS);
  };

  // the Columns menu: every field that can be a column (the heading is the column's own where it has one), in groups
  const menu = useMemo(() => {
    const all = columnFields(defs ?? []);
    const fields = menuFields(all, PINNED, (d) => byKey.get(d.key)?.label ?? fieldHeading(d));
    return { fields, groups: groupFields(fields), names: new Map(all.map((d) => [d.key, d.label] as const)) };
  }, [defs, byKey]);
  const sets = useMemo(() => clubSets(columnFields(defs ?? [])), [defs]);
  const clickSet = (set: ColumnSet) => {
    const next = toggleSet(shown, set);
    setShown(next);
    for (const k of next) if (!shown.includes(k)) layout.add(k);
  };
  const labelOf = useCallback((k: string) => byKey.get(k), [byKey]);

  const notShown = useMemo(() => menu.fields.filter((f) => !shown.includes(f.key)), [menu, shown]);
  const addAfterHeader = (key: string, afterKey: string) => {
    if (!shown.includes(key)) setShown([...shown, key]);
    layout.addAfter(key, afterKey);
  };

  // saved views: the filters, sort and columns kept together under a name
  const current = useMemo(() => viewDef(filters, sorts, shown, layout.order), [filters, sorts, shown, layout.order]);
  const views = useSavedViews("club", current, CLUB_DEFAULT_SORT, (def) => {
    setFilters(def.filters);
    setSorts(sortsOf(def).length > 0 ? sortsOf(def) : [CLUB_DEFAULT_SORT]);
    const cols = applyColumns(def.columns, layout.order, new Set(byKey.keys()));
    if (cols) {
      setShown(cols.shown);
      layout.replaceOrder(cols.order);
    }
  });

  const openIndex = rows.findIndex((r) => r.uid === openUid);
  /** The profile arrows: the next row, or the first / last row of the next / previous page. */
  const stepFor = (delta: -1 | 1) => (settled && pendingOpen === null ? stepProfile(delta, openIndex, rows.length, pageNo, pages) : null);
  // a club named in a row is a row here: it opens as the list's own profile, with the arrows
  const rowNav = useMemo(
    () => ({
      openRow: (uid: number) => { setPlace(null); setOpenUid(uid); },
      openPlace: (p: Place) => (p.kind === "club" ? (setPlace(null), setOpenUid(p.uid)) : setPlace(p)),
    }),
    [],
  );
  const flip = (delta: -1 | 1) => {
    const s = stepFor(delta);
    if (!s) return;
    if (s.kind === "row") setOpenUid(rows[s.index].uid);
    else {
      setPendingOpen(s.open);
      setPageNo(s.page);
    }
  };
  // the page we crossed to has loaded: open its first or last club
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
          <FilterPanel subject="club" defs={defs} filters={usable} update={updateFilters} today="" myClubUid={null} focus={focus} onHide={() => showPanel(false)} />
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
            <FilterChips
              defs={defs}
              filters={usable}
              onChange={setFilters}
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

          <div className="list-meta">
            <span className="count" aria-live="polite">
              {fetching || !page ? t("lists.searching") : formatNumber(total)}
            </span>
            <span className="muted">
              {!fetching && page
                ? usable.length > 0
                  ? t("lists.clubMatch", { count: total })
                  : t("lists.clubCount", { count: total })
                : ""}
            </span>
            <span className="list-spacer">
              <CompareTrayBar />
            </span>
            <div className="list-tools">
              <button
                className="btn quiet"
                aria-pressed={density === "compact"}
                onClick={() => {
                  const next = density === "comfortable" ? "compact" : "comfortable";
                  setDensity(next);
                  saveJson(`${STORE}.density`, next);
                }}
                title={density === "comfortable" ? "Switch to compact rows" : "Switch to comfortable rows"}
              >
                <DensityIcon /> {density === "comfortable" ? t("lists.comfortable") : t("lists.compact")}
              </button>
              <ViewsButton views={views} />
              <ColumnsMenu
                shown={shown}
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
                setsTitle="Column Sets"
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
                  pinnedLead={listBadges ? <span className="badge-slot" aria-hidden="true" /> : undefined}
                  nameLead={false}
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
                          className={`${c.numeric ? "num" : ""}${c.key === PINNED ? " pin" : ""}${drag.dragKey === c.key ? " dim" : ""}`.trim() || undefined}
                        >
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
                  noun="clubs"
                  gender={gender}
                  queryKey={JSON.stringify(usable)}
                  countAll={() => api.listClubs({ filters: withGender(usable, "both"), sort: null, then_by: [], offset: 0, limit: 1, columns: [] }).then((p) => p.total)}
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
          title="Club profile"
          onClose={() => setOpenUid(null)}
          onPrev={stepFor(-1) ? () => flip(-1) : undefined}
          onNext={stepFor(1) ? () => flip(1) : undefined}
        >
          <WithPlaceProfile key={openUid} name={rows.find((r) => r.uid === openUid)?.name ?? "Back"} place={place} onPlace={setPlace}>
            <OpenClub uid={openUid} />
          </WithPlaceProfile>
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
