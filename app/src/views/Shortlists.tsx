import { useEffect, useMemo, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react";
import type { Filter } from "../bindings";
import { useTranslation } from "../i18n";
import { CompareTrayBar } from "../components/CompareTray";
import { CopiedIcon, CopyIcon, DefaultListIcon, DefaultMarkIcon, NewListIcon, RenameIcon, RowTrashIcon, StarIcon } from "../components/Icons";
import { api } from "../lib/api";
import { copyText } from "../lib/clipboard";
import { useApp } from "../lib/context";
import { formatNumber } from "../lib/format";
import { withGender } from "../lib/gender";
import { loadJson, saveJson } from "../lib/persist";
import { MAX_BULK } from "../lib/selection";
import { ADDED, listKey, listNameProblem, MAX_LIST_NAME, nextShortlistId, NOTE, SHORTLISTED, type ListScope } from "../lib/shortlist";
import type { Shortlist } from "../bindings";
import { useShortlists } from "../lib/shortlists";
import { tabForKey } from "../lib/tabs";
import { useRefreshPulse } from "../lib/useRefreshPulse";
import { Players } from "./Players";
import { Staff } from "./Staff";

type Tab = "players" | "staff";
const TABS: readonly Tab[] = ["players", "staff"];
const isTab = (v: unknown): v is Tab => v === "players" || v === "staff";
const isIdOrNull = (v: unknown): v is number | null => v === null || (typeof v === "number" && Number.isInteger(v));

/** Two columns are added to the usual ones here: when they went on the list, and what you wrote about them. */
const EXTRA_COLUMNS = [ADDED, NOTE];

/**
 * Your shortlists: the save's lists on the left, and on the right the usual Players or Staff table showing who is on
 * the selected list (or on any list). The tables are the ones of the Players and Staff screens, with their own saved
 * filters, sort and columns, and the note as a column.
 */
export function Shortlists() {
  const { t } = useTranslation("screens");
  const sl = useShortlists();
  const [pickedList, setPickedList] = useState<number | null>(() => loadJson("shortlists.selected", null, isIdOrNull));
  const [tab, setTabState] = useState<Tab>(() => loadJson("shortlists.tab", "players", isTab));
  const tabRefs = useRef<Partial<Record<Tab, HTMLButtonElement | null>>>({});

  // a list that was deleted since it was picked: back to "all shortlisted"
  const selected = pickedList !== null && sl.lists.some((l) => l.id === pickedList) ? pickedList : null;
  const list = sl.lists.find((l) => l.id === selected) ?? null;
  const pick = (id: number | null) => {
    setPickedList(id);
    saveJson("shortlists.selected", id);
  };
  const setTab = (t: Tab) => {
    setTabState(t);
    saveJson("shortlists.tab", t);
  };

  // the filter that always applies to the table: on this list, or on any list
  const locked = useMemo<Filter[]>(
    () => [{ field: selected === null ? SHORTLISTED : listKey(selected), op: "eq", value: true }],
    [selected],
  );
  // how many players and staff the table will show for the list (or for all lists), counted as the table counts them,
  // so the Gender setting applies; the tabs carry these numbers
  const { gender, dataVersion } = useApp();
  const [totals, setTotals] = useState<Record<Tab, number | null>>({ players: null, staff: null });
  useEffect(() => {
    let cancelled = false;
    const ask = { sort: null, then_by: [], offset: 0, limit: 1, columns: [] };
    const filters = withGender(locked, gender);
    Promise.all([api.listPlayers({ filters, ...ask }), api.listStaff({ filters, ...ask })])
      .then(([p, s]) => !cancelled && setTotals({ players: p.total, staff: s.total }))
      .catch(() => !cancelled && setTotals({ players: null, staff: null }));
    return () => {
      cancelled = true;
    };
  }, [locked, gender, dataVersion, sl.version]);
  const count = (t: Tab) => totals[t];
  // nobody is on the chosen list (or any list for "All shortlisted") at all, not only hidden by the Gender setting
  const nobody =
    list !== null
      ? (tab === "players" ? list.players : list.staff) === 0
      : sl.totalUnique === 0 || sl.lists.every((l) => (tab === "players" ? l.players : l.staff) === 0);
  const emptyRefresh = useRefreshPulse([selected, tab]);

  const [copied, setCopied] = useState(false);
  const copyTimer = useRef<number | null>(null);
  useEffect(() => () => void (copyTimer.current !== null && window.clearTimeout(copyTimer.current)), []);

  const copyNames = async () => {
    const n = totals[tab] ?? 0;
    if (n <= 0) return;
    const filters = withGender(locked, gender);
    const names: string[] = [];
    const cap = Math.min(n, MAX_BULK);
    while (names.length < cap) {
      const limit = Math.min(500, cap - names.length);
      const q = { filters, sort: null, then_by: [], offset: names.length, limit, columns: [] };
      const page = tab === "players" ? await api.listPlayers(q) : await api.listStaff(q);
      if (page.rows.length === 0) break;
      for (const r of page.rows) names.push(r.name);
    }
    if (names.length > 0 && (await copyText(names.join("\n")))) {
      setCopied(true);
      if (copyTimer.current !== null) window.clearTimeout(copyTimer.current);
      copyTimer.current = window.setTimeout(() => setCopied(false), 1500);
    }
  };

  // the tabs (left) and the list's name (centre): they go in the table's count row, so one row sits above the table's
  // headings; with nobody on the list there is no table, and they stand on a row of their own
  const lead = (
    <>
      <div className="sl-left">
        <div className="card-tabs sl-tabs" role="tablist" aria-label={t("lists.whoToShow")}>
          {TABS.map((item) => {
            const on = item === tab;
            const n = count(item);
            return (
              <button
                key={item}
                ref={(el) => {
                  tabRefs.current[item] = el;
                }}
                role="tab"
                aria-selected={on}
                tabIndex={on ? 0 : -1}
                className={on ? "on" : undefined}
                onClick={() => setTab(item)}
                onKeyDown={(e) => {
                  const next = tabForKey(TABS, item, e.key);
                  if (next) {
                    e.preventDefault();
                    setTab(next);
                    tabRefs.current[next]?.focus();
                  }
                }}
              >
                {item === "players" ? t("shortlists.playersTab") : t("shortlists.staffTab")}
                {n !== null && <span className="tab-count">{formatNumber(n)}</span>}
              </button>
            );
          })}
        </div>
        {list && list.gone > 0 && (
          <span className="muted small" title="They are not in the latest scan, so they are not listed here. They stay on the list.">
            {t("shortlists.leftGame", { count: list.gone })}
          </span>
        )}
      </div>
      <ListTitle
        key={list?.id ?? "all"}
        list={list}
        canCopy={(totals[tab] ?? 0) > 0}
        copied={copied}
        onCopy={() => void copyNames()}
      />
    </>
  );
  const scoped = { locked, extraColumns: EXTRA_COLUMNS, lead, hideCount: true, selectable: true, listId: selected };
  const playersScope: ListScope = { store: "shortlist.players", ...scoped };
  const staffScope: ListScope = { store: "shortlist.staff", ...scoped };

  return (
    <div className="sl-layout">
      <ListsPanel selected={selected} onPick={pick} />
      <div className="sl-main">
        {nobody ? (
          <>
            <div className="sl-head">
              {lead}
              <span className="list-spacer">
                <CompareTrayBar />
              </span>
            </div>
            <div className="sl-empty" data-refresh={emptyRefresh}>
              {list ? (
                <>
                  <p>
                    No {tab === "players" ? "players" : "staff"} on <strong>{list.name}</strong> yet.
                  </p>
                  <p className="muted">
                    Right-click the <StarIcon size={14} /> beside a name (or left-click for your default list), or press S in a profile, then choose this list.
                  </p>
                </>
              ) : (
                <>
                  <p>No shortlisted {tab === "players" ? "players" : "staff"} yet.</p>
                  <p className="muted">
                    Click the <StarIcon size={14} /> beside a name, or press S in a profile, to add someone to your shortlists.
                  </p>
                </>
              )}
            </div>
          </>
        ) : tab === "players" ? (
          <Players request={null} scope={playersScope} />
        ) : (
          <Staff scope={staffScope} />
        )}
      </div>
    </div>
  );
}

/**
 * The list's name above the table, with a pencil beside it: click the pencil (only the pencil) to rename the list in
 * place: Enter or leaving the box saves, Escape cancels.
 * "All shortlisted" is not a list, so it is only a heading.
 */
function ListTitle({
  list,
  canCopy,
  copied,
  onCopy,
}: {
  list: Shortlist | null;
  canCopy: boolean;
  copied: boolean;
  onCopy: () => void;
}) {
  const sl = useShortlists();
  const [text, setText] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const cancelled = useRef(false);

  const copyBtn = canCopy && (
    <button
      type="button"
      className={copied ? "btn quiet icon sl-title-edit copy-btn copied" : "btn quiet icon sl-title-edit copy-btn"}
      title={copied ? "Copied names to clipboard" : "Copy names to clipboard"}
      aria-label={copied ? "Copied names to clipboard" : "Copy names to clipboard"}
      onClick={onCopy}
    >
      {copied ? <CopiedIcon /> : <CopyIcon />}
    </button>
  );

  if (!list) {
    return (
      <h2 className="sl-title">
        <StarIcon filled size={18} /> All shortlisted
        {copyBtn}
      </h2>
    );
  }
  const close = () => {
    setText(null);
    setProblem(null);
  };
  /** Saves the new name: false if it cannot be used (the reason is shown and the box stays open). */
  const commit = async (value: string): Promise<boolean> => {
    if (value.trim() === list.name) {
      close();
      return true;
    }
    const p = listNameProblem(value, sl.lists, list.id);
    if (p) {
      setProblem(p);
      return false;
    }
    if (await sl.rename(list.id, value.trim())) {
      close();
      return true;
    }
    return false;
  };

  if (text === null) {
    return (
      <h2 className="sl-title">
        <StarIcon filled size={18} /> {list.name}
        <button
          className="btn quiet icon sl-title-edit"
          title="Rename this list"
          aria-label={`Rename ${list.name}`}
          onClick={() => {
            cancelled.current = false;
            setText(list.name);
          }}
        >
          <RenameIcon />
        </button>
        {copyBtn}
      </h2>
    );
  }
  return (
    <h2 className="sl-title editing">
      <StarIcon filled size={18} />
      <input
        autoFocus
        aria-label={`New name for ${list.name}`}
        aria-invalid={problem !== null}
        maxLength={MAX_LIST_NAME}
        value={text}
        onFocus={(e) => e.currentTarget.select()}
        onChange={(e) => {
          setText(e.target.value);
          setProblem(null);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            void commit(e.currentTarget.value);
          } else if (e.key === "Escape") {
            e.stopPropagation();
            cancelled.current = true;
            close();
          }
        }}
        onBlur={(e) => {
          // leaving the box saves a name that works, and drops one that does not
          if (cancelled.current) return;
          void commit(e.currentTarget.value).then((ok) => ok || close());
        }}
      />
      {problem && (
        <span className="sl-title-problem" role="alert">
          {problem}
        </span>
      )}
    </h2>
  );
}

/** The save's lists: pick one, make one, rename or delete one. */
function ListsPanel({ selected, onPick }: { selected: number | null; onPick: (id: number | null) => void }) {
  const sl = useShortlists();
  const [renaming, setRenaming] = useState<{ id: number; text: string } | null>(null);
  const [deleting, setDeleting] = useState<number | null>(null);
  const [adding, setAdding] = useState("");
  const [problem, setProblem] = useState<string | null>(null);
  const rowRefs = useRef<Map<number | null, HTMLButtonElement | null>>(new Map());
  const addInputRef = useRef<HTMLInputElement | null>(null);

  const onNavKeyDown = (e: ReactKeyboardEvent<HTMLElement>) => {
    const t = e.target as HTMLElement | null;
    if (t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable)) return;
    if (renaming !== null || deleting !== null) return;
    if ((e.key === "n" || e.key === "N") && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      addInputRef.current?.focus();
      return;
    }
    const next = nextShortlistId(sl.lists.map((l) => l.id), selected, e.key);
    if (next !== undefined) {
      e.preventDefault();
      onPick(next);
      rowRefs.current.get(next)?.focus();
    }
  };

  const add = async () => {
    const p = listNameProblem(adding, sl.lists);
    if (p) return setProblem(p);
    const id = await sl.create(adding.trim());
    if (id !== null) {
      setAdding("");
      setProblem(null);
      onPick(id);
    }
  };
  const rename = async (value?: string): Promise<boolean> => {
    if (!renaming) return false;
    const next = value ?? renaming.text;
    const current = sl.lists.find((l) => l.id === renaming.id);
    if (current && next.trim() === current.name) {
      setRenaming(null);
      setProblem(null);
      return true;
    }
    const p = listNameProblem(next, sl.lists, renaming.id);
    if (p) {
      setProblem(p);
      return false;
    }
    if (await sl.rename(renaming.id, next.trim())) {
      setRenaming(null);
      setProblem(null);
      return true;
    }
    return false;
  };
  const enter = (run: () => void, cancel: () => void) => (e: ReactKeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      run();
    } else if (e.key === "Escape") {
      e.stopPropagation();
      cancel();
    }
  };

  return (
    <nav className="sl-lists" aria-label="Your shortlists" onKeyDown={onNavKeyDown}>
      <button
        ref={(el) => {
          rowRefs.current.set(null, el);
        }}
        className={selected === null ? "sl-row all on" : "sl-row all"}
        aria-current={selected === null ? "true" : undefined}
        onClick={() => onPick(null)}
      >
        <span className="sl-name">All shortlisted</span>
        <span className="sl-count">{formatNumber(sl.totalUnique)}</span>
      </button>
      <div className="sl-rule" />
      {sl.lists.map((l) => {
        const on = l.id === selected;
        if (renaming?.id === l.id) {
          const cancelRename = () => {
            setRenaming(null);
            setProblem(null);
          };
          return (
            <div
              className="sl-edit"
              key={l.id}
              onBlur={(e) => {
                if (e.currentTarget.contains(e.relatedTarget as Node | null)) return;
                void rename().then((ok) => ok || cancelRename());
              }}
            >
              <input
                autoFocus
                aria-label={`New name for ${l.name}`}
                aria-invalid={problem !== null}
                maxLength={MAX_LIST_NAME}
                value={renaming.text}
                onFocus={(e) => e.currentTarget.select()}
                onChange={(e) => {
                  setRenaming({ id: l.id, text: e.target.value });
                  setProblem(null);
                }}
                onKeyDown={enter(() => void rename(), cancelRename)}
              />
              <button type="button" className="btn" onClick={() => void rename()}>
                Save
              </button>
              <button type="button" className="btn quiet" onClick={cancelRename}>
                Cancel
              </button>
            </div>
          );
        }
        if (deleting === l.id) {
          return (
            <div className="sl-confirm" key={l.id} role="alertdialog" aria-label={`Delete ${l.name}?`}>
              <p>
                Delete <strong>{l.name}</strong>? Nobody is deleted, and notes stay.
              </p>
              <div className="sl-confirm-buttons">
                <button
                  type="button"
                  className="btn bad"
                  onClick={async () => {
                    setDeleting(null);
                    await sl.remove(l.id);
                  }}
                >
                  Delete
                </button>
                <button className="btn quiet" onClick={() => setDeleting(null)}>
                  Keep
                </button>
              </div>
            </div>
          );
        }
        return (
          <div className={on ? "sl-row on" : "sl-row"} key={l.id}>
            <button
              ref={(el) => {
                rowRefs.current.set(l.id, el);
              }}
              className="sl-pick"
              aria-current={on ? "true" : undefined}
              onClick={() => onPick(l.id)}
              title={`${l.name}${l.is_default ? " (the default list: the star adds people here)" : ""}: ${l.players} players, ${l.staff} staff${l.gone > 0 ? `, ${l.gone} left the game` : ""}`}
            >
              <span className="sl-name">{l.name}</span>
            </button>
            {/* the count, and over it (on hover or keyboard focus) the buttons: rename, make default, delete */}
            <div className="sl-slot">
              <span className="sl-count">{formatNumber(l.players + l.staff)}</span>
              <span className="sl-acts">
                <button
                  className="btn quiet icon sl-act"
                  aria-label={`Rename ${l.name}`}
                  title="Rename"
                  onClick={() => {
                    setDeleting(null);
                    setRenaming({ id: l.id, text: l.name });
                    setProblem(null);
                  }}
                >
                  <RenameIcon />
                </button>
                {/* the default list shows its pin in the middle cell (always) and has no delete cell: another list
                    has to become the default first */}
                {l.is_default ? (
                  <>
                    <span className="sl-default" role="img" aria-label="Default list">
                      <DefaultMarkIcon />
                    </span>
                    <span />
                  </>
                ) : (
                  <>
                    <button
                      className="btn quiet icon sl-act"
                      aria-label={`Make ${l.name} the default list`}
                      title="Make this the default list: the star adds people to it"
                      onClick={() => void sl.setDefault(l.id)}
                    >
                      <DefaultListIcon />
                    </button>
                    <button
                      className="btn quiet icon sl-act"
                      aria-label={`Delete ${l.name}`}
                      title="Delete"
                      onClick={() => {
                        setRenaming(null);
                        setProblem(null);
                        setDeleting(l.id);
                      }}
                    >
                      <RowTrashIcon />
                    </button>
                  </>
                )}
              </span>
            </div>
          </div>
        );
      })}
      <div className="sl-rule" />
      <div className="sl-edit">
        <input
          ref={addInputRef}
          aria-label="Name of a new list"
          aria-invalid={renaming === null && problem !== null}
          placeholder="New list… (N)"
          maxLength={MAX_LIST_NAME}
          value={adding}
          onChange={(e) => {
            setAdding(e.target.value);
            setProblem(null);
          }}
          onKeyDown={enter(add, () => setAdding(""))}
        />
        <button className="btn icon" onClick={() => void add()} aria-label="Make the list" title="Make the list">
          <NewListIcon />
        </button>
      </div>
      {(problem ?? sl.error) && (
        <p className="sl-problem" role="alert">
          {problem ?? sl.error}
        </p>
      )}
    </nav>
  );
}
