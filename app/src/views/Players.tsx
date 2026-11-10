import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { FieldDef, Filter, Page, PlayerProfile, PlayerRow, Sort } from "../bindings";
import { FilterBuilder } from "../components/FilterBuilder";
import { PlayerProfileView } from "../components/PlayerProfileView";
import { api } from "../lib/api";
import { useApp } from "../lib/context";
import { buildFilters, newRow, type FilterRow } from "../lib/filters";
import { formatDate, formatNumber } from "../lib/format";
import { formatMoney, formatPounds } from "../lib/money";

const PAGE_SIZE = 50;
const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

interface Column {
  key: string;
  label: string;
  numeric?: boolean;
  cell: (p: PlayerRow, fmt: (pounds: number) => string) => string;
}

const COLUMNS: Column[] = [
  { key: "name", label: "Name", cell: (p) => p.name },
  { key: "age", label: "Age", numeric: true, cell: (p) => (p.age == null ? "" : String(p.age)) },
  { key: "nation", label: "Nation", cell: (p) => p.nation_code ?? p.nation ?? "" },
  { key: "club", label: "Club", cell: (p) => p.club ?? "" },
  { key: "division", label: "Division", cell: (p) => p.division ?? "" },
  { key: "best_position", label: "Pos", cell: (p) => p.best_position ?? "" },
  { key: "ca", label: "CA", numeric: true, cell: (p) => String(p.ca) },
  { key: "pa", label: "PA", numeric: true, cell: (p) => String(p.pa) },
  {
    key: "value",
    label: "Value",
    numeric: true,
    cell: (p, fmt) => (p.not_for_sale ? "Not for sale" : p.value == null ? "" : fmt(p.value)),
  },
  { key: "wage", label: "Wage p/w", numeric: true, cell: (p, fmt) => (p.wage == null ? "" : fmt(p.wage)) },
  { key: "expires", label: "Expires", cell: (p) => (p.expires ? formatDate(p.expires) : "") },
];

/** Columns where the biggest first is the useful first click. */
const DESC_FIRST = new Set(["ca", "pa", "value", "wage"]);

type Load = { state: "loading" } | { state: "error"; message: string } | { state: "ready"; page: Page<PlayerRow> };

/** Players of the save: stacked filters, sortable columns, paging, and a profile on click. */
export function Players() {
  const { money, dataVersion } = useApp();
  const [defs, setDefs] = useState<FieldDef[] | null>(null);
  const [rows, setRows] = useState<FilterRow[]>([]);
  const [errors, setErrors] = useState<Map<number, string>>(new Map());
  const [applied, setApplied] = useState<Filter[]>([]);
  const [sort, setSort] = useState<Sort>({ field: "ca", desc: true });
  const [pageNo, setPageNo] = useState(0);
  const [load, setLoad] = useState<Load>({ state: "loading" });
  const [openUid, setOpenUid] = useState<number | null>(null);
  // a new answer is on its way (the old rows stay on screen, dimmed, until it arrives)
  const [fetching, setFetching] = useState(false);
  const nextId = useRef(1);

  const defMap = useMemo(() => new Map((defs ?? []).map((d) => [d.key, d])), [defs]);
  const fmt = useCallback((pounds: number) => formatMoney(pounds, money), [money]);

  useEffect(() => {
    api
      .fieldCatalogue("player")
      .then(setDefs)
      .catch((e) => setLoad({ state: "error", message: message(e) }));
  }, [dataVersion]);

  // the list: whenever what is asked for changes
  useEffect(() => {
    if (!defs) return;
    let cancelled = false;
    setLoad((l) => (l.state === "ready" ? l : { state: "loading" }));
    setFetching(true);
    api
      .listPlayers({ filters: applied, sort, offset: pageNo * PAGE_SIZE, limit: PAGE_SIZE })
      .then((page) => !cancelled && setLoad({ state: "ready", page }))
      .catch((e) => !cancelled && setLoad({ state: "error", message: message(e) }))
      .finally(() => !cancelled && setFetching(false));
    return () => {
      cancelled = true;
    };
  }, [defs, applied, sort, pageNo, dataVersion]);

  const apply = () => {
    const built = buildFilters(rows, defMap, money);
    setErrors(built.errors);
    if (built.errors.size > 0) return;
    setApplied(built.filters);
    setPageNo(0);
  };

  const add = () => {
    const first = defMap.get("ca") ?? defs?.[0];
    if (first) setRows((r) => [...r, newRow(nextId.current++, first)]);
  };

  const sortBy = (key: string) => {
    setSort((s) => (s.field === key ? { field: key, desc: !s.desc } : { field: key, desc: DESC_FIRST.has(key) }));
    setPageNo(0);
  };

  if (openUid !== null) return <OpenPlayer uid={openUid} onBack={() => setOpenUid(null)} />;

  const page = load.state === "ready" ? load.page : null;
  const total = page?.total ?? 0;
  const first = total === 0 ? 0 : pageNo * PAGE_SIZE + 1;
  const last = Math.min(total, (pageNo + 1) * PAGE_SIZE);
  const pages = Math.max(1, Math.ceil(total / PAGE_SIZE));

  return (
    <>
      {defs && (
        <FilterBuilder
          subject="player"
          defs={defs}
          rows={rows}
          errors={errors}
          onChange={setRows}
          onAdd={add}
          onApply={apply}
          onClear={() => {
            setRows([]);
            setErrors(new Map());
            setApplied([]);
            setPageNo(0);
          }}
          busy={fetching}
        />
      )}

      {load.state === "error" && (
        <section className="card problem" role="alert">
          <h2>The list could not be read</h2>
          <p>{load.message}</p>
        </section>
      )}

      <section className="card">
        <div className="list-head">
          <h2>Players</h2>
          <span className="muted" aria-live="polite">
            {fetching || !page
              ? "Searching…"
              : `${formatNumber(first)}–${formatNumber(last)} of ${formatNumber(total)}${applied.length > 0 ? ` · ${applied.length} filter${applied.length === 1 ? "" : "s"}` : ""}`}
          </span>
        </div>
        <div className={fetching ? "table-wrap stale" : "table-wrap"}>
          <table className="list">
            <thead>
              <tr>
                {COLUMNS.map((c) => (
                  <th
                    key={c.key}
                    className={c.numeric ? "num" : undefined}
                    aria-sort={sort.field === c.key ? (sort.desc ? "descending" : "ascending") : "none"}
                  >
                    <button className="th-button" onClick={() => sortBy(c.key)}>
                      {c.label}
                      <span aria-hidden="true">{sort.field === c.key ? (sort.desc ? " ▼" : " ▲") : ""}</span>
                    </button>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {page?.rows.map((p) => (
                <tr key={p.uid}>
                  {COLUMNS.map((c, i) => (
                    <td
                      key={c.key}
                      className={c.numeric ? "num" : undefined}
                      title={c.key === "value" || c.key === "wage" ? storedAs(p, c.key) : undefined}
                    >
                      {i === 0 ? (
                        <button className="link" onClick={() => setOpenUid(p.uid)}>
                          {c.cell(p, fmt)}
                        </button>
                      ) : (
                        c.cell(p, fmt)
                      )}
                    </td>
                  ))}
                </tr>
              ))}
              {page && page.rows.length === 0 && (
                <tr>
                  <td colSpan={COLUMNS.length} className="muted">
                    No players match these filters.
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
        <div className="pager">
          <button className="btn" onClick={() => setPageNo(0)} disabled={pageNo === 0}>
            First
          </button>
          <button className="btn" onClick={() => setPageNo((n) => Math.max(0, n - 1))} disabled={pageNo === 0}>
            Previous
          </button>
          <span className="muted">
            Page {formatNumber(pageNo + 1)} of {formatNumber(pages)}
          </span>
          <button className="btn" onClick={() => setPageNo((n) => n + 1)} disabled={pageNo + 1 >= pages}>
            Next
          </button>
        </div>
      </section>
    </>
  );
}

/** The stored amount in pounds, for the hover text of a money cell. */
function storedAs(p: PlayerRow, key: string): string {
  const v = key === "value" ? p.value : p.wage;
  return v == null ? "" : `Stored by the game as ${formatPounds(v)}`;
}

function OpenPlayer({ uid, onBack }: { uid: number; onBack: () => void }) {
  const { dataVersion } = useApp();
  const [profile, setProfile] = useState<PlayerProfile | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let cancelled = false;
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
      <p>
        <button className="btn" onClick={onBack}>
          ← Back to the list
        </button>
      </p>
      {error && (
        <section className="card problem" role="alert">
          <p>{error}</p>
        </section>
      )}
      {profile === undefined && !error && <p className="muted">Loading…</p>}
      {profile === null && <p className="muted">This player is no longer in the database.</p>}
      {profile && <PlayerProfileView profile={profile} />}
    </>
  );
}
