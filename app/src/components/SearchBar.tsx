import { useEffect, useMemo, useRef, useState } from "react";
import type { FieldDef, PersonHit, PlaceHit } from "../bindings";
import { suggestFields, tokenize } from "../lib/command";
import { useApp } from "../lib/context";
import { api } from "../lib/api";
import { chipsFor, fieldLabel } from "../lib/filters";
import { GENDERS } from "../lib/gender";
import { addPlayer, addSearch, emptyHistory, historyKey, isHistory, type History, type RecentPlayer } from "../lib/history";
import { loadJson, saveJson } from "../lib/persist";
import { HistoryIcon, SearchIcon, TrashIcon } from "./Icons";
import { classify, filterTrouble, nameFilter, visibleHits, type PlayersAsk } from "../lib/search";
import { selectableFields } from "../lib/sheet";
import { useDebounced } from "../lib/useDebounced";

/**
 * One box for finding things. Type a name (or #id) and the matching players are listed; type filters
 * ("pa 150- age -21 pos st") and Enter adds them to the Players list. `/` or Ctrl+K focuses it.
 */
export function SearchBar({ onRequest }: { onRequest: (r: PlayersAsk) => void }) {
  const { money, gender, dataVersion } = useApp();
  const [text, setText] = useState("");
  const [open, setOpen] = useState(false);
  const [defs, setDefs] = useState<FieldDef[]>([]);
  const [hits, setHits] = useState<PersonHit[] | null>(null);
  const [places, setPlaces] = useState<PlaceHit[]>([]);
  const [active, setActive] = useState(-1);
  const [tried, setTried] = useState(false);
  // what was opened and searched here, kept per save on this computer
  const [saveId, setSaveId] = useState<number | null>(null);
  const [history, setHistory] = useState<History>(emptyHistory);
  const input = useRef<HTMLInputElement>(null);
  const root = useRef<HTMLDivElement>(null);

  useEffect(() => {
    api.fieldCatalogue("player").then((d) => setDefs(selectableFields(d))).catch(() => {});
  }, [dataVersion]);

  useEffect(() => {
    api.summary().then((s) => setSaveId(s.summary.latest_scan?.save_id ?? null)).catch(() => {});
  }, [dataVersion]);
  useEffect(() => {
    setHistory(loadJson(historyKey(saveId), emptyHistory(), isHistory));
  }, [saveId]);
  const remember = (fn: (h: History) => History) => {
    setHistory((h) => {
      const next = fn(h);
      saveJson(historyKey(saveId), next);
      return next;
    });
  };

  // `/` (outside a text box) and Ctrl+K focus the search
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement | null;
      const typing = !!t && (t.tagName === "INPUT" || t.tagName === "TEXTAREA" || t.tagName === "SELECT" || t.isContentEditable);
      if ((e.key === "k" && (e.ctrlKey || e.metaKey)) || (e.key === "/" && !typing && !e.ctrlKey && !e.metaKey)) {
        e.preventDefault();
        input.current?.focus();
        input.current?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const intent = useMemo(() => classify(text, defs, money), [text, defs, money]);
  const query = useDebounced(intent.mode === "name" ? intent.text : "", 180);

  // names: look up when typing pauses; a stale answer is ignored
  useEffect(() => {
    if (query === "") {
      setHits(null);
      setPlaces([]);
      return;
    }
    let cancelled = false;
    api.searchPlayers(query).then((h) => !cancelled && setHits(h)).catch(() => !cancelled && setHits([]));
    // clubs and nations with that name: shortcuts to filter the list by them
    api.searchPlaces(query).then((p) => !cancelled && setPlaces(p)).catch(() => !cancelled && setPlaces([]));
    return () => {
      cancelled = true;
    };
  }, [query, dataVersion]);

  const view = useMemo(() => (hits ? visibleHits(hits, gender) : null), [hits, gender]);
  const rows = intent.mode === "name" && view ? view.shown : [];
  const nameText = intent.mode === "name" ? intent.text : "";
  // a name shorter than two characters is not looked up (the database needs two)
  const tooShort = intent.mode === "name" && nameText.length < 2 && !/^\d+$/.test(nameText);
  // club and nation shortcuts follow the player rows, so the arrow keys walk through both
  const placeRows = intent.mode === "name" && !tooShort && !/^\d+$/.test(nameText) ? places : [];
  const itemCount = text.trim() === "" ? history.players.length + history.searches.length : rows.length + placeRows.length;

  // the word being typed, if it looks like the start of a field name: offered for Tab
  const words = tokenize(text);
  const lastWord = /\s$/.test(text) ? "" : words[words.length - 1] ?? "";
  const fieldPart = /^[a-z_]+$/i.test(lastWord) ? lastWord : "";
  const suggestions = fieldPart.length >= 2 ? suggestFields(fieldPart, defs, 6) : [];
  const byKey = useMemo(() => new Map(defs.map((d) => [d.key, d])), [defs]);

  const close = () => {
    setOpen(false);
    setActive(-1);
  };
  const clear = () => {
    setText("");
    setHits(null);
    setPlaces([]);
    setTried(false);
    close();
  };

  const openPlayer = (h: RecentPlayer) => {
    onRequest({ kind: "open", uid: h.uid });
    remember((x) => addPlayer(x, h));
    clear();
    input.current?.blur();
  };
  const seeAll = () => {
    onRequest({ kind: "filters", filters: [nameFilter(nameText)] });
    remember((x) => addSearch(x, text));
    clear();
    input.current?.blur();
  };
  const openPlace = (p: PlaceHit) => {
    onRequest({ kind: "filters", filters: [{ field: p.kind, op: "eq", value: p.name }] });
    clear();
    input.current?.blur();
  };
  const addFilters = () => {
    if (intent.mode !== "filter") return;
    onRequest({ kind: "filters", filters: intent.parsed.filters, columns: intent.parsed.columns });
    remember((x) => addSearch(x, text));
    clear();
    input.current?.blur();
  };
  /** A recent search again: a line of filters adds them, anything else lists the matching players. */
  const runSearch = (q: string) => {
    const i = classify(q, defs, money);
    if (i.mode === "filter") onRequest({ kind: "filters", filters: i.parsed.filters, columns: i.parsed.columns });
    else if (i.mode === "name") onRequest({ kind: "filters", filters: [nameFilter(i.text)] });
    else return;
    remember((x) => addSearch(x, q));
    clear();
    input.current?.blur();
  };
  // with nothing typed, the dropdown lists the recent players, then the recent searches
  const emptyBox = text.trim() === "";
  const recentCount = history.players.length + history.searches.length;
  const pickRecent = (i: number) => {
    if (i < history.players.length) openPlayer(history.players[i]);
    else if (history.searches[i - history.players.length]) runSearch(history.searches[i - history.players.length]);
  };

  const submit = () => {
    setTried(true);
    if (emptyBox) {
      if (active >= 0) pickRecent(active);
    } else if (intent.mode === "filter") addFilters();
    else if (intent.mode === "name") {
      // a result picked with the arrow keys opens; otherwise Enter lists everything that matches
      // (an ID is the exception: it can only mean one person)
      if (active >= 0 && rows[active]) openPlayer(rows[active]);
      else if (active >= rows.length && placeRows[active - rows.length]) openPlace(placeRows[active - rows.length]);
      else if (/^\d+$/.test(nameText) && rows.length > 0) openPlayer(rows[0]);
      else if (!tooShort) seeAll();
    }
  };

  const complete = (d: FieldDef) => {
    const key = d.key.replace(/^(attr|pos|personality)\./, "");
    setText(text.slice(0, text.length - fieldPart.length) + key.toLowerCase() + " ");
    input.current?.focus();
  };

  const showDropdown = open && text.trim() !== "";
  const showRecent = open && emptyBox && recentCount > 0;
  // what the filter terms typed so far will become, as before (also while the rest is still a name)
  const parsedFilters = intent.mode === "filter" ? intent.parsed.filters : intent.mode === "name" ? intent.parsed?.filters ?? [] : [];
  const preview = chipsFor(parsedFilters, byKey, money);
  // the columns a `col` term will show (only when the whole line reads cleanly: Enter adds them)
  const previewColumns = intent.mode === "filter" ? intent.parsed.columns.map((k) => fieldLabel(byKey.get(k)?.label ?? k)) : [];
  // for an empty result: what is wrong with a filter that was typed, or that the Gender setting hides the matches
  const trouble = filterTrouble(text, defs, intent.mode === "name" ? intent.parsed : null);
  const hiddenByGender = gender !== "both" && !!hits && visibleHits(hits, "both").total > 0;

  return (
    <div
      className="gsearch"
      ref={root}
      onBlur={(e) => {
        if (!root.current?.contains(e.relatedTarget as Node | null)) close();
      }}
    >
      <div className="gsearch-box">
        <span className="gsearch-icon" aria-hidden="true">
          <SearchIcon />
        </span>
        <input
          ref={input}
          className="gsearch-input"
          type="text"
          role="combobox"
          aria-label="Search players or type filters"
          aria-expanded={showDropdown}
          aria-controls="gsearch-list"
          placeholder="Search players, or type filters…"
          value={text}
          spellCheck={false}
          autoComplete="off"
          onFocus={() => setOpen(true)}
          onChange={(e) => {
            setText(e.target.value);
            setOpen(true);
            setActive(-1);
            setTried(false);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter") submit();
            else if (e.key === "Escape") {
              if (text === "") input.current?.blur();
              else clear();
            } else if (e.key === "ArrowDown" && itemCount > 0) {
              e.preventDefault();
              setActive((a) => (a + 1) % itemCount);
            } else if (e.key === "ArrowUp" && itemCount > 0) {
              e.preventDefault();
              setActive((a) => (a <= 0 ? itemCount - 1 : a - 1));
            } else if (e.key === "Tab" && suggestions.length > 0 && !e.shiftKey) {
              e.preventDefault();
              complete(suggestions[0]);
            }
          }}
        />
        <kbd className="gsearch-key" aria-hidden="true">
          /
        </kbd>
      </div>

      {showRecent && (
        <div className="gsearch-drop" id="gsearch-list" role="listbox" aria-label="Recent" onMouseDown={(e) => e.preventDefault()}>
          <div className="gsearch-head gsearch-head-row">
            <span className="gsearch-head-label">
              <HistoryIcon />
              {history.players.length > 0 ? "Recently opened" : "Recent searches"}
            </span>
            <button
              className="gsearch-clear"
              onClick={() => {
                remember(() => emptyHistory());
                setActive(-1);
              }}
            >
              <TrashIcon />
              Clear
            </button>
          </div>
          {history.players.map((p, i) => (
            <button
              key={p.uid}
              role="option"
              aria-selected={i === active}
              className={i === active ? "gsearch-row active" : "gsearch-row"}
              onMouseEnter={() => setActive(i)}
              onClick={() => pickRecent(i)}
            >
              <span className="gsearch-name">
                {p.name}
                {p.is_female && <span className="sub"> · W</span>}
              </span>
              <span className="gsearch-meta muted">{[p.age != null ? `${p.age}` : null, p.club].filter(Boolean).join(" · ")}</span>
              <span className="gsearch-ca">{p.ca}</span>
            </button>
          ))}
          {history.searches.length > 0 && history.players.length > 0 && (
            <div className="gsearch-head">
              <span className="gsearch-head-label">
                <HistoryIcon />
                Recent searches
              </span>
            </div>
          )}
          {history.searches.map((q, j) => {
            const i = history.players.length + j;
            return (
              <button
                key={q}
                role="option"
                aria-selected={i === active}
                className={i === active ? "gsearch-row active" : "gsearch-row"}
                onMouseEnter={() => setActive(i)}
                onClick={() => pickRecent(i)}
              >
                <span className="gsearch-name gsearch-query">{q}</span>
              </button>
            );
          })}
        </div>
      )}

      {showDropdown && (
        <div className="gsearch-drop" id="gsearch-list" role="listbox" aria-label="Results" onMouseDown={(e) => e.preventDefault()}>
          {suggestions.length > 0 && (
            <div className="cmd-suggest gsearch-suggest" aria-label="Fields">
              <span className="muted small">Tab:</span>
              {suggestions.map((d) => (
                <button key={d.key} className="cmd-field" onClick={() => complete(d)}>
                  {fieldLabel(d.label)}
                  <span className="muted"> · {d.key.replace(/^(attr|pos|personality)./, "").toLowerCase()}</span>
                </button>
              ))}
            </div>
          )}

          {previewColumns.length > 0 && (
            <div className="cmd-preview gsearch-filter">
              <span className="muted small">Enter shows columns:</span>
              {previewColumns.map((c) => (
                <span key={c} className="cmd-chip">
                  {c}
                </span>
              ))}
            </div>
          )}

          {preview.length > 0 && (
            <div className="cmd-preview gsearch-filter">
              <span className="muted small">{intent.mode === "filter" ? "Enter adds:" : "Filters read so far:"}</span>
              {preview.map((c) => (
                <span key={c.key} className="cmd-chip">
                  {c.text}
                </span>
              ))}
            </div>
          )}

          {intent.mode === "name" && (
            <>
              <div className="gsearch-head">Players</div>
              {tooShort && <p className="gsearch-note muted">Keep typing: a name needs two letters.</p>}
              {!tooShort && !view && <p className="gsearch-note muted">Searching…</p>}
              {!tooShort && view && rows.length === 0 && (
                <div className="gsearch-empty">
                  <p className="gsearch-note">No players match “{nameText}”.</p>
                  {hiddenByGender ? (
                    <p className="gsearch-note muted small">
                      There are matches, but the Gender setting in the top bar is on {GENDERS[gender]}. Switch it to Both to see them.
                    </p>
                  ) : trouble.length > 0 ? (
                    <ul className="cmd-errors shown gsearch-errors" role="alert">
                      {trouble.map((e) => (
                        <li key={e}>{e}</li>
                      ))}
                    </ul>
                  ) : placeRows.length > 0 ? null : (
                    <p className="gsearch-note muted small">
                      Try a surname, a <code>#ID</code>, filters such as <code>pa 150- age -21</code>, or columns
                      such as <code>col fin,dri,pac</code>.
                    </p>
                  )}
                </div>
              )}
              {rows.map((h, i) => (
                <button
                  key={h.uid}
                  role="option"
                  aria-selected={i === active}
                  className={i === active ? "gsearch-row active" : "gsearch-row"}
                  onMouseEnter={() => setActive(i)}
                  onClick={() => openPlayer(h)}
                >
                  <span className="gsearch-name">
                    {h.name}
                    {h.is_female && <span className="sub"> · W</span>}
                  </span>
                  <span className="gsearch-meta muted">
                    {[h.age != null ? `${h.age}` : null, h.club].filter(Boolean).join(" · ")}
                  </span>
                  <span className="gsearch-ca">{h.ca}</span>
                </button>
              ))}
              {placeRows.length > 0 && <div className="gsearch-head">Filter Players by</div>}
              {placeRows.map((p, j) => {
                const i = rows.length + j;
                return (
                  <button
                    key={`${p.kind}:${p.name}`}
                    role="option"
                    aria-selected={i === active}
                    className={i === active ? "gsearch-row active" : "gsearch-row"}
                    onMouseEnter={() => setActive(i)}
                    onClick={() => openPlace(p)}
                  >
                    <span className="gsearch-name">{p.name}</span>
                    <span className="gsearch-meta muted">{p.kind === "club" ? "Club" : "Nation"}</span>
                  </button>
                );
              })}
              {view && view.total > 0 && (
                <button className={active < 0 ? "gsearch-all default" : "gsearch-all"} onClick={seeAll}>
                  See all {view.capped ? `${view.total}+` : view.total} results in Players
                  <span className="muted small"> · Enter</span>
                </button>
              )}
              {parsedHint(intent.parsed, tried)}
            </>
          )}
        </div>
      )}
    </div>
  );
}

/**
 * When a line starts like filters but has something wrong in it, say what, so a mistyped filter is not
 * mistaken for a name that has no matches. Only shown once there are no name results to look at.
 */
function parsedHint(parsed: { errors: string[]; filters: unknown[]; columns: unknown[] } | null, tried: boolean) {
  if (!parsed || parsed.errors.length === 0) return null;
  // a line that did not read as anything is just a name, unless it was a `col` term that went wrong
  const readSomething = parsed.filters.length > 0 || parsed.columns.length > 0 || parsed.errors.some((e) => e.startsWith("Columns:"));
  if (!readSomething) return null;
  return (
    <ul className={tried ? "cmd-errors shown gsearch-errors" : "cmd-errors gsearch-errors"}>
      {parsed.errors.map((e) => (
        <li key={e}>{e}</li>
      ))}
    </ul>
  );
}
