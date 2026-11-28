import { useEffect, useMemo, useRef, useState } from "react";
import type { FieldDef, Filter, PersonHit, PlaceHit } from "../bindings";
import { suggestFields, tokenize } from "../lib/command";
import { useApp } from "../lib/context";
import { api } from "../lib/api";
import { chipsFor, fieldLabel } from "../lib/filters";
import { GENDERS, type Gender } from "../lib/gender";
import { formatNumber } from "../lib/format";
import { addOpened, addSearch, emptyHistory, historyKey, personMeta, readHistory, type History, type Recent } from "../lib/history";
import { staffJobLabel } from "../lib/jobs";
import { loadJson, saveJson } from "../lib/persist";
import { abilityBand } from "../lib/ratings";
import { ListBadge, ListPhoto } from "./Badge";
import { CloseIcon, HistoryIcon, SearchIcon, TrashIcon } from "./Icons";
import { classify, clubMeta, countText, filterTrouble, nameFilter, SEARCH_CAP, visibleClubs, visibleHits, visiblePlaces, type SearchAsk } from "../lib/search";
import { selectableFields } from "../lib/sheet";
import { useShortlists } from "../lib/shortlists";
import { useDebounced } from "../lib/useDebounced";

/**
 * One box for finding things. Type a name (or #id) and the matching players, staff, clubs and nations are listed;
 * type filters ("pa 150- age -21 pos st") and Enter adds them to the Players list (or, on the Staff or Clubs screen,
 * to that list). `/` or Ctrl+K focuses it.
 */
export function SearchBar({ onRequest, view: screen = "players" }: { onRequest: (r: SearchAsk) => void; view?: string }) {
  const { money, gender, setGender, dataVersion } = useApp();
  const [text, setText] = useState("");
  const [open, setOpen] = useState(false);
  const [defs, setDefs] = useState<FieldDef[]>([]);
  const [hits, setHits] = useState<PersonHit[] | null>(null);
  const [staffHits, setStaffHits] = useState<PersonHit[]>([]);
  const [places, setPlaces] = useState<PlaceHit[]>([]);
  const [active, setActive] = useState(-1);
  const [tried, setTried] = useState(false);
  // what was opened and searched here, kept per save on this computer
  const [saveId, setSaveId] = useState<number | null>(null);
  const [history, setHistory] = useState<History>(emptyHistory);
  const input = useRef<HTMLInputElement>(null);
  const root = useRef<HTMLDivElement>(null);

  // typed filters ("ca 140-") read the field list of the screen being looked at, and go to that list
  const target: "player" | "staff" | "club" = screen === "staff" ? "staff" : screen === "clubs" ? "club" : "player";
  // the field list names each shortlist ("short:january"): read again when one is made, renamed or deleted
  const { lists } = useShortlists();
  const listNames = lists.map((l) => `${l.id}:${l.name}`).join("\n");
  useEffect(() => {
    let cancelled = false;
    api
      .fieldCatalogue(target)
      .then((d) => !cancelled && setDefs(selectableFields(d)))
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [dataVersion, target, listNames]);
  /** Typed filters (and `col` fields) go to the Staff or Clubs list when that is the screen, else to Players. */
  const sendFilters = (filters: Filter[], columns: string[]) =>
    onRequest(
      target === "staff"
        ? { kind: "staffFilters", filters, columns }
        : target === "club"
          ? { kind: "clubFilters", filters, columns }
          : { kind: "filters", filters, columns },
    );

  useEffect(() => {
    api.summary().then((s) => setSaveId(s.summary.latest_scan?.save_id ?? null)).catch(() => {});
  }, [dataVersion]);
  useEffect(() => {
    setHistory(readHistory(loadJson<unknown>(historyKey(saveId), null, (_v): _v is unknown => true)));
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
      setStaffHits([]);
      setPlaces([]);
      return;
    }
    let cancelled = false;
    api.searchPlayers(query).then((h) => !cancelled && setHits(h)).catch(() => !cancelled && setHits([]));
    api.searchStaff(query).then((h) => !cancelled && setStaffHits(h)).catch(() => !cancelled && setStaffHits([]));
    // clubs (to open) and nations (to filter the list by) with that name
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
  // staff, clubs and nations follow the player rows, so the arrow keys walk through them all in that order
  const staffView = useMemo(() => visibleHits(staffHits, gender, "staff"), [staffHits, gender]);
  const staffRows = intent.mode === "name" && !tooShort && view ? staffView.shown : [];
  const named = intent.mode === "name" && !tooShort && !/^\d+$/.test(nameText);
  const clubView = useMemo(() => visibleClubs(places, gender), [places, gender]);
  // a club's ID finds it too; nations are only looked up by name
  const clubRows = intent.mode === "name" && !tooShort ? clubView.shown : [];
  const nationRows = named ? visiblePlaces(places, gender).filter((p) => p.kind === "nation") : [];
  const shownPlaces = [...clubRows, ...nationRows];
  const firstStaff = rows.length;
  const firstClub = firstStaff + staffRows.length;
  const firstNation = firstClub + clubRows.length;
  const itemCount = text.trim() === "" ? history.opened.length + history.searches.length : firstNation + nationRows.length;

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

  const done = () => {
    clear();
    input.current?.blur();
  };
  /** Opens something and puts it at the top of the recent list. */
  const openRecent = (r: Recent) => {
    onRequest(r.kind === "player" ? { kind: "open", uid: r.uid } : { kind: r.kind, uid: r.uid });
    remember((x) => addOpened(x, r));
    done();
  };
  const openPlayer = (h: PersonHit) => openRecent({ kind: "player", uid: h.uid, name: h.name, meta: personMeta(h.age, h.club), ca: h.ca });
  const openStaff = (h: PersonHit) =>
    openRecent({ kind: "staff", uid: h.uid, name: h.name, meta: personMeta(staffJobLabel(h.job_type), h.club), ca: h.ca });
  const openClub = (p: PlaceHit) => openRecent({ kind: "club", uid: p.uid, name: p.name, meta: clubMeta(p), ca: null });
  const openNation = (p: PlaceHit) => openRecent({ kind: "nation", uid: p.uid, name: p.name, meta: "National teams", ca: null });
  const seeAll = () => {
    onRequest({ kind: "filters", filters: [nameFilter(nameText)] });
    remember((x) => addSearch(x, text));
    clear();
    input.current?.blur();
  };
  /** Staff at a club: a filter on the Staff list. */
  const staffAt = (p: PlaceHit) => {
    onRequest({ kind: "staffFilters", filters: [{ field: "club", op: "eq", value: p.name }] });
    done();
  };
  /** Staff of a nation (their nationality): a filter on the Staff list. */
  const staffFrom = (p: PlaceHit) => {
    onRequest({ kind: "staffFilters", filters: [{ field: "nation", op: "eq", value: p.name }] });
    done();
  };
  /** Every member of staff, or every club, whose name matches: the Staff or Clubs list filtered by name. */
  const seeAllStaff = () => {
    onRequest({ kind: "staffFilters", filters: [nameFilter(nameText)] });
    done();
  };
  const seeAllClubs = () => {
    onRequest({ kind: "clubFilters", filters: [nameFilter(nameText)] });
    done();
  };
  /** Players at a club, or of a nation: a filter on the Players list. */
  const filterBy = (p: PlaceHit) => {
    onRequest({ kind: "filters", filters: [{ field: p.kind, op: "eq", value: p.name }] });
    done();
  };
  const addFilters = () => {
    if (intent.mode !== "filter") return;
    sendFilters(intent.parsed.filters, intent.parsed.columns);
    remember((x) => addSearch(x, text));
    clear();
    input.current?.blur();
  };
  /** A recent search again: a line of filters adds them, anything else lists the matching players. */
  const runSearch = (q: string) => {
    const i = classify(q, defs, money);
    if (i.mode === "filter") sendFilters(i.parsed.filters, i.parsed.columns);
    else if (i.mode === "name") onRequest({ kind: "filters", filters: [nameFilter(i.text)] });
    else return;
    remember((x) => addSearch(x, q));
    clear();
    input.current?.blur();
  };
  // with nothing typed, the dropdown lists what was opened recently, then the recent searches
  const emptyBox = text.trim() === "";
  const recentCount = history.opened.length + history.searches.length;
  const pickRecent = (i: number) => {
    if (i < history.opened.length) openRecent(history.opened[i]);
    else if (history.searches[i - history.opened.length]) runSearch(history.searches[i - history.opened.length]);
  };

  /** The row at `i` in the arrow-key order: players, staff, clubs, nations. `alt` (Shift+Enter) lists a club's or a nation's players. */
  const pick = (i: number, alt = false) => {
    if (rows[i]) openPlayer(rows[i]);
    else if (staffRows[i - firstStaff]) openStaff(staffRows[i - firstStaff]);
    else if (clubRows[i - firstClub]) (alt ? filterBy : openClub)(clubRows[i - firstClub]);
    else if (nationRows[i - firstNation]) (alt ? filterBy : openNation)(nationRows[i - firstNation]);
    else return false;
    return true;
  };

  const submit = (alt = false) => {
    setTried(true);
    if (emptyBox) {
      if (active >= 0) pickRecent(active);
    } else if (intent.mode === "filter") addFilters();
    else if (intent.mode === "name") {
      // a result picked with the arrow keys opens; otherwise Enter lists every player that matches
      // (an ID is the exception: it can only mean one person)
      if (active >= 0 && pick(active, alt)) return;
      if (/^\d+$/.test(nameText) && rows.length > 0) openPlayer(rows[0]);
      else if (/^\d+$/.test(nameText) && staffRows.length > 0) openStaff(staffRows[0]);
      else if (/^\d+$/.test(nameText) && clubRows.length > 0) openClub(clubRows[0]);
      else if (!tooShort) seeAll();
    }
  };

  const complete = (d: FieldDef) => {
    const key = d.key.replace(/^(attr|pos|personality)\./, "");
    setText(text.slice(0, text.length - fieldPart.length) + key.toLowerCase() + " ");
    input.current?.focus();
  };

  const showDropdown = open && text.trim() !== "";
  const showRecent = open && emptyBox;
  // what the filter terms typed so far will become, as before (also while the rest is still a name)
  const parsedFilters = intent.mode === "filter" ? intent.parsed.filters : intent.mode === "name" ? intent.parsed?.filters ?? [] : [];
  const preview = chipsFor(parsedFilters, byKey, money);
  // the columns a `col` term will show (only when the whole line reads cleanly: Enter adds them)
  const previewColumns = intent.mode === "filter" ? intent.parsed.columns.map((k) => fieldLabel(byKey.get(k)?.label ?? k)) : [];
  // for an empty result: what is wrong with a filter that was typed, or that the Gender setting hides the matches
  const trouble = filterTrouble(text, defs, intent.mode === "name" ? intent.parsed : null);
  // players the search found that only the Gender setting hides
  const hiddenByGender = gender !== "both" && hits ? visibleHits(hits, "both").total : 0;
  // players found that the Gender setting hides, while others are shown
  const playersHidden = view ? hiddenByGender - view.total : 0;
  const staffHidden = gender !== "both" ? visibleHits(staffHits, "both", "staff").total - staffView.total : 0;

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
          aria-label="Search players, staff and clubs, or type filters"
          aria-expanded={showDropdown || showRecent}
          aria-controls="gsearch-list"
          placeholder="Search players, staff, clubs, or type filters…"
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
            if (e.key === "Enter") submit(e.shiftKey);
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
        {text !== "" && (
          <button
            type="button"
            className="gsearch-x"
            aria-label="Clear the search"
            title="Clear (Esc)"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => {
              clear();
              setOpen(true);
              input.current?.focus();
            }}
          >
            <CloseIcon />
          </button>
        )}
        <kbd className="gsearch-key" aria-hidden="true">
          /
        </kbd>
      </div>

      {showRecent && (
        <div className="gsearch-drop" id="gsearch-list" role="listbox" aria-label={recentCount > 0 ? "Recent" : "Search tips"} onMouseDown={(e) => e.preventDefault()}>
          {recentCount > 0 && (
            <>
              <div className="gsearch-head gsearch-head-row">
                <span className="gsearch-head-label">
                  <HistoryIcon />
                  {history.opened.length > 0 ? "Recently opened" : "Recent searches"}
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
              {history.opened.map((p, i) => (
                <button
                  key={`${p.kind}:${p.uid}`}
                  role="option"
                  aria-selected={i === active}
                  className={i === active ? "gsearch-row active" : "gsearch-row"}
                  onMouseEnter={() => setActive(i)}
                  onClick={() => pickRecent(i)}
                >
                  <span className="gsearch-name">
                    {p.name}
                    {p.kind !== "player" && <span className="gsearch-kind">{p.kind === "staff" ? "Staff" : p.kind === "club" ? "Club" : "Nation"}</span>}
                  </span>
                  <span className="gsearch-meta muted">{p.meta}</span>
                  <span className={p.ca != null ? `gsearch-ca rated ${abilityBand(p.ca)}` : "gsearch-ca"}>{p.ca ?? ""}</span>
                </button>
              ))}
              {history.searches.length > 0 && history.opened.length > 0 && (
                <div className="gsearch-head">
                  <span className="gsearch-head-label">
                    <HistoryIcon />
                    Recent searches
                  </span>
                </div>
              )}
              {history.searches.map((q, j) => {
                const i = history.opened.length + j;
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
            </>
          )}
          <div className={recentCount > 0 ? "gsearch-foot muted small" : "gsearch-foot solo muted small"}>
            Try filters like <code>pa 150- age -21 pos st</code>, a <code>#ID</code>, or <code>col fin,pac</code> · <kbd>Tab</kbd> completes fields
          </div>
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
              <SectionHead
                title="Players"
                see={
                  view && view.total > 0
                    ? { count: countText(view.total, view.capped), what: "players", onClick: seeAll, enter: active < 0 }
                    : undefined
                }
              />
              {tooShort && <p className="gsearch-note muted">Keep typing: a name needs two letters.</p>}
              {!tooShort && !view && <p className="gsearch-note muted">Searching…</p>}
              {!tooShort && view && rows.length === 0 && (
                <div className="gsearch-empty">
                  <p className="gsearch-note">No players match “{nameText}”.</p>
                  {hiddenByGender ? (
                    <p className="gsearch-note muted small">
                      {formatNumber(hiddenByGender)} {hiddenByGender === 1 ? "matches" : "match"} with Gender set to Both (it is set to {GENDERS[gender]}).{" "}
                      <button type="button" className="link-button" onMouseDown={(e) => e.preventDefault()} onClick={() => setGender("both")}>
                        Show both
                      </button>
                    </p>
                  ) : trouble.length > 0 ? (
                    <ul className="cmd-errors shown gsearch-errors" role="alert">
                      {trouble.map((e) => (
                        <li key={e}>{e}</li>
                      ))}
                    </ul>
                  ) : staffRows.length > 0 || shownPlaces.length > 0 ? null : (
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
                    <ListPhoto uid={h.uid} name={h.name} />
                    {h.name}
                  </span>
                  <span className="gsearch-meta muted">
                    <ListBadge kind="club" uid={h.club_uid} name={h.club} />
                    {personMeta(h.age, h.club)}
                  </span>
                  <span className={`gsearch-ca rated ${abilityBand(h.ca)}`}>{h.ca}</span>
                </button>
              ))}
              {rows.length > 0 && playersHidden > 0 && <GenderHint n={playersHidden} more gender={gender} onShowBoth={() => setGender("both")} />}

              {(staffRows.length > 0 || (view && staffHidden > 0)) && (
                <SectionHead
                  title="Staff"
                  sep
                  see={
                    staffRows.length > 0 && staffView.total > staffRows.length
                      ? { count: countText(staffView.total, staffHits.length >= SEARCH_CAP), what: "staff", onClick: seeAllStaff }
                      : undefined
                  }
                />
              )}
              {staffRows.map((h, j) => {
                const i = firstStaff + j;
                return (
                  <button
                    key={`staff:${h.uid}`}
                    role="option"
                    aria-selected={i === active}
                    className={i === active ? "gsearch-row active" : "gsearch-row"}
                    onMouseEnter={() => setActive(i)}
                    onClick={() => openStaff(h)}
                  >
                    <span className="gsearch-name">
                      <ListPhoto uid={h.uid} name={h.name} />
                      {h.name}
                    </span>
                    <span className="gsearch-meta muted">
                      <ListBadge kind="club" uid={h.club_uid} name={h.club} />
                      {personMeta(staffJobLabel(h.job_type), h.club)}
                    </span>
                    <span className={`gsearch-ca rated ${abilityBand(h.ca)}`}>{h.ca}</span>
                  </button>
                );
              })}
              {view && staffHidden > 0 && <GenderHint n={staffHidden} more={staffRows.length > 0} gender={gender} onShowBoth={() => setGender("both")} />}

              {(clubRows.length > 0 || (intent.mode === "name" && !tooShort && clubView.hidden > 0)) && (
                <SectionHead
                  title="Clubs"
                  sep
                  see={
                    clubRows.length > 0 && clubView.total > clubRows.length
                      ? { count: countText(clubView.total, clubView.capped), what: "clubs", onClick: seeAllClubs }
                      : undefined
                  }
                />
              )}
              {clubRows.map((p, j) => {
                const i = firstClub + j;
                return (
                  <div
                    key={`club:${p.uid}`}
                    className={i === active ? "gsearch-row gsearch-split active" : "gsearch-row gsearch-split"}
                    onMouseEnter={() => setActive(i)}
                  >
                    <button role="option" aria-selected={i === active} className="gsearch-split-main" title={p.name} onClick={() => openClub(p)}>
                      <span className="gsearch-name">
                        <ListBadge kind="club" uid={p.uid} name={p.name} />
                        {p.name}
                      </span>
                      <span className="gsearch-meta muted">{clubMeta(p)}</span>
                    </button>
                    <button className="gsearch-side" title={`List the players at ${p.name} (Shift+Enter)`} onClick={() => filterBy(p)}>
                      Players at this club
                    </button>
                    <button className="gsearch-side" title={`List the staff at ${p.name}`} onClick={() => staffAt(p)}>
                      Staff at this club
                    </button>
                  </div>
                );
              })}

              {intent.mode === "name" && !tooShort && clubView.hidden > 0 && (
                <GenderHint n={clubView.hidden} more={clubRows.length > 0} gender={gender} onShowBoth={() => setGender("both")} />
              )}

              {nationRows.length > 0 && <SectionHead title="Nations" sep />}
              {nationRows.map((p, j) => {
                const i = firstNation + j;
                return (
                  <div
                    key={`nation:${p.uid}`}
                    className={i === active ? "gsearch-row gsearch-split active" : "gsearch-row gsearch-split"}
                    onMouseEnter={() => setActive(i)}
                  >
                    <button role="option" aria-selected={i === active} className="gsearch-split-main" title={`Open ${p.name}'s national teams`} onClick={() => openNation(p)}>
                      <span className="gsearch-name">
                        <ListBadge kind="nation" uid={p.uid} name={p.name} />
                        {p.name}
                      </span>
                      <span className="gsearch-meta muted">National teams</span>
                    </button>
                    <button className="gsearch-side" title={`List the players from ${p.name} (Shift+Enter)`} onClick={() => filterBy(p)}>
                      Players from this nation
                    </button>
                    <button className="gsearch-side" title={`List the staff from ${p.name}`} onClick={() => staffFrom(p)}>
                      Staff from this nation
                    </button>
                  </div>
                );
              })}
              {parsedHint(intent.parsed, tried)}
            </>
          )}
          <div className="gsearch-foot muted small">
            Filters: <code>pa 150- age -21 pos st</code> · <code>#ID</code> · <code>col fin,pac</code> · <kbd>Tab</kbd> completes fields
          </div>
        </div>
      )}
    </div>
  );
}

/**
 * A section's heading, with a line above it (`sep`) for every section after the first, and on the right the link
 * that lists every match on that tab. `enter`: Enter does this (nothing is picked with the arrow keys).
 */
function SectionHead({
  title,
  sep,
  see,
}: {
  title: string;
  sep?: boolean;
  see?: { count: string; what: string; onClick: () => void; enter?: boolean };
}) {
  return (
    <div className={sep ? "gsearch-head gsearch-head-row sep" : "gsearch-head gsearch-head-row"}>
      <span className="gsearch-head-label">{title}</span>
      {see && (
        <button type="button" className={see.enter ? "gsearch-see default" : "gsearch-see"} title={`List all ${see.count} matching ${see.what}`} onClick={see.onClick}>
          See all {see.count}
          {see.enter !== undefined && <kbd className="gsearch-enter">Enter</kbd>}
        </button>
      )}
    </div>
  );
}

/** Matches of a section that only the Gender setting hides, with a button to show both. */
function GenderHint({ n, more, gender, onShowBoth }: { n: number; more: boolean; gender: Gender; onShowBoth: () => void }) {
  return (
    <p className="gsearch-note muted small">
      {more ? `${formatNumber(n)} more` : `${formatNumber(n)} ${n === 1 ? "matches" : "match"}`} with Gender set to Both (it is set to{" "}
      {GENDERS[gender]}).{" "}
      <button type="button" className="link-button" onMouseDown={(e) => e.preventDefault()} onClick={onShowBoth}>
        Show both
      </button>
    </p>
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
