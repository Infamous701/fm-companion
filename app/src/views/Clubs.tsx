import { useCallback, useEffect, useMemo, useState, type CSSProperties } from "react";
import type { FieldDef, Filter, Page, Sort, ClubRow } from "../bindings";
import { OpenClub } from "../components/ClubProfileView";
import { Drawer } from "../components/Drawer";
import { FilterChips } from "../components/FilterChips";
import { FilterPanel } from "../components/FilterPanel";
import { SlidersIcon, SortDownIcon, SortUpIcon } from "../components/Icons";
import { Pager } from "../components/Pager";
import { PanelResizer } from "../components/PanelResizer";
import { Rating, ReputationBar } from "../components/Rating";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { isFilterList } from "../lib/filters";
import { withGender } from "../lib/gender";
import { formatNumber } from "../lib/format";
import { isWidthOrNull, OVERLAY_BELOW, panelWidth } from "../lib/panelWidth";
import { PAGE_SIZE, clampPage, pageCount, pageForKey } from "../lib/paging";
import { loadJson, saveJson } from "../lib/persist";
import { LOADING_BAR_DELAY, SKELETON_ROWS, skeletonWidth } from "../lib/skeleton";
import { clickSort, parseSavedSorts, querySorts, sortLevel } from "../lib/sorting";
import { CLUB_COLUMNS, CLUB_DEFAULT_SORT, clubTableWidth, type ClubColumn } from "../lib/clubColumns";
import { useDelayedFlag } from "../lib/useDelayedFlag";

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** `pageNo` is the page these rows belong to (the screen may already have moved on to another). */
type Load = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; page: Page<ClubRow>; pageNo: number };

/**
 * The clubs of the save: a filter panel, filter chips, a sortable table with fixed columns and a pager.
 * The same pieces as the staff list; a row opens the club profile in a side panel.
 */
export function Clubs() {
  const { gender, dataVersion } = useApp();
  const [defs, setDefs] = useState<FieldDef[] | null>(null);
  const [filters, setFiltersState] = useState<Filter[]>(() => loadJson("clubs.filters", [], isFilterList));
  const [sorts, setSortsState] = useState<Sort[]>(
    () => parseSavedSorts(loadJson<unknown>("clubs.sort", null, (_v): _v is unknown => true)) ?? [CLUB_DEFAULT_SORT],
  );
  const [pageNo, setPageNo] = useState(0);
  const [load, setLoad] = useState<Load>({ state: "loading" });
  const [fetching, setFetching] = useState(false);
  const slowLoad = useDelayedFlag(fetching, LOADING_BAR_DELAY);
  const [panelShown, setPanelShown] = useState(() => loadJson("clubs.panel", window.innerWidth >= 1100, (v): v is boolean => typeof v === "boolean"));
  const [openUid, setOpenUid] = useState<number | null>(null);
  const [focus, setFocus] = useState<{ field: string } | null>(null);

  // the panel's width is shared with the players list: what the user dragged it to, else one that suits the window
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
    saveJson("clubs.panel", shown);
  };

  const updateFilters = useCallback((fn: (list: Filter[]) => Filter[]) => {
    setFiltersState(fn);
    setPageNo(0);
  }, []);
  const setFilters = (f: Filter[]) => updateFilters(() => f);
  useEffect(() => saveJson("clubs.filters", filters), [filters]);
  const setSorts = (list: Sort[]) => {
    setSortsState(list);
    saveJson("clubs.sort", list);
    setPageNo(0);
  };

  useEffect(() => {
    api.fieldCatalogue("club").then(setDefs).catch((e) => setLoad({ state: "error", message: message(e) }));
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
      .listClubs({ filters: withGender(usable, gender), ...querySorts(sorts), offset: pageNo * PAGE_SIZE, limit: PAGE_SIZE })
      .then((page) => !cancelled && setLoad({ state: "ready", page, pageNo }))
      .catch((e) => !cancelled && setLoad({ state: "error", message: message(e) }))
      .finally(() => !cancelled && setFetching(false));
    return () => {
      cancelled = true;
    };
  }, [defs, usable, gender, sorts, pageNo, dataVersion]);

  const page = load.state === "ready" ? load.page : null;
  const rows = page?.rows ?? [];
  const total = page?.total ?? 0;
  const pages = pageCount(total, PAGE_SIZE);
  const openIndex = rows.findIndex((r) => r.uid === openUid);
  const goToPage = (p: number) => setPageNo(clampPage(p, pages));

  // [ and ] turn the page, Ctrl+Home / Ctrl+End go to the first / last (not while typing, not behind the profile)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (openUid !== null) return;
      const t = e.target as HTMLElement | null;
      if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable)) return;
      const to = pageForKey(e, pageNo, pages);
      if (to === null) return;
      e.preventDefault();
      setPageNo(to);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [pageNo, pages, openUid]);

  const heading = (c: ClubColumn) => c.label;
  const cell = (c: ClubColumn, r: ClubRow) => {
    switch (c.key) {
      case "name":
        return r.name;
      case "division":
        return r.division ?? "";
      case "reputation":
        return r.reputation == null ? "" : <ReputationBar n={r.reputation} />;
      case "first_team_players":
        return r.first_team_players;
      case "first_team_avg_ca":
        return r.first_team_avg_ca == null ? "" : <Rating n={Math.round(r.first_team_avg_ca)} />;
      default:
        return "";
    }
  };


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
            </section>
          )}

          <div className="list-meta">
            <span className="count" aria-live="polite">
              {fetching || !page ? "Searching…" : formatNumber(total)}
            </span>
            <span className="muted">{!fetching && page ? `clubs${usable.length > 0 ? " match" : ""}` : ""}</span>
          </div>

          {slowLoad && <div className="load-bar" role="progressbar" aria-label="Loading clubs" />}
          <div className={fetching && page ? "table-scroll stale" : "table-scroll"} aria-busy={fetching}>
            <table className="list fixed" style={{ minWidth: clubTableWidth() }}>
              <colgroup>
                {CLUB_COLUMNS.map((c) => (
                  <col key={c.key} style={{ width: c.width }} />
                ))}
                <col />
              </colgroup>
              <thead>
                <tr>
                  {CLUB_COLUMNS.map((c) => {
                    const level = sortLevel(sorts, c.key);
                    const mine = level > 0 ? sorts[level - 1] : null;
                    return (
                      <th
                        key={c.key}
                        className={`${c.numeric ? "num" : ""}${c.key === "name" ? " pin" : ""}`.trim() || undefined}
                        aria-sort={mine ? (mine.desc ? "descending" : "ascending") : "none"}
                        data-col={c.key}
                        onClick={(e) => setSorts(clickSort(sorts, c.key, e.shiftKey, c.firstDesc === true))}
                        title="Click to sort, Shift+click to add as another sort"
                      >
                        <button className="th-button">
                          <span className="th-text">{heading(c)}</span>
                          <span className="sort-mark" aria-hidden="true">
                            {mine ? mine.desc ? <SortDownIcon /> : <SortUpIcon /> : null}
                            {mine && sorts.length > 1 && <span className="sort-level">{level}</span>}
                          </span>
                        </button>
                      </th>
                    );
                  })}
                  <th className="filler" aria-hidden="true" />
                </tr>
              </thead>
              <tbody>
                {load.state === "loading" &&
                  Array.from({ length: SKELETON_ROWS }, (_, r) => (
                    <tr key={`skeleton-${r}`} className="skeleton-row" aria-hidden="true">
                      {CLUB_COLUMNS.map((c, ci) => (
                        <td key={c.key} className={`${c.numeric ? "num" : ""}${c.key === "name" ? " pin" : ""}`.trim() || undefined}>
                          <span className="skeleton" style={{ width: `${skeletonWidth(r, ci)}%` }} />
                        </td>
                      ))}
                      <td className="filler" />
                    </tr>
                  ))}
                {rows.map((r, i) => (
                  <tr
                    key={r.uid}
                    className={r.uid === openUid ? "selected" : undefined}
                    style={{ animationDelay: `${Math.min(i, 14) * 18}ms` }}
                    onClick={() => setOpenUid(r.uid)}
                  >
                    {CLUB_COLUMNS.map((c) => (
                      <td key={c.key} className={`${c.numeric ? "num" : ""}${c.key === "name" ? " pin" : ""}`.trim() || undefined}>
                        {cell(c, r)}
                      </td>
                    ))}
                    <td className="filler" aria-hidden="true" />
                  </tr>
                ))}
              </tbody>
            </table>
            {page && rows.length === 0 && <div className="empty">No clubs match these filters.</div>}
          </div>
          <Pager page={pageNo} pages={pages} total={total} size={PAGE_SIZE} busy={fetching} onPage={goToPage} />
        </div>
      </div>

      {openUid !== null && (
        <Drawer
          title="Club profile"
          onClose={() => setOpenUid(null)}
          onPrev={openIndex > 0 ? () => setOpenUid(rows[openIndex - 1].uid) : undefined}
          onNext={openIndex >= 0 && openIndex < rows.length - 1 ? () => setOpenUid(rows[openIndex + 1].uid) : undefined}
        >
          <OpenClub uid={openUid} />
        </Drawer>
      )}
    </>
  );
}
