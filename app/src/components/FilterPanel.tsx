import { createContext, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import type { FieldDef, Filter, Subject } from "../bindings";
import { useApp } from "../lib/context";
import { CURRENCIES, WAGE_PERIODS, type MoneySetting } from "../lib/money";
import { buildRoleAnyField, fieldLabel, isMoneyField, parseRoleAnyField, parseValue } from "../lib/filters";
import { HEIGHT_FIELD } from "../lib/height";
import { filterToToggles, LISTING_FIELD, TOGGLE_LABEL, togglesToFilter, type Toggle } from "../lib/listing";
import { filterStages, fitsUnit, inUnit, OUT_FIELD, outBounds, UNIT_LABEL, UNIT_TITLE, switchUnit, unitFor, withUnit, type DurationUnit, INJURY_FIELD, STAGE_LABEL, STAGES, stagesFilter, type InjuryStage } from "../lib/injury";
import { attributeLabel } from "../lib/groups";
import { FIELD_HINTS } from "../lib/fieldColumns";
import { useTranslation } from "../i18n";
import { activeCount, buildSections, clearSection, isOpen, isOpenMap, POSITION_ORDER, QUICK_SECTION, sectionOfField, sectionTitle, STAFF_JOB_FIELD } from "../lib/panel";
import { loadJson, saveJson, subscribeJson } from "../lib/persist";
import { useAnimatedUnmount } from "../lib/useAnimatedUnmount";
import {
  activeContractWindow,
  activeGrowthThreshold,
  activeRisingStaffGap,
  CLUB_QUICK_FILTERS,
  CONTRACT_ENDING_WINDOWS,
  GROWTH_THRESHOLDS,
  isActive,
  isAvailable,
  QUICK_FILTERS,
  RISING_STAFF_GAPS,
  setContractEndingWindow,
  setGrowthThreshold,
  setRisingStaffGap,
  STAFF_QUICK_FILTERS,
  toggleQuick,
  type ContractEndingMonths,
  type GrowthThreshold,
  type RisingStaffGap,
} from "../lib/quick";
import { boundPlaceholder, boundValue, boxText, findFilter, withBound, withOnly, type Bound } from "../lib/sheet";
import { isJobField, JOB_GROUPS, JOB_OPTIONS, jobOptionGroup, jobOrderIndex, jobsOfFilter, jobsToFilter } from "../lib/jobs";
import { STAFF_JOB_DEPARTMENTS, staffJobDepartment } from "../lib/staffJobs";
import { isWordField, pickedWords, WORD_FIELDS, wordsFilter } from "../lib/clubLevels";
import { rolesForPositions } from "../lib/roleGroups";
import { radioGroupKeyDown } from "../lib/tabs";
import { ChevronIcon, CollapseIcon, SlidersIcon } from "./Icons";
import { PositionPitch } from "./PositionPitch";
import { titleCase } from "../lib/titleCase";
import { ClearIcon } from "./Icons";
import { Dropdown, type DropdownOption } from "./Dropdown";
import { SUGGESTED, SuggestList, useSuggestions, withPicked } from "./Suggest";
import { TraitPicker } from "./TraitPicker";
import { searchTraits, TRAITS_FIELD } from "../lib/traits";

type Update = (fn: (filters: Filter[]) => Filter[]) => void;

/** Incremented when Clear all / section clear runs so inputs cancel pending debounces and drop stale drafts/errors. */
const ClearSeqContext = createContext(0);

/** How long typing must pause before a box is applied. */
const APPLY_AFTER_MS = 350;

/** Names the panel shows instead of the catalogue's: the acronyms scouts search by. */
const SHEET_NAMES: Record<string, string> = {
  ca: "Current ability (CA)",
  forecast_ca: "Forecast ability (3Y)",
  forecast_growth: "3Y growth (↗CA)",
  pa: "Potential ability (PA)",
  pa_gap: "PA gap (PA − CA)",
  wage: "Wage",
  preferred_job: "Preferred job",
  job_type: "Current job",
};

/**
 * The filters of a list, beside its results: one collapsible section per category, each with the number
 * of filters active in it. Typing in a box applies it after a short pause; Tab moves on to the next box,
 * so many filters are set without leaving the keyboard. "Jump to a field" narrows the panel to matching
 * fields, opening the sections they are in.
 */
export function FilterPanel({ subject, defs, filters, update, today, myClubUid, focus, onHide }: {
  subject: Subject;
  defs: FieldDef[];
  filters: Filter[];
  update: Update;
  /** The in-game date (yyyy-mm-dd), for the quick filters that look ahead. Empty until known. */
  today: string;
  /** The manager’s club, for the "My team" quick filter; null when it is not known. */
  myClubUid: number | null;
  /** Opens the section of this field and focuses it (from a chip click). A new object each time. */
  focus: { field: string } | null;
  onHide: () => void;
}) {
  const { t } = useTranslation(["screens", "common"]);
  const { money } = useApp();
  const [find, setFind] = useState("");
  const [clearSeq, setClearSeq] = useState(0);
  const [contractMonths, setContractMonths] = useState<ContractEndingMonths>(12);
  const [growthMin, setGrowthMin] = useState<GrowthThreshold>(20);
  const [risingGap, setRisingGap] = useState<RisingStaffGap>(20);
  const bumpClear = () => setClearSeq((n) => n + 1);
  const root = useRef<HTMLElement>(null);
  const sections = useMemo(() => buildSections(defs, subject), [defs, subject]);
  const [remembered, setRemembered] = useState<Record<string, boolean>>(() => loadJson("panel.sections", {}, isOpenMap));
  useEffect(() => subscribeJson("panel.sections", isOpenMap, setRemembered), []);
  const searching = find.trim() !== "";

  const setOpen = (title: string, open: boolean) =>
    setRemembered((r) => {
      const next = { ...r, [title]: open };
      saveJson("panel.sections", next);
      return next;
    });

  const matches = (d: FieldDef) => {
    const t = find.trim().toLowerCase();
    if (t === "") return true;
    if (label(d).toLowerCase().includes(t) || d.key.toLowerCase().includes(t)) return true;
    // the panel's find box reaches a trait by its name
    if (d.key === TRAITS_FIELD) return searchTraits(t).length > 0;
    if (d.key === STAFF_JOB_FIELD) {
      return staffJobDefs.some((sd) => sd.label.toLowerCase().includes(t) || sd.key.toLowerCase().includes(t));
    }
    return false;
  };

  // a chip asked for a field: open its section, then put the cursor in its first box
  useEffect(() => {
    if (!focus) return;
    setFind("");
    const title = sectionOfField(sections, focus.field);
    if (title) setOpen(title, true);
    const sel = `[data-field="${CSS.escape(focus.field === "transfer_listed" || focus.field === "listed_for_loan" ? "listing" : focus.field.startsWith("trait.") ? TRAITS_FIELD : focus.field)}"]`;
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        const el = root.current?.querySelector<HTMLElement>(`${sel} input, ${sel} button`);
        el?.scrollIntoView({ block: "center" });
        el?.focus();
      }),
    );
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [focus]);

  const roleDefs = useMemo(
    () => defs.filter((d) => d.key.startsWith("role.") || d.key.startsWith("role_pa.") || d.key.startsWith("role_forecast.")),
    [defs],
  );
  const staffJobDefs = useMemo(
    () => defs.filter((d) => d.key.startsWith("job.") || d.key.startsWith("job_pa.") || d.key.startsWith("will.")),
    [defs],
  );
  const active = (key: string) => filters.some((f) => f.field === key);
  const quick = { today, myClubUid, money };
  // each quick filter decides its own availability (e.g. Contract ending requires `today`; My team requires `myClubUid`)
  const quickList = subject === "staff" ? STAFF_QUICK_FILTERS : subject === "club" ? CLUB_QUICK_FILTERS : QUICK_FILTERS;
  const quickOn = quickList.filter((q) => isAvailable(q, quick) && isActive(q, quick, filters)).length;

  // In overlay mode (<= 1100px), Escape dismisses the filter drawer if nothing else handled it
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      if (!window.matchMedia("(max-width: 1100px)").matches) return;
      e.preventDefault();
      onHide();
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [onHide]);

  return (
    <ClearSeqContext.Provider value={clearSeq}>
    <div className="fp-scrim" aria-hidden="true" onClick={onHide} />
    <aside className="filter-panel" ref={root} aria-label={t("screens:lists.filters")}>
      <div className="fp-top">
        <h2>
          <SlidersIcon /> {t("screens:lists.filters")}
        </h2>
        {filters.length > 0 && (
          <button
            className="btn quiet fp-clearall clear-btn"
            onClick={() => {
              bumpClear();
              update(() => []);
            }}
          >
            <ClearIcon />
            {t("screens:filterChips.clearAll")}
          </button>
        )}
        <button className="btn quiet icon" onClick={onHide} aria-label={t("screens:lists.filters")} title={t("common:common.close")}>
          <CollapseIcon />
        </button>
      </div>
      <input
        type="search"
        className="fp-find"
        placeholder={t("screens:columnsMenu.searchPlaceholder")}
        aria-label={t("screens:columnsMenu.searchAria")}
        value={find}
        onChange={(e) => setFind(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            root.current
              ?.querySelector<HTMLElement>(
                ".fp-body .sheet-row input:not([type=search]), .fp-body .sheet-row button.dd-trigger, .fp-body .sheet-row button",
              )
              ?.focus();
          }
        }}
      />

      {!searching && quickList.length > 0 && (
        <Section title={QUICK_SECTION} open={isOpen(remembered, QUICK_SECTION)} count={quickOn} onToggle={(o) => setOpen(QUICK_SECTION, o)}>
          <div className="fp-quick" role="group" aria-label="Quick filters">
            {quickList.map((q) => {
              const usable = isAvailable(q, quick);
              const on = usable && isActive(q, quick, filters);
              if (q.id === "high-growth") {
                const activeMin = activeGrowthThreshold(filters);
                return (
                  <span key={q.id} className="fp-quick-pair">
                    <button
                      className="qf"
                      title={usable || !q.unavailable ? q.hint : q.unavailable}
                      aria-pressed={on}
                      disabled={!usable}
                      onClick={() => update((cur) => toggleQuick(q, quick, cur, contractMonths, growthMin))}
                    >
                      {titleCase(q.label)}
                    </button>
                    {activeMin !== null && (
                      <span
                        className="squad-contract-win"
                        role="radiogroup"
                        aria-label="Minimum 3-year growth"
                        onKeyDown={radioGroupKeyDown}
                      >
                        {GROWTH_THRESHOLDS.map((g) => (
                          <button
                            key={g.min}
                            type="button"
                            role="radio"
                            aria-checked={activeMin === g.min}
                            tabIndex={activeMin === g.min ? 0 : -1}
                            onClick={() => {
                              setGrowthMin(g.min);
                              update((cur) => setGrowthThreshold(g.min, cur));
                            }}
                          >
                            {g.label}
                          </button>
                        ))}
                      </span>
                    )}
                  </span>
                );
              }
              if (q.id === "rising-staff") {
                const activeGap = activeRisingStaffGap(filters);
                return (
                  <span key={q.id} className="fp-quick-pair">
                    <button
                      className="qf"
                      title={usable || !q.unavailable ? q.hint : q.unavailable}
                      aria-pressed={on}
                      disabled={!usable}
                      onClick={() => update((cur) => toggleQuick(q, quick, cur, contractMonths, growthMin, risingGap))}
                    >
                      {titleCase(q.label)}
                    </button>
                    {activeGap !== null && (
                      <span
                        className="squad-contract-win"
                        role="radiogroup"
                        aria-label="Minimum PA gap"
                        onKeyDown={radioGroupKeyDown}
                      >
                        {RISING_STAFF_GAPS.map((g) => (
                          <button
                            key={g.min}
                            type="button"
                            role="radio"
                            aria-checked={activeGap === g.min}
                            tabIndex={activeGap === g.min ? 0 : -1}
                            onClick={() => {
                              setRisingGap(g.min);
                              update((cur) => setRisingStaffGap(g.min, cur));
                            }}
                          >
                            {g.label}
                          </button>
                        ))}
                      </span>
                    )}
                  </span>
                );
              }
              if (q.id === "contract-ending") {
                const activeWin = activeContractWindow(quick, filters);
                return (
                  <span key={q.id} className="fp-quick-pair">
                    <button
                      className="qf"
                      title={usable || !q.unavailable ? q.hint : q.unavailable}
                      aria-pressed={on}
                      disabled={!usable}
                      onClick={() => update((cur) => toggleQuick(q, quick, cur, contractMonths))}
                    >
                      {titleCase(q.label)}
                    </button>
                    {activeWin !== null && (
                      <span
                        className="squad-contract-win"
                        role="radiogroup"
                        aria-label="Contract ending within"
                        onKeyDown={radioGroupKeyDown}
                      >
                        {CONTRACT_ENDING_WINDOWS.map((w) => (
                          <button
                            key={w.months}
                            type="button"
                            role="radio"
                            aria-checked={activeWin === w.months}
                            tabIndex={activeWin === w.months ? 0 : -1}
                            onClick={() => {
                              setContractMonths(w.months);
                              update((cur) => setContractEndingWindow(quick, w.months, cur));
                            }}
                          >
                            {w.label}
                          </button>
                        ))}
                      </span>
                    )}
                  </span>
                );
              }
              return (
                <button
                  key={q.id}
                  className="qf"
                  title={usable || !q.unavailable ? q.hint : q.unavailable}
                  aria-pressed={on}
                  disabled={!usable}
                  onClick={() => update(() => toggleQuick(q, quick, filters))}
                >
                  {titleCase(q.label)}
                </button>
              );
            })}
          </div>
        </Section>
      )}

      {sections.map((s) => {
        const shown = s.defs.filter(matches);
        if (shown.length === 0) return null;
        const n = activeCount(s, filters);
        return (
          <Section
            key={s.title}
            title={s.title}
            open={searching || isOpen(remembered, s.title)}
            count={n}
            onToggle={(o) => setOpen(s.title, o)}
            onClear={
              n > 0
                ? () => {
                    bumpClear();
                    update((f) => clearSection(f, s));
                  }
                : undefined
            }
          >
            {shown.map((d) =>
              d.key === STAFF_JOB_FIELD ? (
                <StaffJobSuitability key={d.key} defs={staffJobDefs} filters={filters} update={update} />
              ) : d.key === TRAITS_FIELD ? (
                <TraitPicker key={d.key} filters={filters} update={update} />
              ) : (
                <div className={active(d.key) || (d.key === LISTING_FIELD && (active("transfer_listed") || active("listed_for_loan"))) ? "sheet-row on" : "sheet-row"} key={d.key} data-field={d.key}>
                  <span className="sheet-label" title={tip(d, money)}>
                    {label(d)}
                    {isMoneyField(d.key) && <span className="muted"> ({CURRENCIES[money.currency].symbol}{d.key === "wage" ? ` ${WAGE_PERIODS[money.period].suffix}` : ""}, K/M)</span>}
                  </span>
                  <FieldBoxes subject={subject} def={d} roleDefs={roleDefs} filters={filters} update={update} />
                </div>
              ),
            )}
          </Section>
        );
      })}
      {searching && sections.every((s) => s.defs.filter(matches).length === 0) && <p className="muted small fp-none">No field matches “{find}”.</p>}
    </aside>
    </ClearSeqContext.Provider>
  );
}

/** One collapsible section: a header with its title, the number of active filters, and a clear link. */
function Section({ title, open, count, onToggle, onClear, children }: {
  title: string;
  open: boolean;
  count: number;
  onToggle: (open: boolean) => void;
  onClear?: () => void;
  children: ReactNode;
}) {
  const { t } = useTranslation("common");
  const { mounted, closing } = useAnimatedUnmount(open, 180);
  const shownTitle = sectionTitle(title);
  return (
    <section className={open ? "fp-section open" : "fp-section"}>
      <div className="fp-head">
        <button className="fp-toggle" aria-expanded={open} onClick={() => onToggle(!open)}>
          <ChevronIcon />
          <span className="fp-title">{shownTitle === title ? titleCase(title) : shownTitle}</span>
          {count > 0 && <span className="fp-badge" aria-label={`${count} active`}>{count}</span>}
        </button>
        {onClear && (
          <button className="fp-clear clear-btn" onClick={onClear} aria-label={`Clear ${shownTitle}`}>
            <ClearIcon />
            {t("common.clear").toLowerCase()}
          </button>
        )}
      </div>
      {mounted && (
        <div className={closing ? "fp-collapse closing" : "fp-collapse"}>
          <div className="fp-body">{children}</div>
        </div>
      )}
    </section>
  );
}

/**
 * The hover text of a sheet row. Money boxes are typed in the chosen currency (and, for wages, the chosen
 * period), so the catalogue's "pounds" / "weekly" wording would be wrong; other fields keep their label.
 */
function tip(d: FieldDef, money: MoneySetting): string {
  if (FIELD_HINTS[d.key]) return FIELD_HINTS[d.key];
  if (!isMoneyField(d.key)) return d.label;
  const unverified = /\(unverified\)/.test(d.label) ? " (unverified)" : "";
  const period = d.key === "wage" ? ` ${WAGE_PERIODS[money.period].name.toLowerCase()}` : "";
  return `${fieldLabel(d.label.split(",")[0].replace(/^Weekly /, ""))}${period}, in ${CURRENCIES[money.currency].plural}, e.g. 500K or 5M${unverified}`;
}

/** The name shown in the sheet: FM's attribute names, otherwise the catalogue's label. */
function label(d: FieldDef): string {
  if (SHEET_NAMES[d.key]) return titleCase(SHEET_NAMES[d.key]);
  if (d.key.startsWith("attr.")) return titleCase(attributeLabel(d.key.slice(5)));
  if (d.key.startsWith("role.")) return d.label;
  return titleCase(fieldLabel(d.label));
}

function FieldBoxes({ subject, def, roleDefs, filters, update }: { subject: Subject; def: FieldDef; roleDefs: FieldDef[]; filters: Filter[]; update: Update }): ReactNode {
  if (def.key === "best_position") return <PositionPicker def={def} roleDefs={roleDefs} filters={filters} update={update} />;
  if (def.key === LISTING_FIELD) return <ListingToggles filters={filters} update={update} />;
  if (def.key === INJURY_FIELD) return <InjuryToggles filters={filters} update={update} />;
  if (def.key === OUT_FIELD) return <OutFor def={def} filters={filters} update={update} />;
  if (isJobField(def.key)) return <JobSelect field={def.key} filters={filters} update={update} />;
  if (subject === "club" && isWordField(def.key)) return <WordToggles def={def} filters={filters} update={update} />;
  switch (def.kind) {
    case "number":
    case "date":
      return (
        <span className="sheet-boxes">
          <BoundBox def={def} bound="min" filters={filters} update={update} />
          <span className="muted">–</span>
          <BoundBox def={def} bound="max" filters={filters} update={update} />
        </span>
      );
    case "bool":
      return <YesNo def={def} filters={filters} update={update} />;
    case "text":
      return <TextBox subject={subject} def={def} filters={filters} update={update} />;
  }
}

/** A job filter as a compact themed dropdown (empty = any); a name with several codes matches all of them. */
function JobSelect({ field, filters, update }: { field: "preferred_job" | "job_type"; filters: Filter[]; update: Update }) {
  const current = findFilter(filters, field, ["eq", "in"]);
  const picked = current ? jobsOfFilter(field, current.value) : new Set<string>();
  const value = picked.size === 1 ? [...picked][0] : "";
  const options = useMemo<DropdownOption<string>[]>(() => {
    const out: DropdownOption<string>[] = [{ value: "", label: "Any" }];
    for (const group of JOB_GROUPS) {
      const items = JOB_OPTIONS[field]
        .filter((o) => jobOptionGroup(o.name) === group)
        .sort((a, b) => jobOrderIndex(a.name) - jobOrderIndex(b.name) || a.name.localeCompare(b.name));
      for (const o of items) out.push({ value: o.name, label: o.name, group });
    }
    for (const o of JOB_OPTIONS[field]) {
      if (!jobOptionGroup(o.name)) out.push({ value: o.name, label: o.name });
    }
    return out;
  }, [field]);
  return (
    <Dropdown
      label={field === "job_type" ? "Current job" : "Preferred job"}
      value={value}
      options={options}
      onChange={(name) => update((all) => withOnly(all, field, name ? jobsToFilter(field, new Set([name])) : null))}
      width="215px"
      showLabel={false}
    />
  );
}

/** Runs `fn` once typing has paused; `now` runs it at once (Enter, leaving the box); `cancel` drops a pending run. */
function useDelayed() {
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  return {
    later: (fn: () => void) => {
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(fn, APPLY_AFTER_MS);
    },
    now: (fn: () => void) => {
      window.clearTimeout(timer.current);
      timer.current = undefined;
      fn();
    },
    cancel: () => {
      window.clearTimeout(timer.current);
      timer.current = undefined;
    },
  };
}

function BoundBox({ def, bound, filters, update, unit }: { def: FieldDef; bound: Bound; filters: Filter[]; update: Update; unit?: DurationUnit }) {
  const { money } = useApp();
  const clearSeq = useContext(ClearSeqContext);
  // what the user is typing; `null` shows the applied value
  const [draft, setDraft] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const delay = useDelayed();
  const applied = boundValue(filters, def.key, bound);
  const appliedKey = JSON.stringify(applied);
  const selfApplied = useRef<string | null>(null);
  const prevClearSeq = useRef(clearSeq);
  // a time box (Out for) shows and takes plain numbers in the switch's unit
  const shown = draft ?? (unit && typeof applied === "number" ? inUnit(applied, unit) : boxText(def, applied, money));

  // Cancel pending timers and drop stale drafts/errors whenever cleared or changed externally (chip ×, Saved View, Clear all).
  useEffect(() => {
    const cleared = clearSeq !== prevClearSeq.current;
    prevClearSeq.current = clearSeq;
    if (!cleared && selfApplied.current === appliedKey) {
      selfApplied.current = null;
      return;
    }
    selfApplied.current = null;
    delay.cancel();
    setDraft(null);
    setError(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [appliedKey, clearSeq]);

  /** Applies the text; `false` if it is not a valid value (the box then stays as typed). */
  const apply = (text: string): boolean => {
    if (text.trim() === "") {
      setError(null);
      selfApplied.current = JSON.stringify(undefined);
      update((f) => withBound(f, def.key, bound, null));
      return true;
    }
    const r = parseValue(def, unit ? withUnit(text, unit) : text, money);
    if ("err" in r) {
      setError(r.err);
      return false;
    }
    setError(null);
    selfApplied.current = JSON.stringify(r.v);
    update((f) => withBound(f, def.key, bound, r.v));
    return true;
  };

  const errId = `err-${def.key}-${bound}`;
  return (
    <>
    <input
      className={def.kind === "date" ? "sheet-box date" : "sheet-box"}
      aria-label={`${label(def)} ${bound === "min" ? "at least" : "at most"}`}
      aria-invalid={error !== null}
      aria-describedby={error ? errId : undefined}
      title={error ?? undefined}
      placeholder={boundPlaceholder(def, bound)}
      inputMode={def.kind === "number" && !isMoneyField(def.key) && def.key !== HEIGHT_FIELD ? "decimal" : undefined}
      value={shown}
      onChange={(e) => {
        const t = e.target.value;
        setDraft(t);
        delay.later(() => apply(t));
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") {
          let ok = false;
          delay.now(() => {
            ok = apply(shown);
          });
          if (ok) setDraft(null);
        }
      }}
      onBlur={() => {
        if (draft === null) return;
        let ok = false;
        delay.now(() => {
          ok = apply(draft);
        });
        if (ok) setDraft(null);
      }}
    />
    {error && (
      <span id={errId} className="sr-only" role="alert">
        {error}
      </span>
    )}
    </>
  );
}

/**
 * What a text box shows while empty: an example of what goes in it (two values where a list is common). Per list,
 * since the same field means a different thing there: a player's name, a manager's, a club's.
 */
const TEXT_EXAMPLES: Record<Subject, Record<string, string>> = {
  player: {
    name: "e.g. Messi",
    club: "e.g. Arsenal, Chelsea",
    nation: "e.g. Brazil, Spain",
    division: "e.g. Premier League",
  },
  staff: {
    name: "e.g. Guardiola",
    club: "e.g. Arsenal, Chelsea",
    nation: "e.g. Italy, Spain",
    division: "e.g. Premier League",
  },
  club: {
    name: "e.g. Arsenal, Chelsea",
    short_name: "e.g. Man City",
    nation: "e.g. Brazil, Spain",
    division: "e.g. Premier League",
    head_coach: "e.g. Arteta",
    captain: "e.g. van Dijk",
  },
};

/** The empty text box's example for `key` on this list; a field with none says what to do. */
const textExample =(subject: Subject, key: string): string => TEXT_EXAMPLES[subject][key] ?? "Type to filter";

function TextBox({ subject, def, filters, update }: { subject: Subject; def: FieldDef; filters: Filter[]; update: Update }) {
  const clearSeq = useContext(ClearSeqContext);
  const [draft, setDraft] = useState<string | null>(null);
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const delay = useDelayed();
  const current = findFilter(filters, def.key, ["contains", "eq", "in"]);
  const applied = current ? (Array.isArray(current.value) ? current.value.join(", ") : String(current.value)) : "";
  const selfApplied = useRef<string | null>(null);
  const prevClearSeq = useRef(clearSeq);
  const shown = draft ?? applied;
  // a nation is picked from a list, so it must match exactly; club and division match part of the name
  const exact = def.key === "nation" || def.key === "nation_code";

  useEffect(() => {
    const cleared = clearSeq !== prevClearSeq.current;
    prevClearSeq.current = clearSeq;
    if (!cleared && selfApplied.current === applied) {
      selfApplied.current = null;
      return;
    }
    selfApplied.current = null;
    delay.cancel();
    setDraft(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [applied, clearSeq]);

  const { values: items, total } = useSuggestions(subject, def.key, shown, open && SUGGESTED.has(def.key));
  const typing = shown.split(",").pop()?.trim() ?? "";
  // nothing to offer once the only suggestion is what is already typed
  const listed = open && items.length > 0 && !(items.length === 1 && items[0].toLowerCase() === typing.toLowerCase());

  const apply = (text: string) => {
    const parts = text.split(",").map((t) => t.trim()).filter(Boolean);
    const f: Filter | null =
      parts.length === 0
        ? null
        : parts.length > 1
          ? { field: def.key, op: exact ? "in" : "contains", value: parts } // a nation is exact; other text contains any of them
          : { field: def.key, op: exact ? "eq" : "contains", value: parts[0] };
    selfApplied.current = parts.join(", ");
    update((list) => withOnly(list, def.key, f));
  };

  const pick = (value: string) => {
    const text = withPicked(shown, value);
    setDraft(text);
    setActive(-1);
    setOpen(false);
    delay.now(() => apply(text));
  };

  const isCombo = SUGGESTED.has(def.key);
  const listId = `suggest-${subject}-${def.key}`;
  return (
    <span className="suggest" data-suggest={def.key}>
      <span className="suggest-field">
      <input
        className="sheet-text"
        aria-label={label(def)}
        role={isCombo ? "combobox" : undefined}
        aria-autocomplete={isCombo ? "list" : undefined}
        aria-expanded={isCombo ? listed : undefined}
        aria-controls={isCombo && listed ? listId : undefined}
        aria-activedescendant={isCombo && listed && active >= 0 ? `${listId}-opt-${active}` : undefined}
        autoComplete="off"
        placeholder={textExample(subject, def.key)}
        title="Separate several values with commas to match any of them"
        value={shown}
        onFocus={() => setOpen(true)}
        onChange={(e) => {
          const t = e.target.value;
          setDraft(t);
          setOpen(true);
          setActive(-1);
          delay.later(() => apply(t));
        }}
        onKeyDown={(e) => {
          if (listed && e.key === "ArrowDown") {
            e.preventDefault();
            setActive((a) => (a + 1) % items.length);
          } else if (listed && e.key === "ArrowUp") {
            e.preventDefault();
            setActive((a) => (a <= 0 ? items.length - 1 : a - 1));
          } else if (listed && e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            setOpen(false);
            setActive(-1);
          } else if (e.key === "Enter") {
            if (listed && active >= 0 && items[active]) pick(items[active]);
            else {
              delay.now(() => apply(shown));
              setDraft(null);
            }
          }
        }}
        onBlur={() => {
          setOpen(false);
          setActive(-1);
          if (draft !== null) delay.now(() => apply(draft));
          setDraft(null);
        }}
      />
      {shown !== "" && (
        // a press must not take focus from the box (its blur would apply the half-typed text first)
        <button
          type="button"
          className="suggest-clear"
          aria-label={`Clear ${label(def)}`}
          title="Clear"
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => {
            setDraft("");
            setActive(-1);
            delay.now(() => apply(""));
          }}
        >
          <ClearIcon />
        </button>
      )}
      </span>
      {listed && <SuggestList id={listId} items={items} total={total} active={active} onActive={setActive} onPick={pick} />}
    </span>
  );
}

function YesNo({ def, filters, update }: { def: FieldDef; filters: Filter[]; update: Update }) {
  const f = findFilter(filters, def.key, ["eq"]);
  const value = f === undefined ? "any" : f.value === true ? "yes" : "no";
  return (
    <span className="seg" role="radiogroup" aria-label={label(def)} onKeyDown={radioGroupKeyDown}>
      {(["any", "yes", "no"] as const).map((v) => (
        <button
          key={v}
          type="button"
          role="radio"
          aria-checked={value === v}
          tabIndex={value === v ? 0 : -1}
          className={value === v ? "on" : undefined}
          onClick={() => update((list) => withOnly(list, def.key, v === "any" ? null : { field: def.key, op: "eq", value: v === "yes" }))}
        >
          {titleCase(v)}
        </button>
      ))}
    </span>
  );
}

/** "Listed for": Transfer, Loan and Not listed as toggles that combine. None picked means any player. */
function ListingToggles({ filters, update }: { filters: Filter[]; update: Update }) {
  const picked = filterToToggles(findFilter(filters, LISTING_FIELD, ["in", "eq"]));
  const toggle = (t: Toggle) => {
    const next = new Set(picked);
    if (next.has(t)) next.delete(t);
    else next.add(t);
    update((all) => withOnly(all, LISTING_FIELD, togglesToFilter(next)));
  };
  return (
    <span className="toggles" role="group" aria-label="Listed for">
      {(["transfer", "loan", "none"] as const).map((t) => (
        <button key={t} className="qf" aria-pressed={picked.has(t)} onClick={() => toggle(t)}>
          {TOGGLE_LABEL[t]}
        </button>
      ))}
    </span>
  );
}

/** Injury: Injured, Returning and Fit as toggles that combine. None picked means any player. */
function InjuryToggles({ filters, update }: { filters: Filter[]; update: Update }) {
  const picked = filterStages(findFilter(filters, INJURY_FIELD, ["in", "eq"]));
  const toggle = (s: InjuryStage) => {
    const next = new Set(picked);
    if (next.has(s)) next.delete(s);
    else next.add(s);
    update((all) => withOnly(all, INJURY_FIELD, stagesFilter(next)));
  };
  return (
    <span className="toggles" role="group" aria-label="Injury">
      {STAGES.map((s) => (
        <button key={s} className="qf" aria-pressed={picked.has(s)} onClick={() => toggle(s)}>
          {STAGE_LABEL[s]}
        </button>
      ))}
    </span>
  );
}

/**
 * Out for: the time until he returns from injury, in weeks or months only (the switch sets the unit, and moving it keeps
 * the numbers in the boxes: 10 months becomes 10 weeks; "3w" or "2m" typed
 * in a box works too).
 */
function OutFor({ def, filters, update }: { def: FieldDef; filters: Filter[]; update: Update }) {
  const bounds = outBounds(filters);
  const set = [bounds.min, bounds.max].filter((d): d is number => d !== null);
  const [unit, setUnit] = useState<DurationUnit>(() => unitFor(set));
  // a value typed in the search box (or a saved view) that the switch's unit cannot show exactly moves the switch
  const setKey = set.join(",");
  useEffect(() => {
    if (set.some((d) => !fitsUnit(d, unit))) setUnit(unitFor(set));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [setKey]);
  return (
    <span className="sheet-boxes out-for">
      <BoundBox def={def} bound="min" filters={filters} update={update} unit={unit} />
      <span className="muted">–</span>
      <BoundBox def={def} bound="max" filters={filters} update={update} unit={unit} />
      <span className="toggles" role="group" aria-label="Unit">
        {(["w", "m"] as const).map((u) => (
          <button key={u} className="qf" title={UNIT_TITLE[u]} aria-label={UNIT_TITLE[u]} aria-pressed={unit === u} onClick={() => {
                if (u === unit) return;
                update((all) => switchUnit(all, unit, u));
                setUnit(u);
              }}>
            {UNIT_LABEL[u]}
          </button>
        ))}
      </span>
    </span>
  );
}

/**
 * A club level (facilities, academy, recruitment, reputation level, status) as the game's words, toggles that
 * combine: each word filters on exactly the stored values it covers, so the list shows only those words. None picked
 * means any club. Typed numbers that cut a word in two show the words they fully cover as picked; a click replaces
 * them with words.
 */
function WordToggles({ def, filters, update }: { def: FieldDef; filters: Filter[]; update: Update }) {
  const picked = pickedWords(def.key, filters);
  const toggle = (word: string) => {
    const next = new Set(picked);
    if (next.has(word)) next.delete(word);
    else next.add(word);
    update((all) => withOnly(all, def.key, wordsFilter(def.key, next)));
  };
  return (
    <span className="toggles wrap" role="group" aria-label={label(def)}>
      {WORD_FIELDS[def.key].map((o) => (
        <button key={o.word} className="qf" aria-pressed={picked.has(o.word)} onClick={() => toggle(o.word)}>
          {o.word}
        </button>
      ))}
    </span>
  );
}

/** Best position on a pitch: one picked means "is", several mean "is one of". */
function PositionPicker({ def, roleDefs, filters, update }: { def: FieldDef; roleDefs: FieldDef[]; filters: Filter[]; update: Update }) {
  const clearSeq = useContext(ClearSeqContext);
  const f = findFilter(filters, def.key, ["eq", "in"]);
  const picked = new Set(f ? (Array.isArray(f.value) ? f.value.map(String) : [String(f.value)]) : []);
  const [pinned, setPinned] = useState<string[]>([]);
  const [roleMode, setRoleMode] = useState<"now" | "forecast" | "pa">("now");
  const [roleMatch, setRoleMatch] = useState<"all" | "any">("any");
  const rolesRef = useRef<HTMLDivElement>(null);
  const prevClearSeq = useRef(clearSeq);
  const prevActiveRoles = useRef<Set<string>>(new Set());

  const preferredRoleMode = (list: Filter[]): "now" | "forecast" | "pa" => {
    if (list.some((x) => x.field === "ca")) return "now";
    if (list.some((x) => x.field === "forecast_ca")) return "forecast";
    if (list.some((x) => x.field === "pa")) return "pa";
    return "now";
  };
  const prefixForMode = (m: "now" | "forecast" | "pa") => (m === "forecast" ? "role_forecast." : m === "pa" ? "role_pa." : "role.");
  const stripRolePrefix = (k: string) => k.replace(/^role(?:_forecast|_pa)?\./, "");

  // Reset local pinned role rows when Clear all, section clear, chip removal, or Saved Views remove role filters.
  useEffect(() => {
    const activeRoles = new Set(
      filters
        .map((x) => x.field)
        .filter((k) => k.startsWith("role.") || k.startsWith("role_pa.") || k.startsWith("role_forecast.")),
    );
    const cleared = clearSeq !== prevClearSeq.current;
    prevClearSeq.current = clearSeq;
    const removed = [...prevActiveRoles.current].filter((k) => !activeRoles.has(k));
    prevActiveRoles.current = activeRoles;

    if (cleared || filters.length === 0) {
      setPinned([]);
      setRoleMatch("any");
      return;
    }
    if (removed.length > 0) {
      setPinned((cur) => cur.filter((k) => !removed.includes(k)));
    }
  }, [filters, clearSeq]);

  const set = (positions: string[]) => {
    const list = POSITION_ORDER.filter((x) => positions.includes(x));
    update((all) =>
      withOnly(all, def.key, list.length === 0 ? null : list.length === 1 ? { field: def.key, op: "eq", value: list[0] } : { field: def.key, op: "in", value: list }),
    );
  };

  const active = (key: string) => filters.some((x) => x.field === key);
  const byKey = useMemo(() => new Map(roleDefs.map((d) => [d.key, d])), [roleDefs]);
  const modePrefix = roleMode === "forecast" ? "role_forecast." : roleMode === "pa" ? "role_pa." : "role.";
  const modeRoleDefs = useMemo(() => roleDefs.filter((d) => d.key.startsWith(modePrefix)), [roleDefs, modePrefix]);
  const posRoles = useMemo(() => rolesForPositions(modeRoleDefs, picked), [modeRoleDefs, f]);
  const shownRows = useMemo(() => {
    const keys: string[] = [];
    for (const d of roleDefs) if (active(d.key) && !keys.includes(d.key)) keys.push(d.key);
    for (const k of pinned) if (byKey.has(k) && !keys.includes(k)) keys.push(k);
    return keys.map((k) => byKey.get(k)!);
  }, [roleDefs, filters, pinned, byKey]);

  const roleAnyFilter = useMemo(() => filters.find((x) => parseRoleAnyField(x.field) !== null) ?? null, [filters]);
  const roleAnyParsed = useMemo(() => (roleAnyFilter ? parseRoleAnyField(roleAnyFilter.field) : null), [roleAnyFilter]);
  const hasRoleSelection = shownRows.length > 0 || roleAnyParsed !== null;
  const hasRoleRating = roleAnyFilter !== null || shownRows.some((d) => active(d.key));
  const isAnyMode = roleAnyParsed !== null || (roleMatch === "any" && shownRows.length >= 2);
  const roleNameOf = (d: FieldDef) => d.label.replace(/ \((PA|3Y)\)$/, "");
  const activeAnyRoles = roleAnyParsed ? roleAnyParsed.roles : shownRows.map(roleNameOf);
  const activeAnyMode = roleAnyParsed ? roleAnyParsed.mode : roleMode;
  const activeAnyPos = roleAnyParsed ? roleAnyParsed.position : picked.size === 1 ? [...picked][0] : null;
  const activeAnyKey = roleAnyFilter ? roleAnyFilter.field : buildRoleAnyField(activeAnyMode, activeAnyPos, activeAnyRoles);

  const switchRoleMode = (next: "now" | "forecast" | "pa") => {
    setRoleMode(next);
    const nextPrefix = prefixForMode(next);
    setPinned((cur) => cur.map((k) => `${nextPrefix}${stripRolePrefix(k)}`).filter((k) => byKey.has(k)));
    update((all) =>
      all.map((x) => {
        const parsedAny = parseRoleAnyField(x.field);
        if (parsedAny) return { ...x, field: buildRoleAnyField(next, parsedAny.position, parsedAny.roles) };
        if (x.field.startsWith("role.") || x.field.startsWith("role_pa.") || x.field.startsWith("role_forecast.")) {
          const moved = `${nextPrefix}${stripRolePrefix(x.field)}`;
          return byKey.has(moved) ? { ...x, field: moved } : x;
        }
        return x;
      }),
    );
  };

  const switchMatch = (next: "all" | "any") => {
    if (next === "any") {
      if (roleAnyParsed) return;
      const names = [...new Set(shownRows.map(roleNameOf))];
      if (names.length < 2) return;
      const key = buildRoleAnyField(roleMode, picked.size === 1 ? [...picked][0] : null, names);
      const rowKeys = new Set(shownRows.map((d) => d.key));
      const existingGte = filters.find((x) => rowKeys.has(x.field) && x.op === "gte");
      const existingLte = filters.find((x) => rowKeys.has(x.field) && x.op === "lte");
      setRoleMatch("any");
      if (existingGte || existingLte) {
        update((all) => {
          const rest = all.filter((x) => !rowKeys.has(x.field));
          if (existingGte) rest.push({ field: key, op: "gte", value: existingGte.value });
          if (existingLte) rest.push({ field: key, op: "lte", value: existingLte.value });
          return rest;
        });
      }
      requestAnimationFrame(() => {
        rolesRef.current?.querySelector<HTMLInputElement>(`[data-field="${CSS.escape(key)}"] input`)?.focus();
      });
    } else {
      setRoleMatch("all");
      if (roleAnyFilter && roleAnyParsed) {
        const prefix = roleAnyParsed.mode === "forecast" ? "role_forecast." : roleAnyParsed.mode === "pa" ? "role_pa." : "role.";
        const newKeys = roleAnyParsed.roles.map((r) => `${prefix}${r}`).filter((k) => byKey.has(k));
        setPinned(newKeys);
        const existingGte = filters.find((x) => x.field === roleAnyFilter.field && x.op === "gte");
        const existingLte = filters.find((x) => x.field === roleAnyFilter.field && x.op === "lte");
        update((all) => {
          const rest = all.filter((x) => x.field !== roleAnyFilter.field);
          for (const k of newKeys) {
            if (existingGte) rest.push({ field: k, op: "gte", value: existingGte.value });
            if (existingLte) rest.push({ field: k, op: "lte", value: existingLte.value });
          }
          return rest;
        });
      }
    }
  };

  const toggleRole = (key: string) => {
    let targetKey = key;
    let effectiveMode = roleMode;
    if (!hasRoleSelection) {
      effectiveMode = preferredRoleMode(filters);
      const moved = `${prefixForMode(effectiveMode)}${stripRolePrefix(key)}`;
      if (byKey.has(moved)) targetKey = moved;
      setRoleMode(effectiveMode);
    }
    const d = byKey.get(targetKey);
    if (isAnyMode && d) {
      const name = roleNameOf(d);
      const nextRoles = activeAnyRoles.includes(name) ? activeAnyRoles.filter((r) => r !== name) : [...activeAnyRoles, name];
      if (roleAnyFilter && roleAnyParsed) {
        if (nextRoles.length === 0) {
          setPinned([]);
          update((all) => all.filter((x) => x.field !== roleAnyFilter.field));
        } else {
          const nextKey = buildRoleAnyField(roleAnyParsed.mode, roleAnyParsed.position, nextRoles);
          update((all) => all.map((x) => (x.field === roleAnyFilter.field ? { ...x, field: nextKey } : x)));
        }
        return;
      }
    }
    if (active(targetKey) || pinned.includes(targetKey)) {
      setPinned((p) => p.filter((k) => k !== targetKey));
      if (active(targetKey)) update((all) => all.filter((x) => x.field !== targetKey));
    } else {
      // Adding a 2nd role while Match roles is "Any": migrate any existing 1st-role min/max onto the combined role_any field
      if (roleMatch === "any" && shownRows.length === 1 && !roleAnyFilter && d) {
        const first = shownRows[0];
        const names = [...new Set([roleNameOf(first), roleNameOf(d)])];
        const anyKey = buildRoleAnyField(effectiveMode, picked.size === 1 ? [...picked][0] : null, names);
        const existingGte = filters.find((x) => x.field === first.key && x.op === "gte");
        const existingLte = filters.find((x) => x.field === first.key && x.op === "lte");
        setPinned((p) => [...p, targetKey]);
        if (existingGte || existingLte) {
          update((all) => {
            const rest = all.filter((x) => x.field !== first.key);
            if (existingGte) rest.push({ field: anyKey, op: "gte", value: existingGte.value });
            if (existingLte) rest.push({ field: anyKey, op: "lte", value: existingLte.value });
            return rest;
          });
        }
        requestAnimationFrame(() => {
          rolesRef.current?.querySelector<HTMLInputElement>(`[data-field="${CSS.escape(anyKey)}"] input`)?.focus();
        });
        return;
      }
      setPinned((p) => [...p, targetKey]);
      requestAnimationFrame(() => {
        rolesRef.current?.querySelector<HTMLInputElement>(`[data-field="${CSS.escape(targetKey)}"] input`)?.focus();
      });
    }
  };

  const clearAny = () => {
    setPinned([]);
    if (roleAnyFilter) update((all) => all.filter((x) => x.field !== roleAnyFilter.field));
  };

  const anyDef: FieldDef = {
    key: activeAnyKey,
    label:
      activeAnyRoles.length === 0
        ? `${activeAnyPos ?? ""} (Any role)`.trim()
        : `Any of ${activeAnyRoles.length} roles`,
    group: "Roles",
    kind: "number",
  };

  return (
    <div className="fp-pos-roles" ref={rolesRef}>
      <PositionPitch
        picked={picked}
        onToggle={(p) => set(picked.has(p) ? [...picked].filter((x) => x !== p) : [...picked, p])}
        onSetMany={set}
      />
      {roleDefs.length > 0 && (
        <div className="fp-roles">
          {posRoles.length > 0 ? (
            <>
              <div className="fp-role-head">
                <span className="muted small fp-role-hint">Role Rating (1–20)</span>
                {hasRoleSelection && (
                  <span
                    className={hasRoleRating ? "seg fp-role-mode" : "seg fp-role-mode seg-pending"}
                    role="radiogroup"
                    aria-label="Role rating mode"
                    title={hasRoleRating ? "Switch role rating between CA, 3-year Forecast, and PA" : "Enter a rating (1–20) below to apply the role filter"}
                    onKeyDown={radioGroupKeyDown}
                  >
                    {([
                      ["now", "CA"],
                      ["forecast", "Forecast"],
                      ["pa", "PA"],
                    ] as const).map(([m, lbl]) => (
                      <button
                        key={m}
                        type="button"
                        role="radio"
                        aria-checked={roleMode === m}
                        tabIndex={roleMode === m ? 0 : -1}
                        className={roleMode === m ? "on" : undefined}
                        onClick={() => switchRoleMode(m)}
                      >
                        {lbl}
                      </button>
                    ))}
                  </span>
                )}
              </div>
              <div className="toggles wrap fp-role-chips" role="group" aria-label="Roles for selected positions">
                {posRoles.map((d) => {
                  const name = roleNameOf(d);
                  const on = isAnyMode ? activeAnyRoles.includes(name) : active(d.key) || pinned.includes(d.key);
                  return (
                    <button
                      key={d.key}
                      type="button"
                      aria-pressed={on}
                      className="qf"
                      onClick={() => toggleRole(d.key)}
                    >
                      {name}
                    </button>
                  );
                })}
              </div>
            </>
          ) : shownRows.length === 0 && !roleAnyParsed ? (
            <span className="muted small fp-role-hint">Pick a position above to filter by role (1–20)</span>
          ) : null}
          {(shownRows.length >= 2 || roleAnyParsed !== null) && (
            <div className="fp-role-head">
              <span className="muted small fp-role-hint">Match roles</span>
              <span
                className={hasRoleRating ? "seg fp-role-mode" : "seg fp-role-mode seg-pending"}
                role="radiogroup"
                aria-label="Match multiple roles"
                title={hasRoleRating ? "Match all selected roles or any selected role" : "Enter a rating (1–20) below to apply the role filter"}
                onKeyDown={radioGroupKeyDown}
              >
                {(
                  [
                    ["all", "All"],
                    ["any", "Any"],
                  ] as const
                ).map(([m, lbl]) => (
                  <button
                    key={m}
                    type="button"
                    role="radio"
                    aria-checked={isAnyMode ? m === "any" : m === "all"}
                    tabIndex={(isAnyMode ? m === "any" : m === "all") ? 0 : -1}
                    className={(isAnyMode ? m === "any" : m === "all") ? "on" : undefined}
                    onClick={() => switchMatch(m)}
                  >
                    {lbl}
                  </button>
                ))}
              </span>
            </div>
          )}
          {isAnyMode ? (
            <div className={roleAnyFilter ? "sheet-row on" : "sheet-row"} data-field={activeAnyKey}>
              <span
                className="sheet-label"
                title={
                  activeAnyRoles.length > 0
                    ? `Match any of: ${activeAnyRoles.join(" / ")} (1–20)`
                    : `Match any role at ${activeAnyPos ?? "position"} (1–20)`
                }
              >
                {anyDef.label}
              </span>
              <span className="sheet-boxes">
                <BoundBox def={anyDef} bound="min" filters={filters} update={update} />
                <span className="muted">–</span>
                <BoundBox def={anyDef} bound="max" filters={filters} update={update} />
                <button
                  type="button"
                  className="fp-role-remove"
                  aria-label="Clear multi-role filter"
                  title="Clear multi-role filter"
                  onClick={clearAny}
                >
                  <ClearIcon />
                </button>
              </span>
            </div>
          ) : (
            shownRows.map((d) => (
              <div className={active(d.key) ? "sheet-row on" : "sheet-row"} key={d.key} data-field={d.key}>
                <span className="sheet-label" title={`${d.label} role rating (1–20)`}>{d.label}</span>
                <span className="sheet-boxes">
                  <BoundBox def={d} bound="min" filters={filters} update={update} />
                  <span className="muted">–</span>
                  <BoundBox def={d} bound="max" filters={filters} update={update} />
                  <button
                    type="button"
                    className="fp-role-remove"
                    aria-label={`Remove ${d.label}`}
                    title={`Remove ${d.label}`}
                    onClick={() => toggleRole(d.key)}
                  >
                    <ClearIcon />
                  </button>
                </span>
              </div>
            ))
          )}
        </div>
      )}
    </div>
  );
}

/** Simplified 3-row staff job filter: Job + CA/PA, Rating (1-20), and Willing (Any / 10+ / 15+). */
function StaffJobSuitability({ defs, filters, update }: { defs: FieldDef[]; filters: Filter[]; update: Update }) {
  const jobOptions = useMemo(() => defs.filter((d) => d.key.startsWith("job.")), [defs]);
  const byKey = useMemo(() => new Map(defs.map((d) => [d.key, d])), [defs]);
  const [pickedId, setPickedId] = useState<string>(() => jobOptions[0]?.key.slice(4) ?? "head_coach");
  const [ratingMode, setRatingMode] = useState<"now" | "pa">(() =>
    filters.some((f) => f.field.startsWith("job_pa.")) && !filters.some((f) => f.field.startsWith("job.")) ? "pa" : "now",
  );

  // If a job/will filter arrives externally (e.g. from Squad -> Staff), sync the dropdown to that job.
  const externalJobFilter = useMemo(() => {
    const f = filters.find(
      (x) => x.field.startsWith("job.") || x.field.startsWith("job_pa.") || x.field.startsWith("will."),
    );
    if (!f) return null;
    if (f.field.startsWith("job_pa.")) return { id: f.field.slice(7), mode: "pa" as const };
    if (f.field.startsWith("job.")) return { id: f.field.slice(4), mode: "now" as const };
    return { id: f.field.slice(5), mode: null };
  }, [filters]);
  useEffect(() => {
    if (!externalJobFilter) return;
    const currentHasFilter = filters.some(
      (f) => f.field === `job.${pickedId}` || f.field === `job_pa.${pickedId}` || f.field === `will.${pickedId}`,
    );
    if (!currentHasFilter && jobOptions.some((d) => d.key === `job.${externalJobFilter.id}`)) {
      setPickedId(externalJobFilter.id);
      if (externalJobFilter.mode) setRatingMode(externalJobFilter.mode);
    }
  }, [externalJobFilter, filters, pickedId, jobOptions]);

  const activeId = jobOptions.some((d) => d.key.slice(4) === pickedId) ? pickedId : jobOptions[0]?.key.slice(4) ?? "";
  const ratingKey = `${ratingMode === "pa" ? "job_pa." : "job."}${activeId}`;
  const willKey = `will.${activeId}`;
  const ratingDef = byKey.get(ratingKey);

  const switchMode = (next: "now" | "pa") => {
    if (next === ratingMode) return;
    const fromKey = ratingKey;
    const toKey = `${next === "pa" ? "job_pa." : "job."}${activeId}`;
    setRatingMode(next);
    update((all) => {
      const moving = all.filter((f) => f.field === fromKey);
      if (moving.length === 0) return all;
      const rest = all.filter((f) => f.field !== fromKey && f.field !== toKey);
      return [...rest, ...moving.map((f) => ({ ...f, field: toKey }))];
    });
  };

  const selectJob = (id: string) => {
    setPickedId(id);
    const hasPa = filters.some((f) => f.field === `job_pa.${id}`);
    const hasNow = filters.some((f) => f.field === `job.${id}`);
    if (hasPa && !hasNow) setRatingMode("pa");
    else if (hasNow && !hasPa) setRatingMode("now");
  };

  const willMin = boundValue(filters, willKey, "min");
  const willMax = boundValue(filters, willKey, "max");
  const willPreset =
    willMax == null ? (willMin === 10 ? "10" : willMin === 15 ? "15" : willMin === 20 ? "20" : willMin == null ? "any" : null) : null;

  const activeExtraKeys = useMemo(() => {
    const keys: string[] = [];
    for (const d of defs) {
      if (d.key === ratingKey || d.key === willKey) continue;
      if (filters.some((f) => f.field === d.key) && !keys.includes(d.key)) keys.push(d.key);
    }
    return keys;
  }, [defs, filters, ratingKey, willKey]);

  const setWill = (min: number | null) => {
    update((all) => {
      const cleared = withOnly(all, willKey, null);
      return min == null ? cleared : withBound(cleared, willKey, "min", min);
    });
  };

  const jobDropdownOptions = useMemo<DropdownOption<string>[]>(() => {
    const out: DropdownOption<string>[] = [];
    for (const dept of STAFF_JOB_DEPARTMENTS) {
      for (const d of jobOptions) {
        if (staffJobDepartment(d.key.slice(4)) === dept) {
          out.push({ value: d.key.slice(4), label: d.label, group: dept });
        }
      }
    }
    for (const d of jobOptions) {
      if (!staffJobDepartment(d.key.slice(4))) out.push({ value: d.key.slice(4), label: d.label });
    }
    return out;
  }, [jobOptions]);

  return (
    <div className="fp-staff-jobs" data-field={STAFF_JOB_FIELD}>
      <div className="sheet-row">
        <span className="sheet-label" title="Target job to evaluate for rating and willing">Job</span>
        <Dropdown
          label="Job"
          value={activeId}
          options={jobDropdownOptions}
          onChange={selectJob}
          width="215px"
          showLabel={false}
        />
      </div>
      {ratingDef && (() => {
        const hasJobRating = filters.some((f) => f.field === ratingKey);
        return (
          <div className={hasJobRating ? "sheet-row on" : "sheet-row"} data-field={ratingKey}>
            <span className="sheet-label" title={`${ratingDef.label} suitability rating (1–20)`}>
              Rating
            </span>
            <span
              className={hasJobRating ? "seg fp-role-mode" : "seg fp-role-mode seg-pending"}
              role="radiogroup"
              aria-label="Job rating mode"
              title={hasJobRating ? "Switch job rating between CA and PA" : "Enter a rating (1–20) to apply the job rating filter"}
              onKeyDown={radioGroupKeyDown}
            >
              {([
                ["now", "CA"],
                ["pa", "PA"],
              ] as const).map(([m, lbl]) => (
                <button
                  key={m}
                  type="button"
                  role="radio"
                  aria-checked={ratingMode === m}
                  tabIndex={ratingMode === m ? 0 : -1}
                  className={ratingMode === m ? "on" : undefined}
                  onClick={() => switchMode(m)}
                >
                  {lbl}
                </button>
              ))}
            </span>
            <span className="sheet-boxes">
              <BoundBox def={ratingDef} bound="min" filters={filters} update={update} />
              <span className="muted">–</span>
              <BoundBox def={ratingDef} bound="max" filters={filters} update={update} />
            </span>
          </div>
        );
      })()}
      <div className={filters.some((f) => f.field === willKey) ? "sheet-row on" : "sheet-row"} data-field={willKey}>
        <span className="sheet-label" title="FM job willing rating (1–20)">Willing</span>
        <span className="seg fp-role-mode" role="radiogroup" aria-label="Job willing" onKeyDown={radioGroupKeyDown}>
          {([
            ["any", "Any", null],
            ["10", "10+", 10],
            ["15", "15+", 15],
            ["20", "20", 20],
          ] as const).map(([key, lbl, val]) => (
            <button
              key={key}
              type="button"
              role="radio"
              aria-checked={willPreset === key}
              tabIndex={willPreset === key ? 0 : -1}
              className={willPreset === key ? "on" : undefined}
              onClick={() => setWill(val)}
            >
              {lbl}
            </button>
          ))}
        </span>
      </div>
      {activeExtraKeys.map((k) => {
        const d = byKey.get(k);
        if (!d) return null;
        const extraLabel = k.startsWith("job.")
          ? `${d.label} Rating`
          : k.startsWith("job_pa.")
            ? `${d.label.replace(/ \(PA\)$/, "")} Rating (PA)`
            : d.label;
        return (
          <div className="sheet-row on" key={k} data-field={k}>
            <span className="sheet-label" title={extraLabel}>{extraLabel}</span>
            <span className="sheet-boxes">
              <BoundBox def={d} bound="min" filters={filters} update={update} />
              <span className="muted">–</span>
              <BoundBox def={d} bound="max" filters={filters} update={update} />
              <button
                type="button"
                className="fp-role-remove"
                aria-label={`Remove ${d.label}`}
                title={`Remove ${d.label}`}
                onClick={() => update((all) => all.filter((x) => x.field !== k))}
              >
                <ClearIcon />
              </button>
            </span>
          </div>
        );
      })}
    </div>
  );
}
